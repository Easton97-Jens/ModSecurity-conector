/* SPDX-License-Identifier: Apache-2.0 */
/* Common runtime module: event metadata and the JSONL decision, terminal and cleanup events. */
#include "msconnector_runtime_internal.h"

static int utc_calendar_time(time_t now, struct tm *utc) {
    if (utc == NULL) {
        return 0;
    }
#if defined(_POSIX_VERSION)
    return gmtime_r(&now, utc) != NULL;
#elif defined(_WIN32)
    return gmtime_s(utc, &now) == 0;
#else
    return gmtime_r(&now, utc) != NULL;
#endif
}
static void timestamp_now(char *buffer, size_t size) {
    time_t now = time(NULL);
    struct tm utc;
    if (buffer == NULL || size == 0U) {
        return;
    }
    buffer[0] = '\0';
    if (!utc_calendar_time(now, &utc)) {
        return;
    }
    (void)strftime(buffer, size, "%Y-%m-%dT%H:%M:%SZ", &utc);
}
static size_t event_escape_size(unsigned char value) {
    if (value == '"' || value == '\\' || value == '\n' ||
        value == '\r' || value == '\t') {
        return 2U;
    }
    return value < 0x20U ? 6U : 1U;
}
/*
 * The common event serializer has fixed-size escaped metadata fields. Bound
 * dynamic request metadata before hashing so the integrity hash describes
 * exactly the value that is written, and preserve any shortening through the
 * event's truncated flag.
 */
static int copy_event_metadata(
    const char *source,
    char *destination,
    size_t destination_size) {
    size_t source_index = 0U;
    size_t destination_index = 0U;
    size_t escaped_size = 0U;
    if (destination == NULL || destination_size == 0U) {
        return source != NULL && source[0] != '\0';
    }
    destination[0] = '\0';
    if (source == NULL) {
        return 0;
    }
    while (source[source_index] != '\0') {
        size_t next_size = event_escape_size((unsigned char)source[source_index]);
        if (destination_index + 1U >= destination_size ||
            next_size > destination_size - 1U - escaped_size) {
            break;
        }
        destination[destination_index++] = source[source_index++];
        escaped_size += next_size;
    }
    destination[destination_index] = '\0';
    return source[source_index] != '\0';
}
static int copy_event_metadata_slice(
    const char *source,
    size_t source_size,
    char *destination,
    size_t destination_size) {
    size_t source_index = 0U;
    size_t destination_index = 0U;
    size_t escaped_size = 0U;
    if (destination == NULL || destination_size == 0U) {
        return source != NULL && source_size > 0U;
    }
    destination[0] = '\0';
    if (source == NULL || source_size == 0U) {
        return 0;
    }
    while (source_index < source_size && source[source_index] != '\0') {
        size_t next_size = event_escape_size((unsigned char)source[source_index]);
        if (destination_index + 1U >= destination_size ||
            next_size > destination_size - 1U - escaped_size) {
            break;
        }
        destination[destination_index++] = source[source_index++];
        escaped_size += next_size;
    }
    destination[destination_index] = '\0';
    return source_index != source_size;
}
void record_request_event_metadata(
    msconnector_runtime_transaction *transaction,
    const msconnector_request *request) {
    if (transaction == NULL || request == NULL) {
        return;
    }
    transaction->metadata.truncated |= copy_event_metadata(
        request->method, transaction->metadata.request_method,
        sizeof(transaction->metadata.request_method));
    transaction->metadata.truncated |= copy_event_metadata(request->uri,
        transaction->metadata.request_uri,
        sizeof(transaction->metadata.request_uri));
    transaction->metadata.truncated |= copy_event_metadata(
        request->client.address,
        transaction->metadata.request_client_ip,
        sizeof(transaction->metadata.request_client_ip));
}
void record_response_event_metadata(
    msconnector_runtime_transaction *transaction,
    const msconnector_response *response) {
    const char *content_type = NULL;
    size_t content_type_size = 0U;
    if (transaction == NULL || response == NULL) {
        return;
    }
    transaction->response_original_status = response->status;
    (void)msconnector_headers_find_value_slice(response->headers,
        response->header_count, "content-type", &content_type,
        &content_type_size);
    transaction->metadata.truncated |= copy_event_metadata_slice(
        content_type, content_type_size,
        transaction->metadata.response_content_type,
        sizeof(transaction->metadata.response_content_type));
}
static void populate_event_body(
    msconnector_event *event,
    const msconnector_runtime_transaction *transaction,
    const msconnector_decision *decision) {
    if (decision->phase == MSCONNECTOR_PHASE_REQUEST_BODY) {
        event->body.bytes_seen = transaction->request_body.bytes_seen;
        event->body.bytes_inspected = transaction->request_body.bytes_inspected;
        event->body.limit_outcome = msconnector_body_limit_outcome_name(
            transaction->request_body.limit_outcome);
        event->flags.body_truncated = transaction->request_body.truncated;
        return;
    }
    event->body.content_type = transaction->metadata.response_content_type;
    event->body.bytes_seen = transaction->response_body.bytes_seen;
    event->body.bytes_inspected = transaction->response_body.bytes_inspected;
    event->body.limit_outcome = msconnector_decision_is_body_limit(decision)
        ? "reject" : "";
    event->flags.body_truncated = transaction->response_body.truncated;
}
static void populate_event_response_state(
    msconnector_event *event,
    const msconnector_runtime_transaction *transaction) {
    if (transaction->provenance.run_id[0] != '\0') {
        event->meta.run_id = transaction->provenance.run_id;
        if (transaction->provenance.transport_case_id[0] != '\0') {
            event->meta.transport_case_id = transaction->provenance.transport_case_id;
        }
        if (transaction->provenance.connection_id[0] != '\0') {
            event->protocol.connection_id = transaction->provenance.connection_id;
            event->protocol.connection_reused = transaction->provenance.connection_reused;
        }
        /* Successful native/contract EOS processing, never socket EOF. */
        event->flags.eos_seen = transaction->response_headers_processed ?
            transaction->response_body.finished : transaction->request_body.finished;
    }
    event->flags.truncated = transaction->metadata.truncated ||
        event->flags.body_truncated;
    event->flags.response_started = transaction->response_headers_sent ||
        transaction->response_body_started;
    event->flags.response_committed = transaction->response_headers_sent ||
        transaction->response_body_started;
    event->flags.headers_sent = transaction->response_headers_sent;
    event->flags.body_started = transaction->response_body_started;
    if (transaction->response_original_status != 0) {
        event->http.original_http_status = transaction->response_original_status;
        if (event->http.visible_http_status == 0) {
            event->http.visible_http_status = transaction->response_original_status;
        }
    }
}
static void populate_event_host_action(
    msconnector_event *event,
    const msconnector_runtime_host_action *host_action) {
    if (host_action == NULL) {
        return;
    }
    event->decision.actual_action = msconnector_decision_action_name(
        host_action->actual_action);
    if (host_action->visible_http_status != 0) {
        event->http.visible_http_status = host_action->visible_http_status;
    }
    event->http.transport_result = host_action->transport_result;
    event->flags.connection_aborted = host_action->connection_aborted != 0;
    event->protocol.stream_reset = host_action->actual_action ==
        MSCONNECTOR_DECISION_ACTION_STREAM_RESET;
}
/* A positive mode flag alone never makes an event optional. Keep the
 * completed native P4 and matching canonical rule decision as the authority,
 * including during later audit/cleanup bookkeeping. */
static int optional_safe_rule_context(
    const msconnector_runtime_transaction *transaction) {
    const msconnector_transaction_contract *contract;

    if (transaction == NULL || transaction->runtime == NULL) return 0;
    contract = &transaction->contract;
    return transaction->runtime->config.phase4_mode == MSCONNECTOR_PHASE4_MODE_SAFE &&
        contract->mode == MSCONNECTOR_TRANSACTION_MODE_SAFE &&
        transaction->event_write_failed == MSCONNECTOR_ERROR_NONE &&
        (transaction->response_headers_sent || transaction->response_body_started) &&
        contract->response_committed && transaction->response_body.finished &&
        transaction->response_headers_processed && transaction->native_body_limit_status == 0 &&
        contract->active_phase == -1 &&
        contract->last_completed_phase == MSCONNECTOR_PHASE_RESPONSE_BODY &&
        (contract->completed_phase_mask & MSCONNECTOR_TRANSACTION_PHASE_MASK_ALL) ==
            MSCONNECTOR_TRANSACTION_PHASE_MASK_ALL &&
        contract->error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE &&
        transaction->completion.finish_error == MSCONNECTOR_ERROR_NONE &&
        (contract->engine_decision == MSCONNECTOR_TRANSACTION_DECISION_BLOCK ||
         contract->engine_decision == MSCONNECTOR_TRANSACTION_DECISION_REDIRECT ||
         contract->engine_decision == MSCONNECTOR_TRANSACTION_DECISION_RATE_LIMIT ||
         contract->engine_decision == MSCONNECTOR_TRANSACTION_DECISION_ENFORCE) &&
        msconnector_rule_id_validate(contract->rule_id);
}
static int optional_safe_rule_decision(
    const msconnector_runtime_transaction *transaction,
    const msconnector_decision *decision) {
    return optional_safe_rule_context(transaction) && decision != NULL &&
        decision->phase == MSCONNECTOR_PHASE_RESPONSE_BODY &&
        decision->status == MSCONNECTOR_STATUS_BLOCKED &&
        decision->body_limit == 0 && decision->disruptive == 1 &&
        decision->intervention.disruptive == 1 &&
        (decision->kind == MSCONNECTOR_DECISION_KIND_DENY ||
         decision->kind == MSCONNECTOR_DECISION_KIND_REDIRECT ||
         decision->kind == MSCONNECTOR_DECISION_KIND_DROP ||
         decision->kind == MSCONNECTOR_DECISION_KIND_CONNECTION_ABORT) &&
        bounded_c_string(decision->rule_id, sizeof(transaction->contract.rule_id), 1) &&
        msconnector_rule_id_validate(decision->rule_id) &&
        strcmp(decision->rule_id, transaction->contract.rule_id) == 0 &&
        msconnector_transaction_decision_kind_from_engine(decision) ==
            transaction->contract.engine_decision;
}
static int write_event_jsonl(
    const msconnector_runtime *runtime,
    const msconnector_event *event,
    msconnector_error *error) {
    msconnector_allocator allocator;
    char *json = NULL;
    size_t json_size;
    size_t written_size;
    int truncated = 0;

    if (runtime == NULL || event == NULL || runtime->event_file == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "runtime, event and event file are required", "runtime");
    }
    if (runtime->limits.max_event_json_bytes > SIZE_MAX - 2U) {
        return runtime_error(error, MSCONNECTOR_ERROR_EVENT_TOO_LARGE,
            "event buffer size overflow", "runtime");
    }
    json_size = runtime->limits.max_event_json_bytes + 2U;
    msconnector_allocator_init(&allocator, json_size);
    if (!msconnector_alloc_checked(&allocator, json_size, (void **)&json)) {
        return runtime_error(error, MSCONNECTOR_ERROR_EVENT_TOO_LARGE,
            "event buffer allocation failed", "runtime");
    }
    if (!msconnector_event_write_jsonl_line(event, json, json_size, &truncated)) {
        msconnector_free_checked(&allocator, (void **)&json, json_size);
        return runtime_error(error, MSCONNECTOR_ERROR_EVENT_TOO_LARGE,
            truncated != 0
                ? "event JSONL serialization was truncated or lossy"
                : "event JSONL serialization failed",
            "runtime");
    }
    written_size = strlen(json);
    if (written_size == 0U || json[written_size - 1U] != '\n' ||
        !msconnector_dos_guard_check_event_json_size(
            written_size, &runtime->limits, error)) {
        msconnector_free_checked(&allocator, (void **)&json, json_size);
        if (error == NULL || error->code == MSCONNECTOR_ERROR_NONE) {
            return runtime_error(error, MSCONNECTOR_ERROR_EVENT_TOO_LARGE,
                "event JSONL serialization exceeded its configured limit", "runtime");
        }
        return 0;
    }
    if (fputs(json, runtime->event_file) == EOF || fflush(runtime->event_file) != 0) {
        msconnector_free_checked(&allocator, (void **)&json, json_size);
        return runtime_error(error, MSCONNECTOR_ERROR_IO,
            "event JSONL write failed", "runtime");
    }
    msconnector_free_checked(&allocator, (void **)&json, json_size);
    return 1;
}
/* Capture failure even when the caller supplied no error output. Subsequent
 * attempts must neither touch the sink nor replace its original error class.
 * The caller holds the runtime event lock during this write. */
static int write_transaction_event_jsonl(
    msconnector_runtime_transaction *transaction,
    const msconnector_event *event,
    int optional,
    msconnector_error *error) {
    msconnector_error write_error;

    if (transaction->event_write_failed != MSCONNECTOR_ERROR_NONE) {
        return replay_event_write_failure(transaction, error);
    }
    if (optional && transaction->completion.optional_event_error != MSCONNECTOR_ERROR_NONE) {
        return RUNTIME_EVENT_DROPPED;
    }
    msconnector_error_init(&write_error);
    if (write_event_jsonl(transaction->runtime, event, &write_error)) {
        return RUNTIME_EVENT_WRITTEN;
    }
    if (optional && (write_error.code == MSCONNECTOR_ERROR_IO ||
            write_error.code == MSCONNECTOR_ERROR_EVENT_TOO_LARGE)) {
        transaction->completion.optional_event_error = write_error.code;
        (void)fprintf(stderr, "msconnector warning: optional late Safe event log failed: %s\n",
            msconnector_error_default_message(write_error.code));
        if (error != NULL) msconnector_error_init(error);
        return RUNTIME_EVENT_DROPPED;
    }
    transaction->event_write_failed = write_error.code == MSCONNECTOR_ERROR_NONE
        ? MSCONNECTOR_ERROR_INTERNAL : write_error.code;
    return replay_event_write_failure(transaction, error);
}
/* The caller holds the runtime event lock. */
static int emit_integrity_chained_event_locked(
    msconnector_runtime_transaction *transaction,
    msconnector_event *event,
    const char *sequence_failure_message,
    int optional,
    msconnector_error *error) {
    msconnector_runtime *runtime = transaction->runtime;
    int written;

    if (msconnector_flow_guard_next_sequence(&transaction->flow,
            &event->integrity.sequence) != MSCONNECTOR_FLOW_GUARD_OK) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            sequence_failure_message, "runtime");
    }
    event->integrity.previous_hash = runtime->previous_event_hash;
    event->integrity.event_hash = msconnector_integrity_event_hash(
        event, event->integrity.previous_hash);
    written = write_transaction_event_jsonl(transaction, event, optional, error);
    if (written == RUNTIME_EVENT_WRITE_FAILED) return 0;
    if (written == RUNTIME_EVENT_WRITTEN)
        runtime->previous_event_hash = event->integrity.event_hash;
    return 1;
}
int emit_decision_event(
    msconnector_runtime_transaction *transaction,
    const msconnector_decision *decision,
    const msconnector_runtime_host_action *host_action,
    msconnector_error *error) {
    msconnector_runtime *runtime;
    msconnector_event event;
    char timestamp[RUNTIME_TIMESTAMP_SIZE];
    int success = 1;
    int optional;

    if (transaction == NULL || decision == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "event input is required", "runtime");
    }
    if (transaction->event_write_failed != MSCONNECTOR_ERROR_NONE) {
        return replay_event_write_failure(transaction, error);
    }
    runtime = transaction->runtime;
    optional = optional_safe_rule_decision(transaction, decision) &&
        (host_action == NULL ||
         (host_action->actual_action == MSCONNECTOR_DECISION_ACTION_LOG_ONLY &&
          !host_action->connection_aborted && host_action->transport_result != NULL &&
          (strcmp(host_action->transport_result, "log_only") == 0 ||
           strcmp(host_action->transport_result, "completed") == 0 ||
           strcmp(host_action->transport_result, "http_status") == 0 ||
           strcmp(host_action->transport_result, "not_observable") == 0)));
    if (optional) transaction->completion.optional_safe_rule = 1;
    else if (host_action != NULL) transaction->completion.optional_safe_rule = 0;
    if (runtime->event_file == NULL) {
        return 1;
    }
    if (!msconnector_decision_to_event(decision, &event, runtime->connector_name,
            transaction->metadata.transaction_id)) {
        const int partial = decision->phase == MSCONNECTOR_PHASE_REQUEST_BODY &&
            transaction->request_body.limit_outcome ==
                MSCONNECTOR_BODY_LIMIT_OUTCOME_PROCESS_PARTIAL;
        if (!partial && transaction->provenance.run_id[0] == '\0') {
            return 1;
        }
        msconnector_event_init(&event);
        event.meta.connector = runtime->connector_name;
        event.meta.transaction_id = transaction->metadata.transaction_id;
        event.meta.message_id = partial ? MSCONN_EVENT_BODY_LIMIT :
            "MSCONN_EVENT_TRANSACTION_PHASE";
        event.meta.message = partial ? msconnector_event_default_message(event.meta.message_id) :
            "Native transaction phase completed without a disruptive decision.";
        event.meta.level = partial ? msconnector_event_default_level(event.meta.message_id) : "info";
        event.decision.phase = decision->phase;
        event.decision.status = MSCONNECTOR_STATUS_OK;
        event.decision.action = "allow";
        event.decision.requested_action = "allow";
    }
    if (!runtime_event_lock(runtime, error)) return 0;
    timestamp_now(timestamp, sizeof(timestamp));
    event.meta.timestamp = timestamp;
    event.meta.event = event.meta.message_id;
    if (strcmp(event.meta.message_id, "MSCONN_EVENT_TRANSACTION_PHASE") == 0)
        event.meta.event = "phase_complete";
    event.meta.integration_mode = runtime->integration_mode;
    event.flags.truncated = transaction->metadata.truncated;
    event.request.method = transaction->metadata.request_method;
    event.request.uri = transaction->metadata.request_uri;
    event.request.client_ip = transaction->metadata.request_client_ip;
    populate_event_body(&event, transaction, decision);
    populate_event_response_state(&event, transaction);
    if (decision->late_intervention || optional) {
        event.flags.late_intervention = 1;
        event.flags.late_intervention_mode = phase4_mode_name(
            runtime->config.phase4_mode);
    }
    populate_event_host_action(&event, host_action);
    success = emit_integrity_chained_event_locked(
        transaction, &event, "event sequence failed", optional, error);
    runtime_event_unlock(runtime);
    return success;
}
static const char *contract_terminal_message_id(
    const msconnector_transaction_contract *contract) {
    msconnector_transaction_decision_kind kind;

    if (contract == NULL) return MSCONN_EVENT_CONNECTOR_ERROR;
    if (contract->error_class == MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT) {
        return MSCONN_EVENT_BODY_LIMIT;
    }
    kind = contract->engine_decision;
    switch (kind) {
    case MSCONNECTOR_TRANSACTION_DECISION_ENGINE_TIMEOUT:
        return MSCONN_EVENT_ENGINE_TIMEOUT;
    case MSCONNECTOR_TRANSACTION_DECISION_ENGINE_UNAVAILABLE:
        return MSCONN_EVENT_ENGINE_UNAVAILABLE;
    case MSCONNECTOR_TRANSACTION_DECISION_INVALID_ENGINE_RESPONSE:
        return MSCONN_EVENT_INVALID_ENGINE_RESPONSE;
    case MSCONNECTOR_TRANSACTION_DECISION_PROTOCOL_ERROR:
        return MSCONN_EVENT_PROTOCOL_ERROR;
    case MSCONNECTOR_TRANSACTION_DECISION_CLIENT_CANCEL:
        return MSCONN_EVENT_CLIENT_CANCEL;
    case MSCONNECTOR_TRANSACTION_DECISION_UPSTREAM_DISCONNECT:
        return MSCONN_EVENT_UPSTREAM_DISCONNECT;
    case MSCONNECTOR_TRANSACTION_DECISION_CONNECTOR_ERROR:
    default:
        return MSCONN_EVENT_CONNECTOR_ERROR;
    }
}
enum msconnector_phase contract_terminal_phase(
    const msconnector_transaction_contract *contract) {
    if (contract != NULL && contract->error_phase >= MSCONNECTOR_PHASE_CONNECTION &&
        contract->error_phase <= MSCONNECTOR_PHASE_LOGGING) {
        return (enum msconnector_phase)contract->error_phase;
    }
    if (contract != NULL && contract->active_phase >= MSCONNECTOR_PHASE_REQUEST_HEADERS &&
        contract->active_phase <= MSCONNECTOR_PHASE_RESPONSE_BODY) {
        return (enum msconnector_phase)contract->active_phase;
    }
    if (contract != NULL && contract->last_completed_phase >=
            MSCONNECTOR_PHASE_REQUEST_HEADERS &&
        contract->last_completed_phase <= MSCONNECTOR_PHASE_RESPONSE_BODY) {
        return (enum msconnector_phase)contract->last_completed_phase;
    }
    return MSCONNECTOR_PHASE_CONNECTION;
}
static int contract_terminal_http_status(
    const msconnector_runtime_transaction *transaction) {
    const msconnector_transaction_contract *contract = transaction == NULL ? NULL : &transaction->contract;
    msconnector_transaction_decision_kind kind = contract == NULL ?
        MSCONNECTOR_TRANSACTION_DECISION_CONNECTOR_ERROR : contract->engine_decision;

    if (contract != NULL &&
        contract->error_class == MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT) {
        return transaction->native_body_limit_status;
    }
    switch (kind) {
    case MSCONNECTOR_TRANSACTION_DECISION_ENGINE_TIMEOUT:
        return 504;
    case MSCONNECTOR_TRANSACTION_DECISION_ENGINE_UNAVAILABLE:
        return 503;
    case MSCONNECTOR_TRANSACTION_DECISION_CLIENT_CANCEL:
    case MSCONNECTOR_TRANSACTION_DECISION_UPSTREAM_DISCONNECT:
        return 0;
    default:
        return MSCONNECTOR_DEFAULT_ERROR_STATUS;
    }
}
/* Contract-originated terminal outcomes do not necessarily originate as an
 * engine intervention, but they still require the same bounded, integrity
 * chained JSONL event as a rule decision. */
int emit_contract_terminal_event(
    msconnector_runtime_transaction *transaction,
    msconnector_error *error) {
    msconnector_runtime *runtime;
    msconnector_transaction_decision_policy policy;
    msconnector_event event;
    msconnector_decision body_decision;
    const char *message_id;
    const char *message;
    char timestamp[RUNTIME_TIMESTAMP_SIZE];
    int success = 1;

    if (transaction == NULL || transaction->runtime == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "terminal event transaction is required", "runtime");
    }
    if (transaction->event_write_failed != MSCONNECTOR_ERROR_NONE) {
        return replay_event_write_failure(transaction, error);
    }
    if (transaction->terminal_event_emitted) {
        return 1;
    }
    runtime = transaction->runtime;
    if (!msconnector_transaction_contract_decision_policy(&transaction->contract,
            transaction->contract.engine_decision, &policy)) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "terminal event decision policy is unavailable", "runtime");
    }
    if (runtime->event_file == NULL) {
        transaction->terminal_event_emitted = 1;
        return 1;
    }
    message_id = contract_terminal_message_id(&transaction->contract);
    message = msconnector_event_default_message(message_id);
    msconnector_event_init(&event);
    msconnector_decision_init(&body_decision);
    body_decision.phase = contract_terminal_phase(&transaction->contract);
    timestamp_now(timestamp, sizeof(timestamp));
    event.meta.timestamp = timestamp;
    event.meta.message_id = message_id;
    event.meta.message = message;
    event.meta.event = policy.event_type;
    event.meta.level = msconnector_event_default_level(message_id);
    event.meta.connector = runtime->connector_name;
    event.meta.integration_mode = runtime->integration_mode;
    event.meta.transaction_id = transaction->metadata.transaction_id;
    event.decision.phase = body_decision.phase;
    /* A fail-closed host action does not turn a technical failure into a
     * ModSecurity rule block. Body-limit rejection remains a policy outcome. */
    event.decision.status = transaction->contract.error_class ==
        MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT ?
        MSCONNECTOR_STATUS_BLOCKED : MSCONNECTOR_STATUS_ERROR;
    event.decision.action = msconnector_decision_action_name(policy.host_action);
    event.decision.requested_action = event.decision.action;
    event.decision.actual_action = "";
    event.decision.rule_id = transaction->contract.rule_id;
    event.decision.reason = message;
    event.http.http_status = contract_terminal_http_status(transaction);
    event.http.http_reason_phrase = msconnector_http_status_reason_phrase(
        event.http.http_status);
    event.http.http_default_message = msconnector_http_status_default_message(
        event.http.http_status);
    event.flags.timeout_stage = transaction->contract.engine_decision ==
        MSCONNECTOR_TRANSACTION_DECISION_ENGINE_TIMEOUT ? "transaction" : NULL;
    event.flags.client_disconnected = transaction->contract.engine_decision ==
        MSCONNECTOR_TRANSACTION_DECISION_CLIENT_CANCEL;
    event.flags.upstream_disconnected = transaction->contract.engine_decision ==
        MSCONNECTOR_TRANSACTION_DECISION_UPSTREAM_DISCONNECT;
    event.flags.cancelled = event.flags.client_disconnected ||
        event.flags.upstream_disconnected;
    populate_event_body(&event, transaction, &body_decision);
    populate_event_response_state(&event, transaction);

    if (!runtime_event_lock(runtime, error)) return 0;
    success = emit_integrity_chained_event_locked(
        transaction, &event, "terminal event sequence failed", 0, error);
    if (success) {
        transaction->terminal_event_emitted = 1;
    }
    runtime_event_unlock(runtime);
    return success;
}
/* Reserve the final metadata sequence before the engine flow is frozen.
 * This does not write a cleanup claim: the record is written only after the
 * actual native Free and successful contract cleanup below. */
int reserve_cleanup_event_sequence(msconnector_runtime_transaction *transaction,
    msconnector_error *error) {
    if (transaction->provenance.run_id[0] == '\0' ||
        transaction->completion.cleanup_event_sequence != 0UL) return 1;
    if (msconnector_flow_guard_next_sequence(&transaction->flow,
            &transaction->completion.cleanup_event_sequence) != MSCONNECTOR_FLOW_GUARD_OK) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "cleanup event sequence reservation failed", "runtime");
    }
    return 1;
}
int emit_cleanup_event(msconnector_runtime_transaction *transaction,
    msconnector_error *error) {
    msconnector_event event;
    msconnector_runtime *runtime = transaction->runtime;
    char timestamp[RUNTIME_TIMESTAMP_SIZE];
    int success;
    const char *reason = "normal";
    if (transaction->provenance.run_id[0] == '\0') return 1;
    if (transaction->event_write_failed != MSCONNECTOR_ERROR_NONE)
        return replay_event_write_failure(transaction, error);
    if (transaction->completion.cleanup_event_attempted) return 1;
    if (!transaction->contract.cleanup_complete || transaction->native_started ||
        transaction->completion.cleanup_event_sequence == 0UL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "cleanup event requires completed native and contract cleanup", "runtime");
    }
    transaction->completion.cleanup_event_attempted = 1;
    if (runtime->event_file == NULL) return 1;
    if (transaction->contract.engine_decision == MSCONNECTOR_TRANSACTION_DECISION_CLIENT_CANCEL)
        reason = "client_cancel";
    else if (transaction->contract.engine_decision == MSCONNECTOR_TRANSACTION_DECISION_UPSTREAM_DISCONNECT)
        reason = "upstream_disconnect";
    else if (transaction->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE)
        reason = "transaction_error";
    else if (!transaction->completion.finished) reason = "incomplete";
    msconnector_event_init(&event);
    timestamp_now(timestamp, sizeof(timestamp));
    event.meta.timestamp = timestamp;
    event.meta.connector = runtime->connector_name;
    event.meta.integration_mode = runtime->integration_mode;
    event.meta.transaction_id = transaction->metadata.transaction_id;
    event.meta.message_id = "MSCONN_EVENT_TRANSACTION_CLEANUP";
    event.meta.event = "transaction_cleanup";
    event.meta.message = "Native transaction and contract cleanup completed.";
    event.meta.level = "info";
    event.decision.phase = MSCONNECTOR_PHASE_LOGGING;
    event.decision.status = transaction->contract.error_class ==
        MSCONNECTOR_TRANSACTION_ERROR_NONE ? MSCONNECTOR_STATUS_OK : MSCONNECTOR_STATUS_ERROR;
    event.decision.action = "none";
    event.decision.requested_action = "none";
    event.decision.reason = reason;
    event.decision.rule_id = transaction->contract.rule_id;
    event.flags.cleanup_reason = reason;
    event.flags.client_disconnected = transaction->contract.engine_decision ==
        MSCONNECTOR_TRANSACTION_DECISION_CLIENT_CANCEL;
    event.flags.upstream_disconnected = transaction->contract.engine_decision ==
        MSCONNECTOR_TRANSACTION_DECISION_UPSTREAM_DISCONNECT;
    event.flags.cancelled = event.flags.client_disconnected || event.flags.upstream_disconnected;
    populate_event_response_state(&event, transaction);
    event.integrity.sequence = transaction->completion.cleanup_event_sequence;
    if (!runtime_event_lock(runtime, error)) return 0;
    event.integrity.previous_hash = runtime->previous_event_hash;
    event.integrity.event_hash = msconnector_integrity_event_hash(&event,
        event.integrity.previous_hash);
    success = write_transaction_event_jsonl(transaction, &event,
        transaction->completion.optional_safe_rule &&
            transaction->completion.finished && !transaction->native_started &&
            transaction->contract.cleanup_complete && optional_safe_rule_context(transaction),
        error);
    if (success == RUNTIME_EVENT_WRITTEN)
        runtime->previous_event_hash = event.integrity.event_hash;
    runtime_event_unlock(runtime);
    return success != RUNTIME_EVENT_WRITE_FAILED;
}
