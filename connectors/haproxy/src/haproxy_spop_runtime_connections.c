/* SPDX-License-Identifier: Apache-2.0 */
/*
 * Legacy evaluation, NOTIFY dispatch, connection workers and accept loop.
 *
 * Private part of haproxy_spop_diagnostic_runtime.c, which includes its
 * parts in a fixed order as one translation unit. Include it nowhere
 * else: it uses the definitions of the parts before it.
 */

#include "haproxy_spop_runtime_internal.h"

static int evaluate_legacy_notify(
        const notify_request *request,
        const char *rules_file,
        const char *crs_preamble_file,
        FILE *log,
        haproxy_modsecurity_decision *decision) {
    haproxy_modsecurity_request modsec_request;

    if (rules_file != 0 && rules_file[0] != '\0') {
        build_modsecurity_request_from_notify(request, rules_file,
            &modsec_request);
        log_line(log, "rules file loaded path=%s", rules_file);
        return haproxy_modsecurity_eval_request(&modsec_request, decision);
    }
    if ((!request->has_test_header || request->test_header[0] == '\0') &&
            crs_preamble_file != 0 && crs_preamble_file[0] != '\0') {
        log_line(log, "CRS loaded preamble=%s", crs_preamble_file);
        return haproxy_modsecurity_crs_sqli_eval(
            notify_request_method(request), notify_request_uri(request),
            notify_request_host(request),
            crs_preamble_file, decision);
    }
    return haproxy_modsecurity_phase1_header_eval(
        notify_request_method(request), notify_request_path(request),
        notify_request_host(request), notify_test_header(request), decision);
}

static int send_legacy_decision_ack(
        int fd,
        const spop_frame *frame,
        const haproxy_modsecurity_decision *decision,
        FILE *log) {
    spop_buffer ack_payload;

    ack_payload.len = 0;
    if (decision->disruptive == 0 ||
        (decision->status != 403 && decision->body_limit == 0)) {
        log_line(log, "ACK empty sent");
        return send_frame(fd, SPOP_FRM_ACK, frame->stream_id, frame->frame_id,
            &ack_payload);
    }
    if (build_set_var_blocked_payload(&ack_payload) != 0) {
        log_line(log, "ACK set-var txn.blocked true encoding failed");
        return -1;
    }
    log_line(log, "ACK set-var txn.blocked true sent");
    return send_frame(fd, SPOP_FRM_ACK, frame->stream_id, frame->frame_id,
        &ack_payload);
}

static int process_legacy_notify(
        int fd,
        const spop_frame *frame,
        FILE *log,
        const char *rules_file,
        const char *crs_preamble_file,
        const notify_request *request) {
    haproxy_modsecurity_decision decision;
    int modsec_rc;

    if (pthread_mutex_lock(&legacy_evaluation_lock) != 0) {
        return -1;
    }
    modsec_rc = evaluate_legacy_notify(request, rules_file, crs_preamble_file,
        log, &decision);
    (void)pthread_mutex_unlock(&legacy_evaluation_lock);
    if (modsec_rc != 0) {
        log_line(log, "MODSECURITY live binding failed status=%d rule_id=%d",
            decision.status, decision.rule_id);
        return send_empty_ack(fd, frame, 2000U);
    }
    log_line(log, "MODSECURITY live decision disruptive=%d status=%d",
        decision.disruptive, decision.status);
    return send_legacy_decision_ack(fd, frame, &decision, log);
}

static int handle_notify_frame(
        int fd,
        const spop_frame *frame,
        agent_state *state,
        FILE *log,
        const char *rules_file,
        const char *crs_preamble_file) {
    notify_request request;
    int rc;

    log_line(log, "NOTIFY received stream=%llu frame=%llu",
        (unsigned long long)frame->stream_id, (unsigned long long)frame->frame_id);
    if (parse_notify_payload(frame->payload, frame->payload_len, &request) != 0) {
        log_line(log, "NOTIFY request argument extraction failed");
        if (state != 0 && state->engine != 0) {
            if (send_malformed_notify_outcome(fd, frame, state, log) != 0) {
                log_line(log, "malformed NOTIFY deny outcome write failed; closing peer");
            }
        } else {
            log_line(log, "malformed NOTIFY rejected without ACK in legacy mode");
        }
        free_notify_request(&request);
        /* The peer must not continue after malformed input, even if production
         * emitted a bounded deny/400 outcome before closing the connection. */
        return -1;
    }
    log_line(log,
        "NOTIFY request metadata method_present=%d path_present=%d uri_present=%d host_present=%d test_header_present=%d headers=%u body_len=%lu",
        request.has_method, request.has_path, request.has_uri, request.has_host,
        request.has_test_header, request.header_count, (unsigned long)request.body_len);
    if (!request.http_metadata.is_response && (!request.has_host ||
            request.host[0] == '\0')) {
        log_line(log, "NOTIFY rejected: missing request host");
        free_notify_request(&request);
        send_agent_disconnect(fd, 4, "missing request host",
            state != 0 && state->engine != 0 ? state->config.spoe_timeout_ms :
            SPOP_LEGACY_TIMEOUT_MS);
        return -1;
    }
    if (state != 0 && state->engine != 0) {
        rc = process_production_notify(fd, frame, state, log, &request);
    } else {
        rc = process_legacy_notify(fd, frame, log, rules_file,
            crs_preamble_file, &request);
    }
    free_notify_request(&request);
    return rc;
}

static int handle_connection(int fd, agent_state *state, FILE *log,
        const char *rules_file, const char *crs_preamble_file,
        unsigned int peer_timeout_ms) {
    spop_frame frame;
    hello_info hello;
    unsigned int timeout_ms = peer_timeout_ms;

    if (timeout_ms == 0U) {
        timeout_ms = state != 0 ? state->config.spoe_timeout_ms :
            SPOP_LEGACY_TIMEOUT_MS;
    }

    if (recv_frame(fd, &frame, timeout_ms) != 0 || frame.type != SPOP_FRM_HAPROXY_HELLO ||
        parse_hello_payload(frame.payload, frame.payload_len, &hello) != 0) {
        log_line(log, "connection rejected during HELLO");
        send_agent_disconnect(fd, 4, "invalid hello", timeout_ms);
        return -1;
    }
    log_line(log, "HELLO received healthcheck=%d max_frame_size=%u", hello.healthcheck, hello.max_frame_size);
    if (send_agent_hello(fd, hello.max_frame_size, timeout_ms) != 0) {
        return -1;
    }
    if (hello.healthcheck) {
        log_line(log, "healthcheck completed");
        return 0;
    }

    while (!stop_requested) {
        if (recv_frame(fd, &frame, timeout_ms) != 0) {
            return 0;
        }
        if (frame.type == SPOP_FRM_NOTIFY) {
            if (handle_notify_frame(fd, &frame, state, log, rules_file,
                    crs_preamble_file) != 0) {
                return -1;
            }
            continue;
        }
        if (frame.type == SPOP_FRM_HAPROXY_DISCONNECT) {
            unsigned int status_code = 0;
            char message[256];
            parse_disconnect_payload(frame.payload, frame.payload_len,
                &status_code, message, sizeof(message));
            log_line(log, "DISCONNECT received status=%u message_present=%d",
                status_code, message[0] != '\0');
            send_agent_disconnect(fd, 0, "normal", timeout_ms);
            return 0;
        }
        log_line(log, "unsupported frame type=%u", frame.type);
        send_agent_disconnect(fd, 4, "unsupported frame", timeout_ms);
        return -1;
    }
    return 0;
}

int bind_localhost(const char *host, unsigned int port, unsigned int *bound_port) {
    int fd;
    int yes = 1;
    struct sockaddr_in addr;
    socklen_t addr_len = sizeof(addr);

    /* SPOP has no TLS, peer identity, or authentication mechanism.  This
     * repository-owned agent is intentionally local-only; reject a wildcard
     * or routable address even if a caller bypassed config validation. */
    if (!valid_loopback_host(host)) {
        return -1;
    }
    fd = socket(AF_INET, SOCK_STREAM, 0);
    if (fd < 0) {
        return -1;
    }
    setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &yes, sizeof(yes));
    memset(&addr, 0, sizeof(addr));
    addr.sin_family = AF_INET;
    addr.sin_port = htons((uint16_t)port);
    if (inet_pton(AF_INET, host, &addr.sin_addr) != 1 ||
        bind(fd, (struct sockaddr *)&addr, sizeof(addr)) != 0 ||
        listen(fd, 16) != 0 ||
        getsockname(fd, (struct sockaddr *)&addr, &addr_len) != 0) {
        close(fd);
        return -1;
    }
    *bound_port = ntohs(addr.sin_port);
    return fd;
}

typedef struct spop_connection_gate {
    pthread_mutex_t lock;
    pthread_cond_t changed;
    unsigned int active;
    unsigned int limit;
} spop_connection_gate;

typedef struct spop_connection_task {
    int fd;
    agent_state *state;
    FILE *log;
    const char *rules_file;
    const char *crs_preamble_file;
    unsigned int timeout_ms;
    spop_connection_gate *gate;
} spop_connection_task;

typedef enum spop_connection_worker_result {
    SPOP_CONNECTION_WORKER_SHORTAGE = -1,
    SPOP_CONNECTION_WORKER_STARTED = 0,
    SPOP_CONNECTION_WORKER_CAPACITY_REJECTED = 1,
    SPOP_CONNECTION_WORKER_STOPPED = 2
} spop_connection_worker_result;

static void *spop_connection_thread(void *opaque) {
    spop_connection_task *task = (spop_connection_task *)opaque;
    int connection_rc;

    connection_rc = handle_connection(task->fd, task->state, task->log,
        task->rules_file, task->crs_preamble_file, task->timeout_ms);
    if (connection_rc != 0) {
        log_peer_failure_rate_limited(task->log);
    }
    close(task->fd);
    pthread_mutex_lock(&task->gate->lock);
    if (task->gate->active > 0U) {
        task->gate->active--;
    }
    pthread_cond_broadcast(&task->gate->changed);
    pthread_mutex_unlock(&task->gate->lock);
    free(task);
    return 0;
}

static int spawn_spop_connection_worker(
        const spop_accept_loop_config *config,
        spop_connection_gate *gate,
        const pthread_attr_t *detached_attributes,
        int fd,
        uint64_t *last_capacity_rejection_log_ms) {
    spop_connection_task *task;
    pthread_t thread;

    pthread_mutex_lock(&gate->lock);
    if (stop_requested) {
        pthread_mutex_unlock(&gate->lock);
        close(fd);
        return SPOP_CONNECTION_WORKER_STOPPED;
    }
    if (gate->active >= gate->limit) {
        uint64_t now = monotonic_milliseconds();

        pthread_mutex_unlock(&gate->lock);
        close(fd);
        /* A peer flood must not turn its own rejection evidence into an
         * unbounded log-file allocation. The accept loop is the only
         * writer of this counter, so one bounded event per second is
         * sufficient for operators without a shared lock. */
        if (now == 0U || *last_capacity_rejection_log_ms == 0U ||
                now < *last_capacity_rejection_log_ms ||
                now - *last_capacity_rejection_log_ms >= 1000U) {
            log_line(config->log,
                "event=spop-peer-capacity-rejected action=close reason=worker-capacity");
            *last_capacity_rejection_log_ms = now;
        }
        return SPOP_CONNECTION_WORKER_CAPACITY_REJECTED;
    }
    gate->active++;
    pthread_mutex_unlock(&gate->lock);

    task = calloc(1U, sizeof(*task));
    if (task == 0) {
        pthread_mutex_lock(&gate->lock);
        gate->active--;
        pthread_cond_broadcast(&gate->changed);
        pthread_mutex_unlock(&gate->lock);
        close(fd);
        return SPOP_CONNECTION_WORKER_SHORTAGE;
    }
    task->fd = fd;
    task->state = config->state;
    task->log = config->log;
    task->rules_file = config->rules_file;
    task->crs_preamble_file = config->crs_preamble_file;
    task->timeout_ms = config->timeout_ms;
    task->gate = gate;
    if (pthread_create(&thread, detached_attributes,
            spop_connection_thread, task) != 0) {
        free(task);
        pthread_mutex_lock(&gate->lock);
        gate->active--;
        pthread_cond_broadcast(&gate->changed);
        pthread_mutex_unlock(&gate->lock);
        close(fd);
        return SPOP_CONNECTION_WORKER_SHORTAGE;
    }
    return SPOP_CONNECTION_WORKER_STARTED;
}

typedef enum spop_accept_iteration_result {
    SPOP_ACCEPT_ITERATION_COUNT = 0,
    SPOP_ACCEPT_ITERATION_CONTINUE = 1,
    SPOP_ACCEPT_ITERATION_STOP = 2
} spop_accept_iteration_result;

/* Only the accept loop runs this. Too few descriptors, threads or memory must
 * not end the agent, because the peers would then get no decision at all. */
static void pause_after_spop_shortage(FILE *log, const char *stage) {
    static uint64_t last_log_ms = 0U;
    const uint64_t now = monotonic_milliseconds();

    /* At most one event in five seconds, as a series can last long. */
    if (now == 0U || last_log_ms == 0U || now < last_log_ms ||
            now - last_log_ms >= 5000U) {
        log_line(log, "event=spop-resource-shortage action=retry stage=%s", stage);
        last_log_ms = now;
    }
    msconnector_accept_pause();
}

static int handle_spop_accept_error(const agent_state *state, FILE *log,
        int *loop_rc) {
    if (spop_owner_queue_requires_restart(state)) {
        *loop_rc = SPOP_OWNER_RESTART_EXIT_CODE;
        return 1;
    }
    if (errno != EINTR) {
        if (msconnector_accept_error_is_shortage(errno)) {
            pause_after_spop_shortage(log, "accept");
            return stop_requested != 0;
        }
        if (msconnector_accept_error_is_transient(errno)) {
            return stop_requested != 0;
        }
        log_line(log, "accept failed errno=%d", errno);
        *loop_rc = 1;
        return 1;
    }
    return stop_requested != 0;
}

static spop_accept_iteration_result process_spop_worker_result(
        spop_connection_worker_result worker_result, FILE *log) {
    if (worker_result == SPOP_CONNECTION_WORKER_SHORTAGE) {
        pause_after_spop_shortage(log, "worker");
        return SPOP_ACCEPT_ITERATION_CONTINUE;
    }
    if (worker_result == SPOP_CONNECTION_WORKER_CAPACITY_REJECTED) {
        return SPOP_ACCEPT_ITERATION_CONTINUE;
    }
    if (worker_result == SPOP_CONNECTION_WORKER_STOPPED) {
        return SPOP_ACCEPT_ITERATION_STOP;
    }
    return SPOP_ACCEPT_ITERATION_COUNT;
}

int accept_loop(const spop_accept_loop_config *config) {
    const int listen_fd = config->listen_fd;
    const agent_state *state = config->state;
    FILE *log = config->log;
    const int max_connections = config->max_connections;
    const unsigned int worker_limit = config->worker_limit;
    int handled = 0;
    int loop_running = 1;
    int loop_rc = 0;
    uint64_t last_capacity_rejection_log_ms = 0U;
    spop_connection_gate gate;
    pthread_attr_t detached_attributes;

    memset(&gate, 0, sizeof(gate));
    gate.limit = worker_limit >= SPOP_MIN_WORKER_COUNT ? worker_limit : 8U;
    if (pthread_mutex_init(&gate.lock, 0) != 0) {
        return 1;
    }
    if (pthread_cond_init(&gate.changed, 0) != 0) {
        pthread_mutex_destroy(&gate.lock);
        return 1;
    }
    if (pthread_attr_init(&detached_attributes) != 0) {
        pthread_cond_destroy(&gate.changed);
        pthread_mutex_destroy(&gate.lock);
        return 1;
    }
    if (pthread_attr_setdetachstate(&detached_attributes,
            PTHREAD_CREATE_DETACHED) != 0) {
        pthread_attr_destroy(&detached_attributes);
        pthread_cond_destroy(&gate.changed);
        pthread_mutex_destroy(&gate.lock);
        return 1;
    }

    stop_requested = 0;
    if (install_signal_handlers() != 0) {
        log_line(log, "failed to install signal handlers errno=%d", errno);
        pthread_attr_destroy(&detached_attributes);
        pthread_cond_destroy(&gate.changed);
        pthread_mutex_destroy(&gate.lock);
        return 1;
    }
    while (loop_running && !stop_requested &&
            !spop_owner_queue_requires_restart(state) &&
            (max_connections <= 0 || handled < max_connections)) {
        int fd = accept(listen_fd, 0, 0);
        if (fd < 0) {
            if (handle_spop_accept_error(state, log, &loop_rc)) {
                loop_running = 0;
            }
            continue;
        }
        {
            const spop_connection_worker_result worker_result =
                spawn_spop_connection_worker(config, &gate,
                    &detached_attributes, fd,
                    &last_capacity_rejection_log_ms);

            const spop_accept_iteration_result iteration_result =
                process_spop_worker_result(worker_result, log);
            if (iteration_result == SPOP_ACCEPT_ITERATION_STOP) {
                loop_running = 0;
                continue;
            }
            if (iteration_result == SPOP_ACCEPT_ITERATION_CONTINUE) {
                continue;
            }
        }
        handled++;
    }
    pthread_mutex_lock(&gate.lock);
    while (gate.active != 0U) {
        pthread_cond_wait(&gate.changed, &gate.lock);
    }
    pthread_mutex_unlock(&gate.lock);
    if (spop_owner_queue_requires_restart(state)) {
        loop_rc = SPOP_OWNER_RESTART_EXIT_CODE;
    }
    pthread_attr_destroy(&detached_attributes);
    pthread_cond_destroy(&gate.changed);
    pthread_mutex_destroy(&gate.lock);
    return loop_rc;
}

int write_server_runtime_files(
        const char *pid_file,
        const char *port_file,
        const char *ready_file,
        unsigned int bound_port) {
    if (pid_file != 0 && pid_file[0] != '\0' &&
            write_process_id_file(pid_file, getpid()) != 0) {
        return -1;
    }
    if (port_file != 0 && port_file[0] != '\0' &&
            write_unsigned_text_file(port_file, bound_port) != 0) {
        return -1;
    }
    if (ready_file != 0 && ready_file[0] != '\0' &&
            write_text_contents(ready_file, "ready\n") != 0) {
        return -1;
    }
    return 0;
}

int run_server(const legacy_server_config *config) {
    int listen_fd;
    unsigned int bound_port;
    FILE *log;
    int accept_rc;

    log = open_private_file(config->log_file, 1);
    if (log == 0) {
        fprintf(stderr, "failed to open log: %s\n", config->log_file);
        return 77;
    }
    listen_fd = bind_localhost(config->host, config->port, &bound_port);
    if (listen_fd < 0) {
        fprintf(stderr, "failed to bind %s:%u\n", config->host, config->port);
        fclose(log);
        return 77;
    }
    if (write_server_runtime_files(config->pid_file, config->port_file,
            config->ready_file, bound_port) != 0) {
        close(listen_fd);
        fclose(log);
        return 77;
    }
    log_line(log, "legacy SPOP compatibility server listening on %s:%u rules_file=%s",
        config->host, bound_port,
        config->rules_file != 0 ? config->rules_file : "");
    {
        const spop_accept_loop_config accept_config = {
            listen_fd, 0, log, 0, config->rules_file,
            config->crs_preamble_file, 2000U, 8U
        };
        accept_rc = accept_loop(&accept_config);
    }
    close(listen_fd);
    fclose(log);
    return accept_rc == 0 ? 0 : 1;
}
