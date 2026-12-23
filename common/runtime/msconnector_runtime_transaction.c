/* SPDX-License-Identifier: Apache-2.0 */
/* Common runtime module: transaction begin, contract phases and the request body. */
#include "msconnector_runtime_internal.h"

int mark_flow(
    msconnector_runtime_transaction *transaction,
    enum msconnector_phase phase,
    msconnector_error *error) {
    int result = msconnector_flow_guard_mark_validated(&transaction->flow, phase);
    if (result != MSCONNECTOR_FLOW_GUARD_OK) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            msconnector_flow_guard_error_name(result), "flow_guard");
    }
    return 1;
}
int begin_contract_phase(
    msconnector_runtime_transaction *transaction,
    enum msconnector_phase phase,
    msconnector_error *error) {
    int result = msconnector_transaction_contract_begin_phase(&transaction->contract,
        phase, transaction_now_ms());

    return result == MSCONNECTOR_TRANSACTION_TRANSITION_OK ? 1 :
        contract_error(error, result, NULL);
}
int begin_companion_contract_phase(
    msconnector_runtime_transaction *transaction,
    enum msconnector_phase phase,
    msconnector_error *error) {
    int result = msconnector_transaction_contract_begin_companion_phase(
        &transaction->contract, phase, transaction_now_ms());

    return result == MSCONNECTOR_TRANSACTION_TRANSITION_OK ? 1 :
        contract_error(error, result, NULL);
}
/* P2 and P4 remain active while a streaming host supplies successive data
 * chunks.  Beginning the same phase for each chunk would turn every second
 * chunk into a duplicate-phase violation instead of preserving the one phase
 * through its explicit EOS finalizer. */
int begin_or_resume_streaming_body_phase(
    msconnector_runtime_transaction *transaction,
    enum msconnector_phase phase,
    int companion,
    msconnector_error *error) {
    if (transaction->contract.active_phase == (int)phase) {
        return 1;
    }
    return companion ? begin_companion_contract_phase(transaction, phase, error) :
        begin_contract_phase(transaction, phase, error);
}
int complete_contract_phase(
    msconnector_runtime_transaction *transaction,
    enum msconnector_phase phase,
    msconnector_error *error) {
    int result = msconnector_transaction_contract_complete_phase(&transaction->contract,
        phase, transaction_now_ms());

    return result == MSCONNECTOR_TRANSACTION_TRANSITION_OK ? 1 :
        contract_error(error, result, NULL);
}
int handle_decision(
    msconnector_runtime_transaction *transaction,
    const msconnector_decision *decision,
    msconnector_error *error,
    int *terminal) {
    if (terminal == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "terminal decision output is required", "runtime");
    }
    *terminal = 0;
    if (!msconnector_decision_action_is_disruptive(
            msconnector_decision_action_from_decision(decision))) {
        if (transaction->provenance.run_id[0] != '\0' &&
            (decision->phase == MSCONNECTOR_PHASE_REQUEST_HEADERS ||
             decision->phase == MSCONNECTOR_PHASE_RESPONSE_HEADERS ||
             (decision->phase == MSCONNECTOR_PHASE_REQUEST_BODY &&
                transaction->request_body.finished && transaction->request_body.limit_outcome !=
                    MSCONNECTOR_BODY_LIMIT_OUTCOME_PROCESS_PARTIAL) ||
             (decision->phase == MSCONNECTOR_PHASE_RESPONSE_BODY &&
                transaction->response_body.finished))) {
            return emit_decision_event(transaction, decision, NULL, error);
        }
        return 1;
    }
    transaction->request_blocked = 1;
    if (msconnector_decision_is_body_limit(decision)) {
        transaction->native_body_limit_status = decision->http_status;
    }
    if (!emit_decision_event(transaction, decision, NULL, error)) {
        return 0;
    }
    /* The regular disruptive decision already emitted the authoritative
     * terminal event. Prevent transaction_finish() from adding a synthetic
     * connector-error event for the same decision. */
    if (msconnector_transaction_contract_is_terminal(&transaction->contract)) {
        transaction->terminal_event_emitted = 1;
    }
    *terminal = 1;
    return 1;
}
static int abort_transaction_begin(
    msconnector_runtime_transaction **transaction) {
    msconnector_runtime_transaction_destroy(transaction);
    return 0;
}
static void set_invalid_request_decision(
    const msconnector_runtime *runtime,
    msconnector_decision *decision,
    const msconnector_error *error) {
    msconnector_decision_set_error(decision,
        msconnector_runtime_error_http_status(runtime,
            error == NULL ? MSCONNECTOR_ERROR_INTERNAL : error->code),
        error == NULL ? "invalid request" : error->message);
}
static int validate_transaction_begin_request(
    const msconnector_runtime *runtime,
    const msconnector_request *request,
    msconnector_decision *decision,
    msconnector_error *error) {
    msconnector_request headers_only;

    if (!validate_request_input(request, error)) {
        set_invalid_request_decision(runtime, decision, error);
        return 0;
    }
    headers_only = *request;
    headers_only.body.data = NULL;
    headers_only.body.size = 0U;
    if (!msconnector_dos_guard_check_request(&headers_only, &runtime->limits,
            error)) {
        set_invalid_request_decision(runtime, decision, error);
        return 0;
    }
    return 1;
}
static msconnector_runtime_transaction *create_runtime_transaction(
    msconnector_runtime *runtime,
    const msconnector_request *request,
    const char *host_request_id,
    msconnector_error *error) {
    msconnector_runtime_transaction *transaction;
    msconnector_transaction_id_context id_context;
    msconnector_transaction_id_result id_result;
    const msconnector_transaction_profile *profile;
    char fallback_id[MSCONNECTOR_MAX_TRANSACTION_ID_LENGTH];
    char contract_host_id[MSCONNECTOR_TRANSACTION_CONTRACT_HOST_ID_SIZE];

    transaction = calloc(1U, sizeof(*transaction));
    if (transaction == NULL) {
        (void)runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "transaction allocation failed", "runtime");
        return NULL;
    }
    transaction->runtime = runtime;
    record_request_event_metadata(transaction, request);
    const unsigned long transaction_number = atomic_fetch_add_explicit(
        &runtime->transaction_counter, 1UL, memory_order_relaxed) + 1UL;
    (void)snprintf(fallback_id, sizeof(fallback_id), "%s-%lu",
        runtime->connector_name, transaction_number);
    memset(&id_context, 0, sizeof(id_context));
    id_context.config = &runtime->config;
    id_context.request = request;
    id_context.host_request_id = string_is_empty(host_request_id) ? NULL : host_request_id;
    id_context.fallback_id = fallback_id;
    id_context.header_name = runtime->owned.transaction_id_header;
    if (!msconnector_transaction_id_resolve(&id_context, &id_result, error) ||
        !msconnector_transaction_id_copy(id_result.value,
            transaction->metadata.transaction_id,
            sizeof(transaction->metadata.transaction_id))) {
        free(transaction);
        return NULL;
    }
    profile = runtime->profile;
    /* A named integration mode represents one of the host-facing contract
     * routes.  Do not silently fall back to the permissive generic profile
     * when a connector advertises an unknown or misspelled route: that would
     * make phase/capability enforcement connector-dependent.  The generic
     * Common embedding intentionally remains available only when no route
     * was selected at setup time. */
    if (profile == NULL) {
        (void)runtime_error(error, MSCONNECTOR_ERROR_UNSUPPORTED_CAPABILITY,
            "integration mode has no canonical transaction-contract profile",
            "transaction_contract");
        msconnector_secure_zero(transaction, sizeof(*transaction));
        free(transaction);
        return NULL;
    }
    if (!contract_host_id_for_request(runtime, profile, request, contract_host_id)) {
        (void)runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "host instance ID is invalid or exceeds the canonical bound", "runtime");
        msconnector_secure_zero(transaction, sizeof(*transaction));
        free(transaction);
        return NULL;
    }
    if (msconnector_transaction_contract_init(&transaction->contract, profile,
            transaction->metadata.transaction_id, runtime->connector_name,
            contract_host_id,
            runtime->config.phase4_mode == MSCONNECTOR_PHASE4_MODE_STRICT ?
                MSCONNECTOR_TRANSACTION_MODE_STRICT : MSCONNECTOR_TRANSACTION_MODE_SAFE,
            transaction_now_ms()) != MSCONNECTOR_TRANSACTION_TRANSITION_OK ||
        msconnector_transaction_contract_record_request_metadata(&transaction->contract,
            request->method, request->uri, NULL, request->header_count,
            header_bytes(request->headers, request->header_count)) != MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        (void)runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "shared transaction contract initialization failed", "runtime");
        msconnector_secure_zero(transaction, sizeof(*transaction));
        free(transaction);
        return NULL;
    }
    msconnector_flow_guard_init(&transaction->flow, transaction->metadata.transaction_id);
    return transaction;
}
static int process_transaction_connection(
    msconnector_runtime_transaction *transaction,
    const msconnector_request *request,
    msconnector_decision *decision,
    int *terminal,
    msconnector_error *error) {
    int processed;

    processed = msconnector_modsecurity_process_connection(
        &transaction->modsecurity, request, decision, error);
    if (!processed ||
        !mark_flow(transaction, MSCONNECTOR_PHASE_CONNECTION, error) ||
        !mark_flow(transaction, MSCONNECTOR_PHASE_URI, error)) {
        return 0;
    }
    return handle_decision(transaction, decision, error, terminal);
}
static int process_transaction_request_headers(
    msconnector_runtime_transaction *transaction,
    const msconnector_request *request,
    msconnector_decision *decision,
    int *terminal,
    msconnector_error *error) {
    int processed;

    processed = msconnector_modsecurity_process_request_headers(
        &transaction->modsecurity, request, decision, error);
    if (!processed ||
        !mark_flow(transaction, MSCONNECTOR_PHASE_REQUEST_HEADERS, error)) {
        return 0;
    }
    return handle_decision(transaction, decision, error, terminal);
}
static int begin_request_body_processing(
    msconnector_runtime_transaction *transaction,
    const msconnector_request *request,
    msconnector_decision *decision,
    msconnector_error *error) {
    const msconnector_runtime *runtime = transaction->runtime;

    if (runtime->body_policy.request_body_mode == MSCONNECTOR_BODY_MODE_NONE) {
        if (request->body.size > 0U) {
            (void)runtime_error(error, MSCONNECTOR_ERROR_UNSUPPORTED_PHASE,
                "request body is disabled", "runtime");
            return 0;
        }
        return msconnector_runtime_transaction_finish_request_body(
            transaction, decision, error);
    }
    if (runtime->body_policy.request_body_mode == MSCONNECTOR_BODY_MODE_BUFFERED &&
        !transaction->defer_request_body_eos) {
        return msconnector_runtime_transaction_append_request_body_chunk(
                   transaction, request->body.data, request->body.size, error) &&
            msconnector_runtime_transaction_finish_request_body(
                transaction, decision, error);
    }
    return msconnector_runtime_transaction_append_request_body_chunk(
        transaction, request->body.data, request->body.size, error);
}
static int run_native_begin(
    msconnector_runtime_transaction *transaction,
    const msconnector_request *request,
    msconnector_decision *decision,
    msconnector_error *error) {
    msconnector_runtime *runtime = transaction->runtime;
    int terminal;

    if (runtime->config.enable != MSCONNECTOR_BOOL_ON) {
        /* Disabled rule evaluation does not remove the lifecycle contract.
         * Keep the same observed P1/P2 route so a later response callback,
         * cleanup, or host diagnostic cannot silently use a different phase
         * model merely because the engine was disabled. */
        if (!mark_flow(transaction, MSCONNECTOR_PHASE_CONNECTION, error) ||
            !mark_flow(transaction, MSCONNECTOR_PHASE_URI, error) ||
            !begin_contract_phase(transaction,
                MSCONNECTOR_PHASE_REQUEST_HEADERS, error) ||
            !complete_contract_phase(transaction,
                MSCONNECTOR_PHASE_REQUEST_HEADERS, error) ||
            !mark_flow(transaction, MSCONNECTOR_PHASE_REQUEST_HEADERS, error)) {
            return 0;
        }
        return begin_request_body_processing(transaction, request, decision, error);
    }
    const int initialized = msconnector_modsecurity_transaction_init(
        &transaction->modsecurity, &runtime->engine,
        transaction->metadata.transaction_id, error);
    if (!initialized) {
        return 0;
    }
    msconnector_modsecurity_transaction_bind_contract(&transaction->modsecurity,
        &transaction->contract);
    transaction->native_started = 1;
    if (!process_transaction_connection(transaction, request, decision,
            &terminal, error)) {
        return 0;
    }
    if (terminal) {
        return 1;
    }
    if (!process_transaction_request_headers(transaction, request, decision,
            &terminal, error)) {
        return 0;
    }
    if (terminal) {
        return 1;
    }
    return begin_request_body_processing(transaction, request, decision, error);
}
static int begin_native_transaction(
    msconnector_runtime_transaction *transaction,
    const msconnector_request *request,
    msconnector_decision *decision,
    msconnector_error *error) {
    msconnector_error_code code = MSCONNECTOR_ERROR_INTERNAL;

    if (run_native_begin(transaction, request, decision, error)) {
        return 1;
    }
    /* The caller destroys the native transaction, so discard decision text
     * that was borrowed from it. */
    if (error != NULL && error->code != MSCONNECTOR_ERROR_NONE) {
        code = error->code;
    }
    msconnector_decision_set_error(decision,
        msconnector_runtime_error_http_status(transaction->runtime, code),
        "transaction begin failed");
    return 0;
}
static int valid_trusted_provenance_text(const char *value) {
    if (value == NULL || value[0] == '\0') return 0;
    for (size_t i = 0U; i < MSCONNECTOR_RUNTIME_PROVENANCE_TEXT_SIZE; ++i) {
        const unsigned char c = (unsigned char)value[i];
        if (c == 0U) return 1;
        if (!((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') ||
                (c >= '0' && c <= '9') || c == '_' || c == '-' ||
                c == '.' || c == ':')) return 0;
    }
    return 0;
}
static int transaction_begin_internal(
    msconnector_runtime *runtime,
    const msconnector_request *request,
    const char *host_request_id,
    msconnector_runtime_transaction **out,
    msconnector_decision *decision,
    msconnector_error *error,
    msconnector_runtime_begin_options options) {
    msconnector_runtime_transaction *transaction;
    const msconnector_runtime_trusted_provenance *provenance = options.provenance;

    if (out != NULL) {
        *out = NULL;
    }
    if (error != NULL) {
        msconnector_error_init(error);
    }
    if (runtime == NULL || request == NULL || out == NULL || decision == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "runtime, request, output and decision are required", "runtime");
    }
    msconnector_decision_set_allow(decision);
    if (provenance != NULL &&
        (!valid_trusted_provenance_text(provenance->run_id) ||
         !valid_trusted_provenance_text(provenance->transport_case_id) ||
         !valid_trusted_provenance_text(provenance->connection_id) ||
         (provenance->connection_reused != 0 && provenance->connection_reused != 1))) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "invalid trusted transport provenance", "runtime");
    }
    if (options.run_id != NULL &&
        (provenance != NULL || !valid_trusted_provenance_text(options.run_id))) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "invalid trusted run identity", "runtime");
    }
    if (!validate_transaction_begin_request(runtime, request, decision, error)) {
        return 0;
    }
    transaction = create_runtime_transaction(runtime, request, host_request_id, error);
    if (transaction == NULL) {
        return 0;
    }
    transaction->defer_request_body_eos = options.defer_request_body_eos;
    if (provenance != NULL) {
        memcpy(transaction->provenance.run_id, provenance->run_id,
            strlen(provenance->run_id) + 1U);
        memcpy(transaction->provenance.transport_case_id, provenance->transport_case_id,
            strlen(provenance->transport_case_id) + 1U);
        memcpy(transaction->provenance.connection_id, provenance->connection_id,
            strlen(provenance->connection_id) + 1U);
        transaction->provenance.connection_reused = provenance->connection_reused;
    } else if (options.run_id != NULL) {
        memcpy(transaction->provenance.run_id, options.run_id,
            strlen(options.run_id) + 1U);
    }
    *out = transaction;
    if (!begin_native_transaction(transaction, request, decision, error)) {
        return abort_transaction_begin(out);
    }
    return 1;
}
int msconnector_runtime_transaction_begin(
    msconnector_runtime *runtime, const msconnector_request *request,
    const char *host_request_id, msconnector_runtime_transaction **out,
    msconnector_decision *decision, msconnector_error *error) {
    return transaction_begin_internal(runtime, request, host_request_id, out,
        decision, error, (msconnector_runtime_begin_options){0, NULL, NULL});
}
int msconnector_runtime_transaction_begin_request_stream(
    msconnector_runtime *runtime, const msconnector_request *request,
    const char *host_request_id, msconnector_runtime_transaction **out,
    msconnector_decision *decision, msconnector_error *error) {
    return transaction_begin_internal(runtime, request, host_request_id, out,
        decision, error, (msconnector_runtime_begin_options){1, NULL, NULL});
}
int msconnector_runtime_transaction_begin_with_trusted_provenance(
    msconnector_runtime *runtime, const msconnector_request *request,
    const char *host_request_id,
    const msconnector_runtime_trusted_provenance *provenance,
    msconnector_runtime_transaction **out, msconnector_decision *decision,
    msconnector_error *error) {
    return transaction_begin_internal(runtime, request, host_request_id, out,
        decision, error, (msconnector_runtime_begin_options){0, provenance, NULL});
}
int msconnector_runtime_transaction_begin_request_stream_with_trusted_provenance(
    msconnector_runtime *runtime, const msconnector_request *request,
    const char *host_request_id,
    const msconnector_runtime_trusted_provenance *provenance,
    msconnector_runtime_transaction **out, msconnector_decision *decision,
    msconnector_error *error) {
    return transaction_begin_internal(runtime, request, host_request_id, out,
        decision, error, (msconnector_runtime_begin_options){1, provenance, NULL});
}
int msconnector_runtime_transaction_begin_request_stream_with_trusted_run_id(
    msconnector_runtime *runtime, const msconnector_request *request,
    const char *host_request_id, const char *run_id,
    msconnector_runtime_transaction **out, msconnector_decision *decision,
    msconnector_error *error) {
    if (run_id == NULL) {
        if (out != NULL) *out = NULL;
        if (error != NULL) msconnector_error_init(error);
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "trusted run identity is required", "runtime");
    }
    return transaction_begin_internal(runtime, request, host_request_id, out,
        decision, error, (msconnector_runtime_begin_options){1, NULL, run_id});
}
int msconnector_runtime_transaction_append_request_body_chunk(
    msconnector_runtime_transaction *transaction,
    const unsigned char *data,
    size_t size,
    msconnector_error *error) {
    const msconnector_runtime *runtime;
    const size_t append_size = size;
    if (error != NULL) {
        msconnector_error_init(error);
    }
    if (transaction == NULL || transaction->runtime == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "transaction is required", "runtime");
    }
    runtime = transaction->runtime;
    if (transaction->completion.finish_attempted || transaction->request_body.finished) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "request body append after finalization is not allowed", "runtime");
    }
    if (size > 0U && data == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "request body data is required when size is nonzero", "runtime");
    }
    if (runtime->body_policy.request_body_mode == MSCONNECTOR_BODY_MODE_NONE) {
        (void)runtime_error(error, MSCONNECTOR_ERROR_UNSUPPORTED_PHASE,
            "request body is disabled", "runtime");
        return 0;
    }
    if (!msconnector_transaction_contract_can_append_body(&transaction->contract, 0)) {
        return contract_error(error, MSCONNECTOR_TRANSACTION_TRANSITION_LATE_PHASE,
            "request body append is outside P2");
    }
    if (transaction->request_body.bytes_seen > SIZE_MAX ||
        transaction->request_body.bytes_inspected > SIZE_MAX ||
        size > SIZE_MAX - transaction->request_body.bytes_seen ||
        size > SIZE_MAX - transaction->request_body.bytes_inspected) {
        if (msconnector_transaction_contract_fail(&transaction->contract,
                MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, transaction_now_ms()) ==
            MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
            transaction->contract.error_phase = MSCONNECTOR_PHASE_REQUEST_BODY;
        }
        transaction->request_blocked = 1;
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "request body accounting overflow", "runtime");
    }
    transaction->request_body.bytes_seen += size;
    if (append_size > 0U &&
        !begin_or_resume_streaming_body_phase(transaction,
            MSCONNECTOR_PHASE_REQUEST_BODY, 0, error)) {
        return 0;
    }
    if (append_size > 0U &&
        msconnector_transaction_contract_record_body(&transaction->contract, 0,
            append_size) != MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        return contract_error(error, MSCONNECTOR_TRANSACTION_TRANSITION_INVALID,
            "request body metadata update failed");
    }
    if (append_size > 0U && runtime->config.enable == MSCONNECTOR_BOOL_ON &&
        !transaction->request_blocked &&
        !append_request_body_to_engine(transaction, data, append_size, error)) {
        return 0;
    }
    return 1;
}
int msconnector_runtime_transaction_finish_request_body(
    msconnector_runtime_transaction *transaction,
    msconnector_decision *decision,
    msconnector_error *error) {
    const msconnector_runtime *runtime;
    int terminal;
    if (error != NULL) {
        msconnector_error_init(error);
    }
    if (transaction == NULL || transaction->runtime == NULL || decision == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "transaction and decision are required", "runtime");
    }
    runtime = transaction->runtime;
    msconnector_decision_set_allow(decision);
    if (transaction->completion.finish_attempted || transaction->request_body.finished) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "request body may only be finalized once", "runtime");
    }
    if (transaction->request_blocked) {
        return contract_error(error, MSCONNECTOR_TRANSACTION_TRANSITION_AFTER_TERMINAL,
            "request body finalization after a terminal decision is not allowed");
    }
    if (runtime->config.enable == MSCONNECTOR_BOOL_ON &&
        !transaction->request_blocked &&
        !finish_request_body_in_engine(transaction, decision, error)) {
        return 0;
    }
    if (runtime->config.enable != MSCONNECTOR_BOOL_ON &&
        ((transaction->contract.active_phase != MSCONNECTOR_PHASE_REQUEST_BODY &&
          !begin_contract_phase(transaction, MSCONNECTOR_PHASE_REQUEST_BODY, error)) ||
         !complete_contract_phase(transaction, MSCONNECTOR_PHASE_REQUEST_BODY, error))) {
        return 0;
    }
    transaction->request_body.finished = 1;
    if (msconnector_decision_is_body_limit(decision)) {
        transaction->request_body.limit_outcome = MSCONNECTOR_BODY_LIMIT_OUTCOME_REJECT;
    }
    if (!mark_flow(transaction, MSCONNECTOR_PHASE_REQUEST_BODY, error)) {
        return 0;
    }
    if (!msconnector_decision_action_is_disruptive(
            msconnector_decision_action_from_decision(decision)) &&
        transaction->request_body.limit_outcome == MSCONNECTOR_BODY_LIMIT_OUTCOME_PROCESS_PARTIAL &&
        !emit_decision_event(transaction, decision, NULL, error)) {
        return 0;
    }
    return handle_decision(transaction, decision, error, &terminal);
}
