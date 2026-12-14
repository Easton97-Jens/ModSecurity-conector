/* SPDX-License-Identifier: Apache-2.0 */
/*
 * Agent logs, engine start-up and bounded runtime teardown.
 *
 * Private part of haproxy_spop_diagnostic_runtime.c, which includes its
 * parts in a fixed order as one translation unit. Include it nowhere
 * else: it uses the definitions of the parts before it.
 */

#include "haproxy_spop_runtime_internal.h"

static FILE *open_private_event_stream(const char *path)
{
    int fd = -1;
    FILE *file;
    if (!msconnector_open_private_event_file(path, &fd)) { return NULL; }
    file = fdopen(fd, "a");
    if (file == NULL) { (void)close(fd); }
    return file;
}

static FILE *open_append_file_or_standard(const char *path, FILE *standard_file) {
    char dir[4096];

    if (path == 0 || path[0] == '\0') {
        return 0;
    }
    if (strcmp(path, "-") == 0) {
        return standard_file;
    }
    if (dirname_to_buffer(path, dir, sizeof(dir)) != 0 || mkdir_p(dir) != 0) {
        return 0;
    }
    return open_private_file(path, 1);
}

static int log_streams_share_inode(FILE *left, FILE *right) {
    struct stat left_stat;
    struct stat right_stat;

    if (left == 0 || right == 0 || fileno(left) < 0 || fileno(right) < 0 ||
            fstat(fileno(left), &left_stat) != 0 ||
            fstat(fileno(right), &right_stat) != 0) {
        return -1;
    }
    return left_stat.st_dev == right_stat.st_dev &&
        left_stat.st_ino == right_stat.st_ino;
}

static int open_agent_logs(
        const agent_config *config,
        FILE **log,
        int *log_owned,
        FILE **decision_log,
        int *decision_log_owned) {
    *log = open_append_file_or_standard(config->log_file, stderr);
    *log_owned = *log != 0 && *log != stderr;
    *decision_log = 0;
    *decision_log_owned = 0;
    if (*log == 0) {
        if (stderr != NULL) {
            fprintf(stderr, "failed to open log: %s\n", config->log_file);
        }
        return -1;
    }
    if (config->decision_log[0] == '\0') {
        return 0;
    }
    *decision_log = config->decision_log[0] == '\0' ? stdout :
        open_private_event_stream(config->decision_log);
    if (*decision_log == 0) {
        if (stderr != NULL) {
            fprintf(stderr, "failed to open decision log: %s\n",
                config->decision_log);
        }
        return -1;
    }
    *decision_log_owned = *decision_log != stdout;
    if (log_streams_share_inode(*log, *decision_log) != 0) {
        if (stderr != NULL) {
            fprintf(stderr, "log and decision log must be distinct regular targets\n");
        }
        (void)close_owned_stream(decision_log, *decision_log_owned);
        *decision_log_owned = 0;
        return -1;
    }
    return 0;
}

static int initialize_agent_engine(
        agent_state *state,
        const agent_config *config,
        haproxy_modsecurity_decision *decision) {
    haproxy_modsecurity_engine_config engine_config;

    memset(&engine_config, 0, sizeof(engine_config));
    engine_config.connector_info = "HAProxy ModSecurity SPOA production agent";
    engine_config.modsecurity_conf = config->modsecurity_conf;
    engine_config.crs_root = config->crs_root;
    engine_config.rules_file = config->rules_file;
    engine_config.rules_dir = config->rules_dir;
    return haproxy_modsecurity_engine_create(&engine_config, &state->engine,
        decision);
}

typedef struct spop_transport_stop_context {
    msconnector_response_companion_transport *transport;
    msconnector_error error;
    pthread_mutex_t lock;
    pthread_cond_t completed;
    int done;
    int result;
} spop_transport_stop_context;

static void *spop_transport_stop_thread(void *opaque)
{
    spop_transport_stop_context *context = opaque;
    int result;

    result = msconnector_response_companion_transport_stop(
        context->transport, &context->error);
    if (pthread_mutex_lock(&context->lock) != 0) {
        _Exit(SPOP_OWNER_RESTART_EXIT_CODE);
    }
    context->result = result;
    context->done = 1;
    pthread_cond_broadcast(&context->completed);
    pthread_mutex_unlock(&context->lock);
    return 0;
}

static int spop_transport_stop_bounded(agent_state *state,
        msconnector_error *error)
{
    spop_transport_stop_context context;
    struct timespec deadline;
    pthread_t thread;
    int wait_rc = 0;
    int result;

    memset(&context, 0, sizeof(context));
    context.transport = &state->response_transport;
    msconnector_error_init(&context.error);
    if (pthread_mutex_init(&context.lock, 0) != 0) {
        return 0;
    }
    if (spop_owner_cond_init(&context.completed) != 0) {
        pthread_mutex_destroy(&context.lock);
        return 0;
    }
    if (spop_owner_deadline(&deadline, SPOP_OWNER_SHUTDOWN_WAIT_MS) != 0 ||
            pthread_create(&thread, 0, spop_transport_stop_thread, &context) != 0) {
        pthread_cond_destroy(&context.completed);
        pthread_mutex_destroy(&context.lock);
        return 0;
    }
    if (pthread_mutex_lock(&context.lock) != 0) {
        /* The helper may still reference this stack-backed context.  A
         * process exit is the only safe result if synchronization itself is
         * no longer usable. */
        _Exit(SPOP_OWNER_RESTART_EXIT_CODE);
    }
    while (!context.done && wait_rc == 0) {
        wait_rc = pthread_cond_timedwait(&context.completed, &context.lock,
            &deadline);
    }
    if (!context.done) {
        log_line(state->log,
            "event=spop-response-transport-shutdown-timeout action=controlled-restart reason=transport-not-quiescent exit_code=%d",
            SPOP_OWNER_RESTART_EXIT_CODE);
        _Exit(SPOP_OWNER_RESTART_EXIT_CODE);
    }
    result = context.result;
    if (error != 0) {
        *error = context.error;
    }
    if (pthread_mutex_unlock(&context.lock) != 0) {
        _Exit(SPOP_OWNER_RESTART_EXIT_CODE);
    }
    if (pthread_join(thread, 0) != 0) {
        _Exit(SPOP_OWNER_RESTART_EXIT_CODE);
    }
    pthread_cond_destroy(&context.completed);
    pthread_mutex_destroy(&context.lock);
    return result;
}

static void stop_response_transport_or_exit(agent_state *state)
{
    if (state->response_transport_started) {
        msconnector_error transport_error;
        msconnector_error_init(&transport_error);
        if (spop_transport_stop_bounded(state, &transport_error)) {
            state->response_transport_started = 0;
        } else {
            /* A failed stop means worker/native state may still be live.
             * Do not expire slots, destroy the owner queue, free the backend,
             * tear down the transaction cache, or destroy the engine.  Exit
             * directly so the kernel reclaims all process-owned state. */
            log_line(state->log,
                "event=spop-response-transport-shutdown-failed action=controlled-restart reason=transport-cleanup-incomplete exit_code=%d",
                SPOP_OWNER_RESTART_EXIT_CODE);
            _Exit(SPOP_OWNER_RESTART_EXIT_CODE);
        }
    }
}

static void destroy_agent_owner_queue_or_exit(agent_state *state)
{
    if (state->owner_queue.initialized &&
            spop_owner_queue_destroy(state) != 0) {
        /* No caller-owned or native object is safe to tear down while the
         * owner can still access this stack-backed state. */
        _Exit(SPOP_OWNER_RESTART_EXIT_CODE);
    }
}

static void expire_agent_response_backend(agent_state *state)
{
    if (state->response_backend_initialized) {
        /* Finalizers may still need backend bookkeeping while the owner drains. */
        haproxy_spop_response_companion_backend_expire(
            &state->response_backend, UINT64_MAX);
    }
}

static void destroy_agent_response_backend_or_exit(agent_state *state)
{
    if (state->response_backend_initialized) {
        msconnector_error backend_error;
        msconnector_error_init(&backend_error);
        if (haproxy_spop_response_companion_backend_destroy(
                &state->response_backend, &backend_error)) {
            state->response_backend_initialized = 0;
            free(state->response_slots);
            state->response_slots = NULL;
            return;
        }
        log_line(state->log,
            "event=spop-response-backend-shutdown-failed action=controlled-restart reason=backend-destroy-failed exit_code=%d",
            SPOP_OWNER_RESTART_EXIT_CODE);
        _Exit(SPOP_OWNER_RESTART_EXIT_CODE);
    }
}

static int close_agent_owned_streams(FILE **log, int log_owned,
        FILE **decision_log, int decision_log_owned)
{
    int cleanup_failed = 0;

    if (close_owned_stream(decision_log, decision_log_owned) != 0) {
        cleanup_failed = 1;
    }
    if (close_owned_stream(log, log_owned) != 0) {
        cleanup_failed = 1;
    }
    return cleanup_failed;
}

static int destroy_agent_runtime(
        agent_state *state,
        int listen_fd,
        FILE **log,
        int log_owned,
        FILE **decision_log,
        int decision_log_owned) {
    int cleanup_failed = 0;
    int restart_required;

    if (state == NULL) {
        cleanup_failed = close_agent_owned_streams(log, log_owned,
            decision_log, decision_log_owned);
        return cleanup_failed ? SPOP_RUNTIME_CLEANUP_FAILURE : 0;
    }
    if (listen_fd >= 0) {
        spop_owner_queue_set_listener(state, -1);
        if (close(listen_fd) != 0) {
            cleanup_failed = 1;
        }
    }
    stop_response_transport_or_exit(state);
    /* Snapshot the terminal disposition before teardown so the caller's
     * result is stable.  The atomic flag is independent of mutex lifetime. */
    restart_required = spop_owner_queue_requires_restart(state);
    if (restart_required && spop_owner_queue_destroy(state) != 0) {
        /* The owner still reaches this stack-backed agent_state and may
         * later write through its logs/backend/task context.  Returning,
         * closing those streams, or running destructors would create a
         * use-after-return/use-after-close.  _Exit terminates every
         * thread and lets the kernel reclaim descriptors while the
         * supervisor observes the documented restart status. */
        _Exit(SPOP_OWNER_RESTART_EXIT_CODE);
    }
    expire_agent_response_backend(state);
    destroy_agent_owner_queue_or_exit(state);
    destroy_agent_response_backend_or_exit(state);
    transaction_cache_destroy(state);
    if (state->engine != NULL) {
        haproxy_modsecurity_engine_destroy(state->engine);
    }
    cleanup_failed |= close_agent_owned_streams(log, log_owned,
        decision_log, decision_log_owned);
    if (state->decision_log_lock_initialized) {
        if (pthread_mutex_destroy(&state->decision_log_lock) != 0) {
            cleanup_failed = 1;
        }
        state->decision_log_lock_initialized = 0;
    }
    if (restart_required) {
        return SPOP_OWNER_RESTART_EXIT_CODE;
    }
    return cleanup_failed ? SPOP_RUNTIME_CLEANUP_FAILURE : 0;
}

static int initialize_native_response_companion(
        agent_state *state,
        const agent_config *config)
{
    msconnector_response_companion_backend backend_vtable;
    msconnector_error companion_error;
    size_t capacity = config->max_transactions > 0U ? config->max_transactions : 4096U;

    if (config->response_companion_uid != (unsigned int)geteuid() ||
            config->response_companion_gid != (unsigned int)getegid() ||
            config->response_companion_socket[0] == '\0') {
        fprintf(stderr, "native-htx companion requires explicit private socket, matching uid/gid\n");
        return -1;
    }
    state->response_slots = calloc(capacity, sizeof(*state->response_slots));
    if (state->response_slots == NULL) {
        fprintf(stderr, "failed to allocate response companion slots\n");
        return -1;
    }
    msconnector_error_init(&companion_error);
    if (!haproxy_spop_response_companion_backend_init(
            &state->response_backend, state->response_slots, capacity,
            config->response_body_timeout_ms > 0U ?
                config->response_body_timeout_ms : 5000U,
            state, spop_response_companion_owner_dispatch, &companion_error)) {
        fprintf(stderr, "failed to initialize response companion backend: %s\n",
            companion_error.message != NULL ? companion_error.message : "unknown");
        return -1;
    }
    state->response_backend_initialized = 1;
    haproxy_spop_response_companion_backend_vtable(
        &state->response_backend, &backend_vtable);
    msconnector_error_init(&companion_error);
    if (!msconnector_response_companion_transport_init_with_backend(
            &state->response_transport, &backend_vtable,
            &(msconnector_response_companion_transport_options){
                "haproxy-spoe-spop", config->response_companion_socket,
                SPOP_BRIDGE_MAX_HEADERS, 65536U,
                config->spoe_timeout_ms},
            &companion_error) ||
            !msconnector_response_companion_transport_start(
                &state->response_transport, &companion_error)) {
        fprintf(stderr, "failed to start response companion transport: %s\n",
            companion_error.message != NULL ? companion_error.message : "unknown");
        return -1;
    }
    state->response_transport_started = 1;
    return 0;
}

int run_agent_server(const agent_config *config) {
    int listen_fd = -1;
    unsigned int bound_port;
    FILE *log = 0;
    FILE *decision_log = 0;
    int log_owned = 0;
    int decision_log_owned = 0;
    agent_state state;
    haproxy_modsecurity_decision decision;
    int rc = 77;

    memset(&state, 0, sizeof(state));
    state.config = *config;
    if (pthread_mutex_init(&state.decision_log_lock, 0) != 0) {
        fprintf(stderr, "failed to initialize decision log lock\n");
        return 77;
    }
    state.decision_log_lock_initialized = 1;
    if (open_agent_logs(config, &log, &log_owned, &decision_log,
            &decision_log_owned) != 0) {
        goto cleanup;
    }
    state.log = log;
    state.decision_log = decision_log;
    if (initialize_agent_engine(&state, config, &decision) != 0) {
        fprintf(stderr, "failed to initialize ModSecurity engine: %s\n",
            decision.log_message[0] != '\0' ? decision.log_message : "unknown");
        goto cleanup;
    }
    if (transaction_cache_init(&state) != 0) {
        fprintf(stderr, "failed to allocate transaction cache\n");
        goto cleanup;
    }
    if (spop_owner_queue_init(&state) != 0) {
        fprintf(stderr, "failed to initialize SPOP owner queue\n");
        goto cleanup;
    }
    if (strcmp(config->response_companion, "native-htx") == 0 &&
            initialize_native_response_companion(&state, config) != 0) {
        goto cleanup;
    }
    listen_fd = bind_localhost(config->host, config->port, &bound_port);
    if (listen_fd < 0) {
        fprintf(stderr, "failed to bind %s:%u\n", config->host, config->port);
        goto cleanup;
    }
    spop_owner_queue_set_listener(&state, listen_fd);
    if (write_server_runtime_files(config->pid_file, config->port_file,
            config->ready_file, bound_port) != 0) {
        goto cleanup;
    }
    log_line(log,
        "HAProxy ModSecurity SPOA production agent listening on %s:%u rules_file=%s rules_dir=%s modsecurity_conf=%s crs_root=%s mode=%s fail_mode=%s response_phases=%d",
        config->host, bound_port, config->rules_file, config->rules_dir,
        config->modsecurity_conf, config->crs_root, config->mode,
        config->fail_mode, config->response_phases_enabled);
    {
        const spop_accept_loop_config accept_config = {
            listen_fd, &state, log, 0, 0, 0,
            state.config.spoe_timeout_ms, state.config.worker_count
        };
        rc = accept_loop(&accept_config);
    }
cleanup:
    {
        int cleanup_rc = destroy_agent_runtime(&state, listen_fd, &log, log_owned,
            &decision_log, decision_log_owned);
        if (cleanup_rc != 0) {
            rc = cleanup_rc;
        }
    }
    return rc;
}
