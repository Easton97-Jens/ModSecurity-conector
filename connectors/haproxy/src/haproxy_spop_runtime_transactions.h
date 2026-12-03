/* SPDX-License-Identifier: Apache-2.0 */
/*
 * Peer limits, transaction cache and NOTIFY failure outcomes.
 *
 * Private part of haproxy_spop_diagnostic_runtime.c, which includes its
 * parts in a fixed order as one translation unit. Include it nowhere
 * else: it uses the definitions of the parts before it.
 */

static int production_config_has_safe_peer_limits(const agent_config *config) {
    if (config == 0 || config->worker_count < SPOP_MIN_WORKER_COUNT ||
            config->worker_count > SPOP_MAX_WORKER_COUNT ||
            config->max_transactions == 0U ||
            config->max_transactions > SPOP_MAX_TRANSACTIONS ||
            config->max_transactions >
                SPOP_MAX_TRANSACTION_SLOTS_TOTAL / config->worker_count) {
        return 0;
    }
    return 1;
}

static int transaction_cache_init(agent_state *state) {
    size_t capacity;

    if (state == 0 || !production_config_has_safe_peer_limits(&state->config)) {
        return -1;
    }
    capacity = state->config.max_transactions > 0U ?
        state->config.max_transactions : SPOP_DEFAULT_MAX_TRANSACTIONS;
    if (capacity > SIZE_MAX / sizeof(*state->transactions)) {
        return -1;
    }
    state->transactions = (transaction_slot *)calloc(capacity, sizeof(*state->transactions));
    if (state->transactions == 0) {
        return -1;
    }
    state->transaction_capacity = capacity;
    return 0;
}

static transaction_slot *transaction_slot_find(agent_state *state, const char *request_id) {
    if (state == 0 || request_id == 0 || request_id[0] == '\0') {
        return 0;
    }
    for (size_t i = 0; i < state->transaction_capacity; ++i) {
        if (state->transactions[i].transaction != 0 &&
                strcmp(state->transactions[i].request_id, request_id) == 0) {
            return &state->transactions[i];
        }
    }
    return 0;
}

static void transaction_slot_clear(transaction_slot *slot, int finish) {
    if (slot == 0) {
        return;
    }
    if (slot->transaction != 0) {
        if (finish) {
            haproxy_modsecurity_transaction_finish(slot->transaction);
        } else {
            haproxy_modsecurity_transaction_abort(slot->transaction);
        }
    }
    memset(slot, 0, sizeof(*slot));
}

static transaction_slot *transaction_slot_for_store(agent_state *state) {
    size_t oldest = 0U;

    for (size_t i = 0; i < state->transaction_capacity; ++i) {
        if (state->transactions[i].transaction == 0) {
            return &state->transactions[i];
        }
        if (state->transactions[i].updated < state->transactions[oldest].updated) {
            oldest = i;
        }
    }
    /* An evicted slot may still be waiting for response-body EOS.  Finishing
     * it would falsely claim P4 completion; eviction is an abort/cleanup
     * boundary until SPOE/SPOP carries an actual HTTP EOS indication. */
    transaction_slot_clear(&state->transactions[oldest], 0);
    return &state->transactions[oldest];
}

static void transaction_cache_expire(agent_state *state) {
    time_t now;
    unsigned long timeout_seconds;

    if (state == 0 || state->transactions == 0 ||
            state->config.response_body_timeout_ms == 0U) {
        return;
    }
    now = time(0);
    timeout_seconds = ((unsigned long)state->config.response_body_timeout_ms + 999UL) /
        1000UL;
    for (size_t i = 0; i < state->transaction_capacity; ++i) {
        transaction_slot *slot = &state->transactions[i];
        if (slot->transaction != 0 && now >= slot->updated &&
                (unsigned long)(now - slot->updated) >= timeout_seconds) {
            /* A timeout is not a successful P4 completion. */
            transaction_slot_clear(slot, 0);
        }
    }
}

static int transaction_cache_store(
        agent_state *state,
        const char *request_id,
        haproxy_modsecurity_transaction *transaction) {
    transaction_slot *slot;

    if (state == 0 || request_id == 0 || request_id[0] == '\0' || transaction == 0) {
        return -1;
    }
    transaction_cache_expire(state);
    slot = transaction_slot_find(state, request_id);
    if (slot != 0) {
        /* A duplicate request ID must not finish and replace an active
         * transaction: its response phase still belongs to the original
         * request.  The caller owns (and will finish) the newly created
         * transaction on this failure path. */
        return -1;
    }
    slot = transaction_slot_for_store(state);
    copy_spop_string(slot->request_id, sizeof(slot->request_id),
        (const unsigned char *)request_id,
        safe_cstring_length(request_id, RUNTIME_TEXT_LIMIT));
    slot->transaction = transaction;
    slot->updated = time(0);
    return 0;
}

static haproxy_modsecurity_transaction *transaction_cache_take(
        agent_state *state,
        const char *request_id) {
    transaction_slot *slot;
    haproxy_modsecurity_transaction *transaction;

    transaction_cache_expire(state);
    slot = transaction_slot_find(state, request_id);
    if (slot == 0) {
        return 0;
    }
    transaction = slot->transaction;
    memset(slot, 0, sizeof(*slot));
    return transaction;
}

static void transaction_cache_destroy(agent_state *state) {
    if (state == 0 || state->transactions == 0) {
        return;
    }
    for (size_t i = 0; i < state->transaction_capacity; ++i) {
        /* Shutdown is cleanup, not proof that a pending response reached EOS. */
        transaction_slot_clear(&state->transactions[i], 0);
    }
    free(state->transactions);
    state->transactions = 0;
    state->transaction_capacity = 0;
}

static void runtime_init_decision(
        haproxy_modsecurity_decision *decision,
        int phase,
        const char *action,
        int status,
        const char *message) {
    const char *safe_action = action != 0 ? action : "pass";
    const char *safe_message = message != 0 ? message : "";

    memset(decision, 0, sizeof(*decision));
    decision->phase = phase;
    decision->status = status;
    copy_cstring(decision->action, sizeof(decision->action), safe_action);
    copy_cstring(decision->log_message, sizeof(decision->log_message), safe_message);
}

static int send_empty_ack(int fd, const spop_frame *frame, unsigned int timeout_ms) {
    spop_buffer ack_payload = {0};

    ack_payload.len = 0;
    return send_frame_timeout(fd, SPOP_FRM_ACK, frame->stream_id,
        frame->frame_id, &ack_payload, timeout_ms);
}

static void ensure_notify_request_id(notify_request *request, const spop_frame *frame) {
    if (request->has_request_id && request->request_id[0] != '\0') {
        return;
    }
    (void)snprintf(request->request_id, sizeof(request->request_id),
        "stream-%llu-frame-%llu", (unsigned long long)frame->stream_id,
        (unsigned long long)frame->frame_id);
    request->has_request_id = 1;
}

static const char *set_processing_failure(
        const agent_state *state,
        haproxy_modsecurity_decision *decision,
        int phase,
        const char *reason) {
    char retained_reason[sizeof(decision->log_message)];
    const msconnector_transaction_error_class retained_class =
        decision->error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE ?
        decision->error_class : MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR;
    const int retained_phase = decision->error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE ?
        decision->phase : phase;
    (void)state;
    /* Processing/API errors remain technical failures in observer and open modes. */
    copy_cstring(retained_reason, sizeof(retained_reason), reason != NULL ? reason : "");
    runtime_init_decision(decision, retained_phase, "deny", 503, retained_reason);
    decision->error_class = retained_class;
    decision->disruptive = 1;
    return "fail-closed";
}

static const char *set_admission_failure(
        haproxy_modsecurity_decision *decision,
        int phase,
        const char *reason) {
    runtime_init_decision(decision, phase, "deny", 503, reason);
    decision->error_class = MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR;
    decision->disruptive = 1;
    return "admission-failure";
}

/* Response notifications are a second leg of the same canonical
 * transaction.  A missing, expired, or late cache entry is a correlation
 * failure, not an engine failure that may inherit fail-open policy: allowing
 * the response would silently skip P3/P4.  Keep this deterministic and
 * terminal, and let the normal decision/event/ACK path expose the error. */
static const char *set_response_correlation_failure(
        haproxy_modsecurity_decision *decision,
        int phase) {
    runtime_init_decision(decision, phase, "error", 502,
        "canonical response transaction correlation is missing or expired");
    decision->error_class = MSCONNECTOR_TRANSACTION_ERROR_CORRELATION_MISSING;
    decision->disruptive = 1;
    return "correlation-failure";
}

static const char *set_response_phase_disabled_failure(
        haproxy_modsecurity_decision *decision,
        int phase) {
    runtime_init_decision(decision, phase, "deny", 503,
        "response phase is disabled for this SPOP agent");
    decision->error_class = MSCONNECTOR_TRANSACTION_ERROR_PROTOCOL;
    decision->disruptive = 1;
    return "response-phase-disabled";
}

/* Engine decisions intentionally follow the selected detect-only policy.
 * These named outcomes instead describe malformed or impossible connector
 * protocol state, so their ACK must remain fail-closed in every engine mode. */
static int protocol_failure_requires_enforcement(const char *decision_text) {
    return decision_text != 0 &&
        (strcmp(decision_text, "response-phase-disabled") == 0 ||
         strcmp(decision_text, "correlation-failure") == 0);
}

static int send_malformed_notify_outcome(
        int fd,
        const spop_frame *frame,
        agent_state *state,
        FILE *log) {
    haproxy_modsecurity_decision decision;
    spop_buffer ack_payload;
    const char *decision_text = "malformed-notify";

    if (state == 0 || state->engine == 0) {
        log_line(log,
            "malformed NOTIFY rejected without ACK because no production fail policy is active");
        return -1;
    }
    /* A malformed peer frame is a protocol failure, not an engine failure.
     * Never let an engine fail-open policy turn it into a permissive ACK. */
    runtime_init_decision(&decision, 2, "deny", 400,
        "invalid SPOP NOTIFY payload");
    decision.disruptive = 1;
    decision.error_class = MSCONNECTOR_TRANSACTION_ERROR_PROTOCOL;
    {
        notify_request request = {0};
        ensure_notify_request_id(&request, frame);
        if (!decision_log_write(state, &request, &decision, 0, decision_text)) {
            return -1;
        }
    }
    if (build_decision_ack_payload(&ack_payload, &decision,
            safe_decision_reason_code(&decision, 0, decision_text),
            1, 0) != 0) {
        log_line(log, "malformed NOTIFY outcome encoding failed");
        return -1;
    }
    log_line(log,
        "malformed NOTIFY outcome=%s disruptive=%d status=%d enforce=%d",
        decision_text, decision.disruptive, decision.status,
        1);
    return send_frame(fd, SPOP_FRM_ACK, frame->stream_id, frame->frame_id,
        &ack_payload);
}

static const char *notify_request_method(const notify_request *request) {
    return request->has_method ? request->method : "GET";
}

static const char *notify_request_uri(const notify_request *request) {
    if (request->has_uri) {
        return request->uri;
    }
    if (request->has_path) {
        return request->path;
    }
    return "/";
}

static const char *notify_request_path(const notify_request *request) {
    return request->has_path ? request->path : "/";
}

static const char *notify_request_host(const notify_request *request) {
    return request != 0 && request->has_host && request->host[0] != '\0' ?
        request->host : 0;
}

/* Client/server endpoints are required request-admission metadata.  They are
 * not an engine-availability error: accepting an absent endpoint under an
 * otherwise fail-open deployment would skip ModSecurity entirely. */
static int notify_request_has_required_endpoints(const notify_request *request) {
    return request != 0 && request->has_client_ip &&
        request->client_ip[0] != '\0' && request->has_server_ip &&
        request->server_ip[0] != '\0';
}

static const char *notify_test_header(const notify_request *request) {
    return request->has_test_header ? request->test_header : "";
}

static void build_response_from_notify(
        const notify_request *request,
        haproxy_modsecurity_response *response) {
    memset(response, 0, sizeof(*response));
    response->status = request->http_metadata.has_response_status ? (int)request->response_status : 200;
    response->protocol = "HTTP/1.1";
    response->headers = (const haproxy_modsecurity_header *)request->headers;
    response->header_count = request->header_count;
    response->body = request->body;
    response->body_len = (unsigned int)request->body_len;
}
