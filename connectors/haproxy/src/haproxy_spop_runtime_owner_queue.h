/* SPDX-License-Identifier: Apache-2.0 */
/*
 * Native owner thread and its bounded task queue.
 *
 * Private part of haproxy_spop_diagnostic_runtime.c, which includes its
 * parts in a fixed order as one translation unit. Include it nowhere
 * else: it uses the definitions of the parts before it.
 */

static void spop_owner_task_release(spop_owner_task *task);

static unsigned int spop_owner_timeout_ms(unsigned int timeout_ms,
        unsigned int fallback_ms)
{
    return timeout_ms == 0U ? fallback_ms : timeout_ms;
}

static void spop_owner_task_request_cancel(spop_owner_task *task)
{
    if (task->state == SPOP_OWNER_TASK_QUEUED ||
            task->state == SPOP_OWNER_TASK_RUNNING) {
        task->state = SPOP_OWNER_TASK_CANCEL_REQUESTED;
    }
}

static void spop_owner_queue_cancel_pending_locked(const spop_owner_queue *queue)
{
    for (size_t offset = 0U; offset < queue->count; ++offset) {
        size_t index = (queue->head + offset) % SPOP_OWNER_QUEUE_CAPACITY;
        spop_owner_task *task = queue->tasks[index];

        if (task == 0) {
            continue;
        }
        pthread_mutex_lock(&task->lock);
        spop_owner_task_request_cancel(task);
        pthread_cond_broadcast(&task->completed);
        pthread_mutex_unlock(&task->lock);
    }
}

static void spop_owner_queue_request_restart(spop_owner_queue *queue)
{
    agent_state *state;
    int emit_event = 0;

    if (queue == 0 || !queue->initialized) {
        return;
    }
    pthread_mutex_lock(&queue->lock);
    emit_event = atomic_exchange_explicit(&queue->restart_required, 1,
        memory_order_acq_rel) == 0;
    queue->stopping = 1;
    state = queue->state;
    spop_owner_queue_cancel_pending_locked(queue);
    pthread_cond_broadcast(&queue->available);
    pthread_cond_broadcast(&queue->space);
    /* Serialize the shutdown with listener replacement/close.  Calling it
     * after releasing the queue lock could target a recycled descriptor. */
    if (queue->listener_fd >= 0) {
        (void)shutdown(queue->listener_fd, SHUT_RDWR);
    }
    pthread_mutex_unlock(&queue->lock);

    if (emit_event && state != 0) {
        log_line(state->log,
            "event=spop-owner-timeout action=controlled-restart reason=native-owner-stuck exit_code=%d",
            SPOP_OWNER_RESTART_EXIT_CODE);
    }
}

static void *spop_owner_thread(void *opaque)
{
    spop_owner_queue *queue = (spop_owner_queue *)opaque;

    for (;;) {
        spop_owner_task *task;
        int run_task = 0;
        pthread_mutex_lock(&queue->lock);
        while (queue->count == 0U && !queue->stopping) {
            pthread_cond_wait(&queue->available, &queue->lock);
        }
        if (queue->count == 0U && queue->stopping) {
            queue->owner_exited = 1;
            pthread_cond_broadcast(&queue->owner_stopped);
            pthread_mutex_unlock(&queue->lock);
            return 0;
        }
        task = queue->tasks[queue->head];
        queue->tasks[queue->head] = 0;
        queue->head = (queue->head + 1U) % SPOP_OWNER_QUEUE_CAPACITY;
        --queue->count;
        pthread_cond_signal(&queue->space);
        pthread_mutex_lock(&task->lock);
        if (!queue->stopping && task->state == SPOP_OWNER_TASK_QUEUED) {
            task->state = SPOP_OWNER_TASK_RUNNING;
            run_task = 1;
        }
        pthread_mutex_unlock(&task->lock);
        pthread_mutex_unlock(&queue->lock);

        if (run_task) {
            task->run(task->context);
        }
        pthread_mutex_lock(&task->lock);
        task->state = SPOP_OWNER_TASK_DONE;
        pthread_cond_signal(&task->completed);
        pthread_mutex_unlock(&task->lock);

        /* Drop the queue's reference only after the owner has stopped
         * touching the context.  A caller that timed out may already have
         * dropped its reference; the final release is therefore safe. */
        pthread_mutex_lock(&task->lock);
        if (task->references > 0U) {
            --task->references;
        }
        if (task->references == 0U) {
            void (*destroy_context)(void *) = task->destroy_context;
            void *context = task->context;
            pthread_mutex_unlock(&task->lock);
            if (destroy_context != 0) {
                destroy_context(context);
            }
            pthread_cond_destroy(&task->completed);
            pthread_mutex_destroy(&task->lock);
            free(task);
        } else {
            pthread_mutex_unlock(&task->lock);
        }
    }
}

static void spop_owner_task_release(spop_owner_task *task)
{
    void (*destroy_context)(void *);
    void *context;

    if (task == 0) {
        return;
    }
    pthread_mutex_lock(&task->lock);
    if (task->references == 0U) {
        pthread_mutex_unlock(&task->lock);
        return;
    }
    --task->references;
    if (task->references != 0U) {
        pthread_mutex_unlock(&task->lock);
        return;
    }
    destroy_context = task->destroy_context;
    context = task->context;
    pthread_mutex_unlock(&task->lock);
    if (destroy_context != 0) {
        destroy_context(context);
    }
    pthread_cond_destroy(&task->completed);
    pthread_mutex_destroy(&task->lock);
    free(task);
}

static int spop_owner_deadline(struct timespec *deadline, unsigned int timeout_ms)
{
    time_t seconds;
    long nanos;

    if (deadline == 0) {
        return -1;
    }
    if (clock_gettime(CLOCK_MONOTONIC, deadline) != 0) {
        return -1;
    }
    seconds = (time_t)(timeout_ms / 1000U);
    nanos = (long)(timeout_ms % 1000U) * 1000000L;
    deadline->tv_sec += seconds;
    deadline->tv_nsec += nanos;
    if (deadline->tv_nsec >= 1000000000L) {
        deadline->tv_sec++;
        deadline->tv_nsec -= 1000000000L;
    }
    return 0;
}

static int spop_owner_queue_init(agent_state *state)
{
    spop_owner_queue *queue;

    if (state == 0) {
        return -1;
    }
    queue = &state->owner_queue;
    memset(queue, 0, sizeof(*queue));
    atomic_init(&queue->restart_required, 0);
    if (pthread_mutex_init(&queue->lock, 0) != 0) {
        return -1;
    }
    if (spop_owner_cond_init(&queue->available) != 0) {
        queue->initialized = 0;
        pthread_mutex_destroy(&queue->lock);
        return -1;
    }
    if (spop_owner_cond_init(&queue->space) != 0) {
        pthread_cond_destroy(&queue->available);
        queue->initialized = 0;
        pthread_mutex_destroy(&queue->lock);
        return -1;
    }
    if (spop_owner_cond_init(&queue->submitters_done) != 0) {
        pthread_cond_destroy(&queue->space);
        pthread_cond_destroy(&queue->available);
        queue->initialized = 0;
        pthread_mutex_destroy(&queue->lock);
        return -1;
    }
    if (spop_owner_cond_init(&queue->owner_stopped) != 0) {
        pthread_cond_destroy(&queue->submitters_done);
        pthread_cond_destroy(&queue->space);
        pthread_cond_destroy(&queue->available);
        queue->initialized = 0;
        pthread_mutex_destroy(&queue->lock);
        return -1;
    }
    queue->state = state;
    queue->listener_fd = -1;
    queue->initialized = 1;
    if (pthread_create(&queue->owner, 0, spop_owner_thread, queue) != 0) {
        queue->stopping = 1;
        queue->initialized = 0;
        pthread_cond_destroy(&queue->owner_stopped);
        pthread_cond_destroy(&queue->submitters_done);
        pthread_cond_destroy(&queue->space);
        pthread_cond_destroy(&queue->available);
        pthread_mutex_destroy(&queue->lock);
        return -1;
    }
    return 0;
}

static void spop_owner_queue_set_listener(agent_state *state, int listener_fd)
{
    spop_owner_queue *queue;

    if (state == 0 || !state->owner_queue.initialized) {
        return;
    }
    queue = &state->owner_queue;
    pthread_mutex_lock(&queue->lock);
    queue->listener_fd = listener_fd;
    pthread_mutex_unlock(&queue->lock);
}

static int spop_owner_queue_requires_restart(const agent_state *state)
{
    const spop_owner_queue *queue;
    int restart_required;

    if (state == 0) {
        return 0;
    }
    queue = &state->owner_queue;
    if (!queue->initialized) {
        return 0;
    }
    restart_required = atomic_load_explicit(&queue->restart_required,
        memory_order_acquire);
    return restart_required;
}

static int spop_owner_queue_destroy(agent_state *state)
{
    spop_owner_queue *queue;
    struct timespec deadline;
    int wait_rc = 0;

    if (state == 0 || !state->owner_queue.initialized) {
        return 0;
    }
    queue = &state->owner_queue;
    if (spop_owner_deadline(&deadline, SPOP_OWNER_SHUTDOWN_WAIT_MS) != 0) {
        spop_owner_queue_request_restart(queue);
        return -1;
    }
    pthread_mutex_lock(&queue->lock);
    queue->stopping = 1;
    spop_owner_queue_cancel_pending_locked(queue);
    pthread_cond_broadcast(&queue->available);
    /* Submitters may be asleep while the bounded queue is full.  Wake them
     * as part of the same stop transition so they observe `stopping`, abort
     * their task registration, and never retain a stack-backed task after
     * the owner thread has been joined. */
    pthread_cond_broadcast(&queue->space);
    while (queue->submitters != 0U && wait_rc == 0) {
        wait_rc = pthread_cond_timedwait(&queue->submitters_done,
            &queue->lock, &deadline);
    }
    while (queue->submitters == 0U && !queue->owner_exited && wait_rc == 0) {
        wait_rc = pthread_cond_timedwait(&queue->owner_stopped,
            &queue->lock, &deadline);
    }
    if (queue->submitters != 0U || !queue->owner_exited) {
        int emit_event = atomic_exchange_explicit(&queue->restart_required, 1,
            memory_order_acq_rel) == 0;

        pthread_mutex_unlock(&queue->lock);
        if (emit_event) {
            log_line(state->log,
                "event=spop-owner-shutdown-timeout action=controlled-restart reason=owner-not-quiescent exit_code=%d",
                SPOP_OWNER_RESTART_EXIT_CODE);
        }
        return -1;
    }
    pthread_mutex_unlock(&queue->lock);
    if (pthread_join(queue->owner, 0) != 0) {
        atomic_store_explicit(&queue->restart_required, 1,
            memory_order_release);
        return -1;
    }
    queue->initialized = 0;
    pthread_cond_destroy(&queue->owner_stopped);
    pthread_cond_destroy(&queue->submitters_done);
    pthread_cond_destroy(&queue->space);
    pthread_cond_destroy(&queue->available);
    pthread_mutex_destroy(&queue->lock);
    return 0;
}

static int spop_owner_queue_submit(
        agent_state *state,
        void (*run)(void *context),
        void *context,
        void (*destroy_context)(void *context),
        void (*copy_result)(const void *context, void *result),
        void *result,
        unsigned int timeout_ms)
{
    spop_owner_queue *queue;
    spop_owner_task *task;
    struct timespec deadline;

    if (state == 0 || run == 0 || !state->owner_queue.initialized) {
        if (destroy_context != 0) {
            destroy_context(context);
        }
        return -1;
    }
    task = (spop_owner_task *)calloc(1U, sizeof(*task));
    if (task == 0) {
        if (destroy_context != 0) {
            destroy_context(context);
        }
        return -1;
    }
    if (spop_owner_task_initialize(task, run, context, destroy_context,
            copy_result, result) != 0) {
        if (destroy_context != 0) {
            destroy_context(context);
        }
        free(task);
        return -1;
    }
    if (spop_owner_deadline(&deadline,
            spop_owner_timeout_ms(timeout_ms, SPOP_OWNER_QUEUE_WAIT_MS)) != 0) {
        spop_owner_task_release(task);
        return -1;
    }
    queue = &state->owner_queue;
    if (spop_owner_queue_admit(queue, task, &deadline) != 0) {
        spop_owner_task_release(task);
        return -1;
    }
    if (spop_owner_task_wait(queue, task, timeout_ms) != 0) {
        spop_owner_task_release(task);
        return -1;
    }
    spop_owner_task_release(task);
    return 0;
}
