/* SPDX-License-Identifier: Apache-2.0 */
/* Common runtime module: response headers, response body and commit state. */
#include "msconnector_runtime_internal.h"

static int process_response_headers_in_engine(
    msconnector_runtime_transaction *transaction,
    const msconnector_response *response,
    msconnector_decision *decision,
    msconnector_error *error) {
    return msconnector_modsecurity_process_response_headers(
        &transaction->modsecurity, response, decision, error);
}
static int validate_and_record_response_headers(
    msconnector_runtime_transaction *transaction,
    const msconnector_response *response,
    msconnector_decision *decision,
    msconnector_error *error) {
    const msconnector_runtime *runtime = transaction->runtime;
    msconnector_response headers_only = *response;
    int status;

    headers_only.body.data = NULL;
    headers_only.body.size = 0U;
    if (!validate_response_input(response, error) ||
        !msconnector_dos_guard_check_response(&headers_only, &runtime->limits,
            error)) {
        status = msconnector_runtime_error_http_status(runtime,
            error == NULL ? MSCONNECTOR_ERROR_INTERNAL : error->code);
        msconnector_decision_set_error(decision, status,
            error == NULL ? "invalid response" : error->message);
        (void)msconnector_transaction_contract_fail(&transaction->contract,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, transaction_now_ms());
        return 0;
    }
    record_response_event_metadata(transaction, response);
    if (msconnector_transaction_contract_record_response_metadata(
            &transaction->contract, response->status, NULL,
            response->header_count,
            header_bytes(response->headers, response->header_count)) !=
            MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        return contract_error(error, MSCONNECTOR_TRANSACTION_TRANSITION_INVALID,
            "response metadata violates the shared transaction contract");
    }
    return 1;
}
static int process_response_headers_phase(
    msconnector_runtime_transaction *transaction,
    const msconnector_response *response,
    msconnector_decision *decision,
    msconnector_error *error) {
    const msconnector_runtime *runtime = transaction->runtime;

    if (runtime->config.enable == MSCONNECTOR_BOOL_ON) {
        return process_response_headers_in_engine(transaction, response, decision,
                error) &&
            mark_flow(transaction, MSCONNECTOR_PHASE_RESPONSE_HEADERS, error);
    }
    if (!begin_contract_phase(transaction,
            MSCONNECTOR_PHASE_RESPONSE_HEADERS, error)) {
        return 0;
    }
    return complete_contract_phase(transaction,
        MSCONNECTOR_PHASE_RESPONSE_HEADERS, error) &&
        mark_flow(transaction, MSCONNECTOR_PHASE_RESPONSE_HEADERS, error);
}
int msconnector_runtime_transaction_process_response_headers(
    msconnector_runtime_transaction *transaction,
    const msconnector_response *response,
    msconnector_decision *decision,
    msconnector_error *error) {
    int terminal;
    if (error != NULL) {
        msconnector_error_init(error);
    }
    if (transaction == NULL || transaction->runtime == NULL ||
        response == NULL || decision == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "transaction, response and decision are required", "runtime");
    }
    msconnector_decision_set_allow(decision);
    if (transaction->completion.finish_attempted || transaction->response_headers_processed) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "response headers were already processed", "runtime");
    }
    if (transaction->request_blocked) {
        return contract_error(error, MSCONNECTOR_TRANSACTION_TRANSITION_AFTER_TERMINAL,
            "response headers after a terminal decision are not allowed");
    }
    if (!validate_and_record_response_headers(transaction, response, decision, error) ||
        !process_response_headers_phase(transaction, response, decision, error)) {
        return 0;
    }
    transaction->response_headers_processed = 1;
    return handle_decision(transaction, decision, error, &terminal);
}
static int append_response_body_to_engine(
    msconnector_runtime_transaction *transaction,
    const unsigned char *data,
    size_t append_size,
    msconnector_error *error) {
    const msconnector_runtime *runtime = transaction_mutable_runtime(transaction);

    if (append_size == 0U || runtime->config.enable != MSCONNECTOR_BOOL_ON ||
        transaction->request_blocked) {
        return 1;
    }
    return msconnector_modsecurity_append_response_body(
        &transaction->modsecurity, data, append_size, error);
}
static int validate_response_body_append(
    const msconnector_runtime_transaction *transaction,
    const unsigned char *data,
    size_t size,
    msconnector_error *error) {
    const msconnector_runtime *runtime = transaction->runtime;

    if (transaction->completion.finish_attempted || transaction->response_body.finished) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "response body append after the response body was finished", "runtime");
    }
    if (!transaction->response_headers_processed) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "response headers must be processed before response body chunks",
            "runtime");
    }
    if (transaction->request_blocked) {
        return contract_error(error, MSCONNECTOR_TRANSACTION_TRANSITION_AFTER_TERMINAL,
            "response body append after a terminal decision is not allowed");
    }
    if (size > 0U && data == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "response body data is required when size is nonzero", "runtime");
    }
    if (runtime->body_policy.response_body_mode == MSCONNECTOR_BODY_MODE_NONE) {
        return runtime_error(error, MSCONNECTOR_ERROR_UNSUPPORTED_PHASE,
            "response body is disabled", "runtime");
    }
    if (!msconnector_transaction_contract_can_append_body(&transaction->contract, 1)) {
        return contract_error(error, MSCONNECTOR_TRANSACTION_TRANSITION_LATE_PHASE,
            "response body append is outside P4");
    }
    return 1;
}
int msconnector_runtime_transaction_append_response_body_chunk(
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
    if (!validate_response_body_append(transaction, data, size, error)) {
        return 0;
    }
    /* Borrowed response chunks reach the engine in full. These counters
     * describe delivery, not the engine's inspected prefix. */
    transaction->response_body.bytes_seen = msconnector_transaction_counter_add(
        transaction->response_body.bytes_seen, size);
    if (append_size > 0U &&
        !begin_or_resume_streaming_body_phase(transaction,
            MSCONNECTOR_PHASE_RESPONSE_BODY, error)) {
        return 0;
    }
    if (append_size > 0U &&
        msconnector_transaction_contract_record_body(&transaction->contract, 1,
            append_size) != MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        return contract_error(error, MSCONNECTOR_TRANSACTION_TRANSITION_INVALID,
            "response body metadata update failed");
    }
    if (!append_response_body_to_engine(transaction, data, append_size, error)) {
        return 0;
    }
    if (append_size > 0U && runtime->config.enable == MSCONNECTOR_BOOL_ON &&
        !transaction->request_blocked) {
        transaction->response_body.bytes_inspected = msconnector_transaction_counter_add(
            transaction->response_body.bytes_inspected, append_size);
    }
    return 1;
}
static int finish_response_body_in_engine(
    msconnector_runtime_transaction *transaction,
    msconnector_decision *decision,
    msconnector_error *error) {
    const msconnector_runtime *runtime = transaction_mutable_runtime(transaction);

    if (runtime->config.enable != MSCONNECTOR_BOOL_ON ||
        transaction->request_blocked) {
        return 1;
    }
    return msconnector_modsecurity_finish_response_body(
        &transaction->modsecurity, decision, error);
}
int msconnector_runtime_transaction_finish_response_body(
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
    if (transaction->completion.finish_attempted || transaction->response_body.finished) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "response body was already finished", "runtime");
    }
    if (!transaction->response_headers_processed) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "response headers must be processed before response body finalization",
            "runtime");
    }
    if (transaction->request_blocked) {
        return contract_error(error, MSCONNECTOR_TRANSACTION_TRANSITION_AFTER_TERMINAL,
            "response body finalization after a terminal decision is not allowed");
    }
    /* A host configured with response_body_mode=none has no decoded
     * entity-body stream, so it can only close the contract. */
    if (runtime->body_policy.response_body_mode == MSCONNECTOR_BODY_MODE_NONE) {
        if (!begin_contract_phase(transaction, MSCONNECTOR_PHASE_RESPONSE_BODY, error) ||
            !complete_contract_phase(transaction, MSCONNECTOR_PHASE_RESPONSE_BODY, error)) {
            return 0;
        }
        transaction->response_body.finished = 1;
        return mark_flow(transaction, MSCONNECTOR_PHASE_RESPONSE_BODY, error);
    }
    if (!finish_response_body_in_engine(transaction, decision, error)) {
        return 0;
    }
    if (runtime->config.enable != MSCONNECTOR_BOOL_ON &&
        ((transaction->contract.active_phase != MSCONNECTOR_PHASE_RESPONSE_BODY &&
          !begin_contract_phase(transaction, MSCONNECTOR_PHASE_RESPONSE_BODY, error)) ||
         !complete_contract_phase(transaction, MSCONNECTOR_PHASE_RESPONSE_BODY, error))) {
        return 0;
    }
    transaction->response_body.finished = 1;
    if (!mark_flow(transaction, MSCONNECTOR_PHASE_RESPONSE_BODY, error)) {
        return 0;
    }
    return handle_decision(transaction, decision, error, &terminal);
}
int msconnector_runtime_transaction_finish_unobserved_response_body(
    msconnector_runtime_transaction *transaction,
    msconnector_error *error) {
    const msconnector_runtime *runtime;

    if (error != NULL) {
        msconnector_error_init(error);
    }
    if (transaction == NULL || transaction->runtime == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "transaction is required", "runtime");
    }
    runtime = transaction->runtime;
    if (transaction->completion.finish_attempted || transaction->response_body.finished) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "unobserved response body may only be finalized once", "runtime");
    }
    if (!transaction->response_headers_processed) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "response headers must be processed before unobserved response completion",
            "runtime");
    }
    if (runtime->body_policy.response_body_mode != MSCONNECTOR_BODY_MODE_NONE) {
        return runtime_error(error, MSCONNECTOR_ERROR_UNSUPPORTED_PHASE,
            "unobserved response completion requires response_body_mode=none",
            "runtime");
    }
    if (transaction->request_blocked ||
        !begin_contract_phase(transaction, MSCONNECTOR_PHASE_RESPONSE_BODY, error) ||
        !complete_contract_phase(transaction, MSCONNECTOR_PHASE_RESPONSE_BODY, error)) {
        return transaction->request_blocked ?
            contract_error(error, MSCONNECTOR_TRANSACTION_TRANSITION_AFTER_TERMINAL,
                "unobserved response completion after a terminal decision is not allowed") : 0;
    }
    transaction->response_body.finished = 1;
    return mark_flow(transaction, MSCONNECTOR_PHASE_RESPONSE_BODY, error);
}
int msconnector_runtime_transaction_set_response_commit_state_checked(
    msconnector_runtime_transaction *transaction,
    int headers_sent,
    int body_started,
    msconnector_error *error) {
    int result;

    if (error != NULL) {
        msconnector_error_init(error);
    }
    if (transaction == NULL || transaction->runtime == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "transaction is required", "runtime");
    }
    if (transaction->completion.finish_attempted || transaction->completion.finished) {
        return contract_error(error, MSCONNECTOR_TRANSACTION_TRANSITION_AFTER_TERMINAL,
            "response commit after transaction finish is not allowed");
    }
    if ((transaction->response_headers_sent && headers_sent == 0) ||
        (transaction->response_body_started && body_started == 0)) {
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "response commitment state must be monotonic", "runtime");
    }
    result = msconnector_transaction_contract_set_response_committed(
        &transaction->contract, headers_sent != 0 || body_started != 0);
    if (result != MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        return contract_error(error, result,
            "response commit must follow a completed P3");
    }
    transaction->response_headers_sent = headers_sent != 0;
    transaction->response_body_started = body_started != 0;
    transaction->modsecurity.state.response_headers_committed =
        transaction->response_headers_sent;
    transaction->modsecurity.state.response_body_started =
        transaction->response_body_started;
    return 1;
}
void msconnector_runtime_transaction_set_response_commit_state(
    msconnector_runtime_transaction *transaction,
    int headers_sent,
    int body_started) {
    msconnector_error ignored;

    msconnector_error_init(&ignored);
    if (!msconnector_runtime_transaction_set_response_commit_state_checked(transaction,
            headers_sent, body_started, &ignored) && transaction != NULL) {
        (void)msconnector_transaction_contract_fail(&transaction->contract,
            MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE, transaction_now_ms());
    }
}
