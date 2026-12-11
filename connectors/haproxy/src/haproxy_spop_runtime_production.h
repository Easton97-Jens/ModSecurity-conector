/* SPDX-License-Identifier: Apache-2.0 */
/*
 * Production NOTIFY processing and owner task admission.
 *
 * Private part of haproxy_spop_diagnostic_runtime.c, which includes its
 * parts in a fixed order as one translation unit. Include it nowhere
 * else: it uses the definitions of the parts before it.
 */

typedef enum spop_ack_decision_origin {
    SPOP_ACK_FAILURE_DECISION = 0,
    SPOP_ACK_ENGINE_DECISION
} spop_ack_decision_origin;

/* Detect-only applies to successful rule evaluation only. Every admission,
 * lifecycle, queue, correlation, or transport failure keeps fail-closed ACK
 * semantics; the configured fail_mode still controls whether it is disruptive. */
static int production_ack_enforces(const agent_config *config,
        spop_ack_decision_origin origin) {
    return origin != SPOP_ACK_ENGINE_DECISION || mode_enforces(config);
}

typedef struct spop_production_task_context {
    agent_state *state;
    notify_request request;
    haproxy_modsecurity_decision decision;
    int modsec_processed;
    spop_ack_decision_origin decision_origin;
    const char *decision_text;
    char response_handle[HAPROXY_SPOP_RESPONSE_COMPANION_HANDLE_STORAGE];
} spop_production_task_context;
typedef struct spop_production_result {
    haproxy_modsecurity_decision *decision;
    int *modsec_processed;
    spop_ack_decision_origin *decision_origin;
    const char **decision_text;
    char *response_handle;
} spop_production_result;
static void run_spop_production_task(void *opaque);
static void destroy_spop_production_task_context(void *opaque);
static void copy_spop_production_task_result(const void *opaque, void *result);
static unsigned int spop_owner_timeout_ms(unsigned int timeout_ms,
        unsigned int fallback_ms);
static void spop_owner_task_request_cancel(spop_owner_task *task);
static int spop_owner_deadline(struct timespec *deadline, unsigned int timeout_ms);
static void spop_owner_task_release(spop_owner_task *task);
static void spop_owner_queue_request_restart(spop_owner_queue *queue);
static int spop_owner_cond_init(pthread_cond_t *condition)
{
    pthread_condattr_t attributes;
    int rc;

    if (pthread_condattr_init(&attributes) != 0) {
        return -1;
    }
    rc = pthread_condattr_setclock(&attributes, CLOCK_MONOTONIC);
    if (rc == 0) {
        rc = pthread_cond_init(condition, &attributes);
    }
    pthread_condattr_destroy(&attributes);
    return rc == 0 ? 0 : -1;
}

static int spop_owner_task_initialize(
        spop_owner_task *task,
        void (*run)(void *context),
        void *context,
        void (*destroy_context)(void *context),
        void (*copy_result)(const void *context, void *result),
        void *result)
{
    task->run = run;
    task->context = context;
    task->destroy_context = destroy_context;
    task->copy_result = copy_result;
    task->result = result;
    task->references = 1U;
    task->state = SPOP_OWNER_TASK_QUEUED;
    if (pthread_mutex_init(&task->lock, 0) != 0) {
        return -1;
    }
    if (spop_owner_cond_init(&task->completed) != 0) {
        pthread_mutex_destroy(&task->lock);
        return -1;
    }
    return 0;
}

static int spop_owner_queue_admit(
        spop_owner_queue *queue,
        spop_owner_task *task,
        const struct timespec *deadline)
{
    int wait_rc;

    pthread_mutex_lock(&queue->lock);
    ++queue->submitters;
    while (queue->count == SPOP_OWNER_QUEUE_CAPACITY && !queue->stopping) {
        wait_rc = pthread_cond_timedwait(&queue->space, &queue->lock, deadline);
        if (wait_rc == ETIMEDOUT) {
            break;
        }
    }
    if (queue->stopping || queue->count == SPOP_OWNER_QUEUE_CAPACITY) {
        --queue->submitters;
        pthread_cond_broadcast(&queue->submitters_done);
        pthread_mutex_unlock(&queue->lock);
        return -1;
    }
    pthread_mutex_lock(&task->lock);
    ++task->references;
    pthread_mutex_unlock(&task->lock);
    queue->tasks[queue->tail] = task;
    queue->tail = (queue->tail + 1U) % SPOP_OWNER_QUEUE_CAPACITY;
    ++queue->count;
    pthread_cond_signal(&queue->available);
    --queue->submitters;
    pthread_cond_broadcast(&queue->submitters_done);
    pthread_mutex_unlock(&queue->lock);
    return 0;
}

static int spop_owner_task_wait(spop_owner_queue *queue,
        spop_owner_task *task, unsigned int timeout_ms)
{
    struct timespec deadline;
    int wait_rc;
    int completed;
    int running_timeout = 0;

    if (spop_owner_deadline(&deadline,
            spop_owner_timeout_ms(timeout_ms, SPOP_OWNER_CALLER_WAIT_MS)) != 0) {
        pthread_mutex_lock(&task->lock);
        running_timeout = task->state == SPOP_OWNER_TASK_RUNNING;
        spop_owner_task_request_cancel(task);
        pthread_mutex_unlock(&task->lock);
        if (running_timeout) {
            spop_owner_queue_request_restart(queue);
        }
        return -1;
    }
    pthread_mutex_lock(&task->lock);
    while (task->state != SPOP_OWNER_TASK_DONE &&
            task->state != SPOP_OWNER_TASK_CANCEL_REQUESTED) {
        wait_rc = pthread_cond_timedwait(&task->completed, &task->lock, &deadline);
        if (wait_rc != 0) {
            break;
        }
    }
    completed = task->state == SPOP_OWNER_TASK_DONE;
    if (!completed) {
        running_timeout = task->state == SPOP_OWNER_TASK_RUNNING;
        spop_owner_task_request_cancel(task);
    } else if (task->copy_result != 0) {
        task->copy_result(task->context, task->result);
    }
    pthread_mutex_unlock(&task->lock);
    if (running_timeout) {
        spop_owner_queue_request_restart(queue);
    }
    return completed ? 0 : -1;
}

static int spop_owner_queue_submit(
        agent_state *state,
        void (*run)(void *context),
        void *context,
        void (*destroy_context)(void *context),
        void (*copy_result)(const void *context, void *result),
        void *result,
        unsigned int timeout_ms);

static void finish_production_response_transaction(
        agent_state *state,
        const notify_request *request,
        haproxy_modsecurity_transaction *transaction,
        haproxy_modsecurity_decision *decision,
        spop_ack_decision_origin *decision_origin,
        const char **decision_text,
        int modsec_rc) {
    const int phase = request->http_metadata.is_response_body ? 4 : 3;
    if (modsec_rc != 0) {
        haproxy_modsecurity_transaction_abort_with_error(transaction, decision->error_class);
    } else if (haproxy_modsecurity_transaction_finish_with_decision(transaction, decision) != 0) {
        *decision_origin = SPOP_ACK_FAILURE_DECISION;
        *decision_text = set_processing_failure(state, decision, phase,
            "transaction finish failed");
        (void)decision_log_write(state, request, decision, 0, *decision_text);
    }
}

static void process_production_response_notify(
        agent_state *state,
        const notify_request *request,
        haproxy_modsecurity_decision *decision,
        int *modsec_processed,
        spop_ack_decision_origin *decision_origin,
        const char **decision_text) {
    haproxy_modsecurity_response response;
    haproxy_modsecurity_transaction *transaction;
    int modsec_rc;
    int phase = request->http_metadata.is_response_body ? 4 : 3;

    if (!state->config.response_phases_enabled) {
        *decision_text = set_response_phase_disabled_failure(decision, phase);
        decision_log_write(state, request, decision, 0, *decision_text);
        return;
    }
    if (strcmp(state->config.response_companion, "native-htx") == 0) {
        *decision_text = set_processing_failure(state, decision, phase,
            "legacy SPOP response notification rejected in native-htx companion mode");
        return;
    }

    transaction = transaction_cache_take(state, request->request_id);
    if (transaction == 0) {
        *decision_text = set_response_correlation_failure(decision, phase);
        decision_log_write(state, request, decision, 0, *decision_text);
        return;
    }
    build_response_from_notify(request, &response);
    if (request->http_metadata.is_response_body) {
        /* SPOE/SPOP has no HTTP response-EOS field in this NOTIFY contract.
         * Append only; calling process_response_body() here would finalize P4
         * for every chunk.  The transaction remains bounded by the cache and
         * response_body_timeout, and is aborted on eviction/timeout/teardown.
         */
        modsec_rc = haproxy_modsecurity_transaction_append_response_body_chunk(
            transaction, response.body, response.body_len, decision);
    } else {
        modsec_rc = haproxy_modsecurity_transaction_process_response_headers(
            transaction, &response, decision);
    }
    if (modsec_rc != 0) {
        const char *reason = decision->log_message[0] != '\0' ?
            decision->log_message : "ModSecurity response processing failed";

        *decision_text = set_processing_failure(state, decision, phase, reason);
    } else {
        *modsec_processed = 1;
        *decision_origin = SPOP_ACK_ENGINE_DECISION;
        if (decision->disruptive != 0) {
            *decision_text = decision->action;
        }
    }
    if (!decision_log_write(state, request, decision, *modsec_processed, *decision_text)) {
        haproxy_modsecurity_transaction_abort(transaction);
        return;
    }
    if (request->http_metadata.is_response_body && modsec_rc == 0 &&
            decision->disruptive == 0) {
        if (transaction_cache_store(state, request->request_id, transaction) != 0) {
            haproxy_modsecurity_transaction_abort(transaction);
            *decision_origin = SPOP_ACK_FAILURE_DECISION;
            *decision_text = set_processing_failure(state, decision, phase,
                "transaction cache store failed while awaiting response EOS");
            (void)decision_log_write(state, request, decision, 0, *decision_text);
        }
    } else if (!request->http_metadata.is_response_body &&
            decision->disruptive == 0) {
        if (transaction_cache_store(state, request->request_id, transaction) != 0) {
            haproxy_modsecurity_transaction_abort(transaction);
            *decision_origin = SPOP_ACK_FAILURE_DECISION;
            *decision_text = set_processing_failure(state, decision, phase,
                "transaction cache store failed after response headers");
            (void)decision_log_write(state, request, decision, 0, *decision_text);
        }
    } else {
        finish_production_response_transaction(state, request, transaction,
            decision, decision_origin, decision_text, modsec_rc);
    }
}

static void build_modsecurity_request_from_notify(
        const notify_request *request,
        const char *rules_file,
        haproxy_modsecurity_request *modsec_request) {
    memset(modsec_request, 0, sizeof(*modsec_request));
    modsec_request->request_id = request->request_id;
    modsec_request->client_ip = request->has_client_ip ? request->client_ip : NULL;
    modsec_request->client_port = request->has_client_port ? (int)request->client_port : 0;
    modsec_request->server_ip = request->has_server_ip ? request->server_ip : NULL;
    modsec_request->server_port = request->has_server_port ? (int)request->server_port : 0;
    modsec_request->method = notify_request_method(request);
    modsec_request->uri = notify_request_uri(request);
    modsec_request->http_version = request->http_metadata.has_http_version ?
        request->http_metadata.http_version : NULL;
    modsec_request->headers = (const haproxy_modsecurity_header *)request->headers;
    modsec_request->header_count = request->header_count;
    modsec_request->body = request->body;
    modsec_request->body_len = (unsigned int)request->body_len;
    modsec_request->rules_file = rules_file;
}

static void finish_or_store_request_transaction(
        agent_state *state,
        const notify_request *request,
        haproxy_modsecurity_transaction *transaction,
        haproxy_modsecurity_decision *decision,
        spop_ack_decision_origin *decision_origin,
        const char **decision_text) {
    if (transaction == 0) {
        return;
    }
    if (decision->disruptive != 0 || !state->config.response_phases_enabled) {
        if (haproxy_modsecurity_transaction_finish_with_decision(transaction, decision) != 0) {
            *decision_origin = SPOP_ACK_FAILURE_DECISION;
            *decision_text = set_processing_failure(state, decision, decision->phase,
                "transaction finish failed");
            (void)decision_log_write(state, request, decision, 0, *decision_text);
        }
        return;
    }
    if (transaction_cache_store(state, request->request_id, transaction) == 0) {
        return;
    }
    haproxy_modsecurity_transaction_abort_with_error(transaction,
        MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR);
    *decision_origin = SPOP_ACK_FAILURE_DECISION;
    *decision_text = set_processing_failure(state, decision, 2,
        "transaction cache store failed");
    (void)decision_log_write(state, request, decision, 0, *decision_text);
}

static int parse_sample_content_length(const char *text, size_t *length)
{
    const unsigned char *value = (const unsigned char *)text;
    size_t parsed = 0U;
    if (*value == '\0') {
        return -1;
    }
    for (; *value != '\0'; ++value) {
        if (*value < '0' || *value > '9' ||
                parsed > (SIZE_MAX - (*value - '0')) / 10U) {
            return -1;
        }
        parsed = parsed * 10U + (*value - '0');
    }
    *length = parsed;
    return 0;
}

static int notify_request_has_complete_body_sample(const notify_request *request)
{
    size_t declared_length = 0U;
    int has_content_length = 0;

    if (!request->http_metadata.has_http_version ||
            (strcmp(request->http_metadata.http_version, "1.0") != 0 &&
             strcmp(request->http_metadata.http_version, "1.1") != 0 &&
             strcmp(request->http_metadata.http_version, "2.0") != 0) ||
            !request->has_body || !request->has_body_len_arg ||
            (!request->has_headers_bin && !request->has_headers_text) ||
            request->body_len > UINT_MAX ||
            request->body_len != (size_t)request->http_metadata.advertised_body_len) {
        return 0;
    }
    for (unsigned int index = 0U; index < request->header_count; ++index) {
        const runtime_header *header = &request->headers[index];
        if (strcasecmp(header->name, "Transfer-Encoding") == 0) {
            /* body_size is only the currently advertised chunk total for
             * chunked input. This protocol has no trusted HTTP EOM marker. */
            return 0;
        }
        if (strcasecmp(header->name, "Content-Length") == 0) {
            if (has_content_length ||
                    parse_sample_content_length(header->value, &declared_length) != 0) {
                return 0;
            }
            has_content_length = 1;
        }
    }
    /* Only HTTP/1 without framing proves an empty request. HTTP/2 and /3
     * can carry future DATA without Content-Length; no HTTP EOM marker is
     * available here. Positive samples require an unambiguous total. */
    return declared_length == request->body_len &&
        (has_content_length || (request->body_len == 0U &&
         request->http_metadata.has_http_version && request->http_metadata.http_version[0] == '1'));

}

static void process_production_request_notify(
        agent_state *state,
        const notify_request *request,
        haproxy_modsecurity_decision *decision,
        int *modsec_processed,
        spop_ack_decision_origin *decision_origin,
        const char **decision_text,
        char response_handle[HAPROXY_SPOP_RESPONSE_COMPANION_HANDLE_STORAGE]) {
    haproxy_modsecurity_transaction *transaction = 0;
    haproxy_modsecurity_request modsec_request;
    int modsec_rc;

    if (!notify_request_has_required_endpoints(request)) {
        *decision_text = set_admission_failure(decision, 2,
            "missing client or server endpoint");
        decision_log_write(state, request, decision, 0, *decision_text);
        return;
    }
    /* This route owns one complete SPOP sample, not a request streaming
     * protocol. Reject incomplete representation as transport admission, not
     * an Engine body-limit result or an invented inspection prefix. */
    if (!notify_request_has_complete_body_sample(request)) {
        *decision_text = set_admission_failure(decision, 2,
            "incomplete SPOP request body sample is unsupported");
        decision_log_write(state, request, decision, 0, *decision_text);
        return;
    }
    build_modsecurity_request_from_notify(request, 0, &modsec_request);
    modsec_rc = state->config.response_phases_enabled ?
        haproxy_modsecurity_transaction_begin(
            state->engine, &modsec_request, decision, &transaction) :
        haproxy_modsecurity_transaction_begin_request_authorization(
            state->engine, &modsec_request, decision, &transaction);
    if (modsec_rc != 0) {
        const char *reason = decision->log_message[0] != '\0' ?
            decision->log_message : "ModSecurity request processing failed";

        if (transaction != 0) {
            haproxy_modsecurity_transaction_abort(transaction);
            transaction = 0;
        }
        *decision_text = set_processing_failure(state, decision, 2, reason);
    } else {
        *modsec_processed = 1;
        *decision_origin = SPOP_ACK_ENGINE_DECISION;
        if (decision->disruptive != 0) {
            *decision_text = decision->action;
        }
    }
    if (!(modsec_rc == 0 && !decision->disruptive && decision->phase == 2 ?
            decision_log_write_request_complete(state, request, decision,
                *decision_text, transaction) :
            decision_log_write(state, request, decision, *modsec_processed, *decision_text))) {
        if (transaction != NULL) {
            haproxy_modsecurity_transaction_abort(transaction);
        }
        return;
    }
    if (modsec_rc == 0 && decision->disruptive == 0 &&
            strcmp(state->config.response_companion, "native-htx") == 0) {
        struct timespec now;
        uint64_t now_ms;
        msconnector_error companion_error;
        msconnector_error_init(&companion_error);
        if (clock_gettime(CLOCK_MONOTONIC, &now) != 0 ||
                (uint64_t)now.tv_sec > UINT64_MAX / UINT64_C(1000)) {
            haproxy_modsecurity_transaction_abort(transaction);
            transaction = 0;
            *decision_origin = SPOP_ACK_FAILURE_DECISION;
            *decision_text = set_processing_failure(state, decision, 2,
                "response companion clock unavailable");
            (void)decision_log_write(state, request, decision, 0, *decision_text);
        } else {
            now_ms = (uint64_t)now.tv_sec * UINT64_C(1000) +
                (uint64_t)now.tv_nsec / UINT64_C(1000000);
            if (msconnector_response_companion_transport_ensure_running(
                    &state->response_transport, &companion_error) != 1 ||
                    haproxy_modsecurity_transaction_handoff_response_companion(transaction) != 0 ||
                    !haproxy_spop_response_companion_handoff(
                        &state->response_backend, transaction, now_ms,
                        response_handle, &companion_error)) {
                haproxy_modsecurity_transaction_abort(transaction);
                transaction = 0;
                response_handle[0] = '\0';
                *decision_origin = SPOP_ACK_FAILURE_DECISION;
                *decision_text = set_processing_failure(state, decision, 2,
                    "response companion handoff failed closed");
                (void)decision_log_write(state, request, decision, 0, *decision_text);
            } else {
                transaction = 0;
            }
        }
    }
    finish_or_store_request_transaction(state, request, transaction, decision,
        decision_origin, decision_text);
}

static void submit_production_notify_task(
        agent_state *state,
        notify_request *request,
        int phase,
        spop_production_result *result) {
    spop_production_task_context *task_context =
        (spop_production_task_context *)calloc(1U, sizeof(*task_context));

    if (task_context == 0) {
        set_processing_failure(state, result->decision, phase,
            "SPOP owner queue allocation failed");
        *result->decision_text = "owner-queue-unavailable";
        return;
    }
    task_context->state = state;
    /* Transfer parser allocations to the heap task. The caller keeps scalar
     * request fields for the ACK, while a timed-out task retains the payload. */
    task_context->request = *request;
    request->headers = 0;
    request->header_count = 0U;
    request->body = 0;
    request->body_len = 0U;
    if (spop_owner_queue_submit(state, run_spop_production_task,
            task_context, destroy_spop_production_task_context,
            copy_spop_production_task_result, result,
            state->config.spoe_timeout_ms) != 0) {
        /* Submission owns task cleanup on every failure path. */
        set_processing_failure(state, result->decision, phase,
            "SPOP owner queue is unavailable");
        *result->decision_text = "owner-queue-unavailable";
    }
}

static int process_production_notify(
        int fd,
        const spop_frame *frame,
        agent_state *state,
        FILE *log,
        notify_request *request) {
    haproxy_modsecurity_decision decision = {0};
    spop_production_result result = {0};
    spop_buffer ack_payload = {0};
    const char *decision_text = "pass";
    int modsec_processed = 0;
    int enforce;
    spop_ack_decision_origin decision_origin = SPOP_ACK_FAILURE_DECISION;
    int phase = 2;
    if (request->http_metadata.is_response) {
        phase = request->http_metadata.is_response_body ? 4 : 3;
    }
    char response_handle[HAPROXY_SPOP_RESPONSE_COMPANION_HANDLE_STORAGE];

    ensure_notify_request_id(request, frame);
    response_handle[0] = '\0';
    result.decision = &decision;
    result.modsec_processed = &modsec_processed;
    result.decision_origin = &decision_origin;
    result.decision_text = &decision_text;
    result.response_handle = response_handle;
    if (request->http_metadata.is_response && !state->config.response_phases_enabled) {
        /* Reject before owner-queue admission: this agent cannot legitimately
         * own a response transaction, even if the queue is unavailable. */
        decision_text = set_response_phase_disabled_failure(&decision, phase);
        decision_log_write(state, request, &decision, 0, decision_text);
    } else if (!request->http_metadata.is_response &&
            !notify_request_has_required_endpoints(request)) {
        decision_text = set_admission_failure(&decision, phase,
            "missing client or server endpoint");
        decision_log_write(state, request, &decision, 0, decision_text);
    } else {
        submit_production_notify_task(state, request, phase, &result);
    }
    /* No successful ACK, rule block, fail-open fallback, or companion handle
     * publication can hide a mandatory physical event-sink failure. Preserve
     * the existing technical decision; the peer closes this failed operation. */
    if (decision_log_failed(state)) {
        return -1;
    }
    enforce = protocol_failure_requires_enforcement(decision_text) ||
        production_ack_enforces(&state->config, decision_origin);
    if (build_decision_ack_payload(&ack_payload, &decision,
                        safe_decision_reason_code(
                            &decision, modsec_processed, decision_text),
                        enforce, result.response_handle) != 0) {
        log_line(log, "ACK decision variable encoding failed");
        return -1;
    }
    log_line(log,
        "MODSECURITY production decision message=%s request_id=%s phase=%d disruptive=%d status=%d action=%s enforce=%d reason_code=%s",
        request->message_name, request->request_id, decision.phase,
        decision.disruptive, decision.status,
        safe_decision_name(decision_text, &decision), enforce,
        safe_decision_reason_code(&decision, modsec_processed, decision_text));
    return send_frame_timeout(fd, SPOP_FRM_ACK, frame->stream_id,
        frame->frame_id, &ack_payload, state->config.spoe_timeout_ms);
}

static void run_spop_production_task(void *opaque)
{
    spop_production_task_context *context = (spop_production_task_context *)opaque;

    if (decision_log_failed(context->state)) {
        return;
    }
    if (context->request.http_metadata.is_response) {
        process_production_response_notify(context->state, &context->request,
            &context->decision, &context->modsec_processed,
            &context->decision_origin, &context->decision_text);
    } else {
        process_production_request_notify(context->state, &context->request,
            &context->decision, &context->modsec_processed,
            &context->decision_origin, &context->decision_text,
            context->response_handle);
    }
}

static void destroy_spop_production_task_context(void *opaque)
{
    spop_production_task_context *context = opaque;

    if (context == 0) {
        return;
    }
    free_notify_request(&context->request);
    free(context);
}

static void copy_spop_production_task_result(const void *opaque, void *result)
{
    const spop_production_task_context *context = opaque;
    spop_production_result *output = result;

    if (context == 0 || output == 0 || output->decision == 0 ||
            output->modsec_processed == 0 || output->decision_origin == 0 ||
            output->decision_text == 0) {
        return;
    }
    *output->decision = context->decision;
    *output->modsec_processed = context->modsec_processed;
    *output->decision_origin = context->decision_origin;
    if (context->decision_text == context->decision.action) {
        *output->decision_text = output->decision->action;
    } else {
        *output->decision_text = context->decision_text;
    }
    if (output->response_handle != 0) {
        memcpy(output->response_handle, context->response_handle,
            sizeof(context->response_handle));
    }
}
