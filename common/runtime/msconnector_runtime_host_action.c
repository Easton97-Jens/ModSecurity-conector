/* SPDX-License-Identifier: Apache-2.0 */
/* Common runtime module: host actions, cancel, timeout and failure. */
#include "msconnector_runtime_internal.h"

/* Native body-limit outcomes have stricter host evidence than ordinary rules.
 * Call after the generic metadata/action validation so transport text is safe. */
static int validate_body_limit_host_action(
    const msconnector_runtime_transaction *transaction,
    const msconnector_decision *decision,
    msconnector_decision_action actual_action,
    int visible_http_status,
    const char *transport_result,
    int connection_aborted,
    msconnector_error *error) {
    if (msconnector_decision_is_body_limit(decision) &&
        decision->phase == MSCONNECTOR_PHASE_REQUEST_BODY &&
        (actual_action != MSCONNECTOR_DECISION_ACTION_DENY ||
         visible_http_status != decision->http_status || connection_aborted ||
         strcmp(transport_result, "http_status") != 0)) {
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "a request body-limit decision requires the native HTTP status and deny action", "runtime");
    }
    /* A native response Reject is terminal even when Safe permits late rules
     * to remain log-only. Once committed, only an observed transport stop can
     * enforce it; a replacement status would misrepresent the visible stream. */
    if (msconnector_decision_is_body_limit(decision) &&
        decision->phase == MSCONNECTOR_PHASE_RESPONSE_BODY) {
        const int denied = !transaction->contract.response_committed &&
            actual_action == MSCONNECTOR_DECISION_ACTION_DENY &&
            visible_http_status == decision->http_status && !connection_aborted &&
            strcmp(transport_result, "http_status") == 0;
        const int stopped = transaction->contract.response_committed &&
            (((actual_action == MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION ||
               actual_action == MSCONNECTOR_DECISION_ACTION_DROP) && connection_aborted &&
              strcmp(transport_result, "connection_aborted") == 0) ||
             (actual_action == MSCONNECTOR_DECISION_ACTION_STREAM_RESET &&
              !connection_aborted && strcmp(transport_result, "stream_reset") == 0));
        if (!denied && !stopped) {
            return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
                "a response body-limit decision requires native denial or an observed transport stop",
                "runtime");
        }
    }
    return 1;
}
int msconnector_runtime_transaction_record_host_action(
    msconnector_runtime_transaction *transaction,
    const msconnector_decision *decision,
    msconnector_decision_action actual_action,
    int visible_http_status,
    const char *transport_result,
    int connection_aborted,
    msconnector_error *error) {
    msconnector_runtime_host_action host_action;

    if (error != NULL) {
        msconnector_error_init(error);
    }
    if (transaction == NULL || transaction->runtime == NULL || decision == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "transaction and disruptive decision are required", "runtime");
    }
    if (transaction->event_write_failed != MSCONNECTOR_ERROR_NONE) {
        return replay_event_write_failure(transaction, error);
    }
    if (transaction->completion.finish_attempted || transaction->completion.finished) {
        return contract_error(error, MSCONNECTOR_TRANSACTION_TRANSITION_AFTER_TERMINAL,
            "host action after transaction finish is not allowed");
    }
    if (!msconnector_decision_is_disruptive(decision)) {
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "a host outcome requires a disruptive engine decision", "runtime");
    }
    if (transaction->host_action_event_emitted) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "host action may only be recorded once", "runtime");
    }
    if (!valid_host_action(actual_action) ||
        !bounded_c_string(transport_result, 64U, 1) ||
        !valid_host_transport_result(transport_result)) {
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "host action metadata is invalid or not bounded", "runtime");
    }
    if (visible_http_status != 0 &&
        !msconnector_http_status_is_valid(visible_http_status)) {
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "visible HTTP status is invalid", "runtime");
    }
    if (visible_http_status == 0 && !connection_aborted &&
        actual_action != MSCONNECTOR_DECISION_ACTION_STREAM_RESET) {
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "a non-abort host action requires a visible HTTP status", "runtime");
    }
    if (connection_aborted &&
        actual_action != MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION &&
        actual_action != MSCONNECTOR_DECISION_ACTION_DROP) {
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "a connection abort requires an abort or drop host action", "runtime");
    }
    if (actual_action == MSCONNECTOR_DECISION_ACTION_STREAM_RESET &&
        strcmp(transport_result, "stream_reset") != 0) {
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "a stream reset requires transport_result=stream_reset", "runtime");
    }
    if (strcmp(transport_result, "stream_reset") == 0 &&
        actual_action != MSCONNECTOR_DECISION_ACTION_STREAM_RESET) {
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "transport_result=stream_reset requires a stream-reset action", "runtime");
    }
    if (!validate_body_limit_host_action(transaction, decision, actual_action,
            visible_http_status, transport_result, connection_aborted, error)) {
        return 0;
    }
    host_action.actual_action = actual_action;
    host_action.visible_http_status = visible_http_status;
    host_action.transport_result = transport_result;
    host_action.connection_aborted = connection_aborted != 0;
    if (!emit_decision_event(transaction, decision, &host_action, error)) {
        return 0;
    }
    transaction->host_action_event_emitted = 1;
    return 1;
}
int msconnector_runtime_transaction_record_failure_host_action(
    msconnector_runtime_transaction *transaction,
    int visible_http_status,
    int connection_aborted,
    msconnector_error *error) {
    msconnector_decision decision;
    const char *reason;

    if (error != NULL) {
        msconnector_error_init(error);
    }
    if (transaction == NULL || transaction->runtime == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "transaction is required", "runtime");
    }
    if (transaction->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE ||
        (visible_http_status == 0 && !connection_aborted)) {
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "a typed terminal failure and an observed host action are required",
            "runtime");
    }
    reason = msconnector_transaction_error_class_name(
        transaction->contract.error_class);
    /* Keep the technical cause even when the host can only abort. The
     * observed transport action is supplied separately below. */
    msconnector_decision_set_error(&decision,
        connection_aborted ? transaction->runtime->config.default_error_status :
            visible_http_status, reason);
    decision.phase = contract_terminal_phase(&transaction->contract);
    return msconnector_runtime_transaction_record_host_action(transaction,
        &decision,
        connection_aborted ? MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION :
            MSCONNECTOR_DECISION_ACTION_DENY,
        connection_aborted ? 0 : visible_http_status,
        connection_aborted ? "connection_aborted" : "http_status",
        connection_aborted, error);
}
int msconnector_runtime_transaction_cancel(
    msconnector_runtime_transaction *transaction,
    int upstream_disconnect,
    msconnector_error *error) {
    int result;

    if (error != NULL) {
        msconnector_error_init(error);
    }
    if (transaction == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "transaction is required", "runtime");
    }
    result = msconnector_transaction_contract_cancel(&transaction->contract,
        upstream_disconnect, transaction_now_ms());
    if (result != MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        return contract_error(error, result, "transaction cancel violates the shared contract");
    }
    transaction->request_blocked = 1;
    return emit_contract_terminal_event(transaction, error);
}
int msconnector_runtime_transaction_timeout(
    msconnector_runtime_transaction *transaction,
    msconnector_error *error) {
    int result;

    if (error != NULL) {
        msconnector_error_init(error);
    }
    if (transaction == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "transaction is required", "runtime");
    }
    result = msconnector_transaction_contract_timeout(&transaction->contract,
        transaction_now_ms());
    if (result != MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        return contract_error(error, result, "transaction timeout violates the shared contract");
    }
    transaction->request_blocked = 1;
    return emit_contract_terminal_event(transaction, error);
}
int msconnector_runtime_transaction_fail(
    msconnector_runtime_transaction *transaction,
    msconnector_transaction_error_class error_class,
    msconnector_error *error) {
    int result;
    int terminal_rule_failure;

    if (error != NULL) {
        msconnector_error_init(error);
    }
    if (transaction == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "transaction is required", "runtime");
    }
    if (transaction->event_write_failed != MSCONNECTOR_ERROR_NONE) {
        return replay_event_write_failure(transaction, error);
    }
    terminal_rule_failure =
        transaction->contract.status == MSCONNECTOR_TRANSACTION_STATUS_TERMINAL &&
        transaction->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE &&
        transaction->contract.rule_id[0] != '\0';
    if (terminal_rule_failure &&
        (transaction->host_action_event_emitted || transaction->completion.finish_attempted ||
         transaction->completion.finished)) {
        return contract_error(error, MSCONNECTOR_TRANSACTION_TRANSITION_AFTER_TERMINAL,
            "failure after an accepted host action or finish is not allowed");
    }
    result = msconnector_transaction_contract_fail(&transaction->contract,
        error_class, transaction_now_ms());
    if (result != MSCONNECTOR_TRANSACTION_TRANSITION_OK &&
        transaction->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        return contract_error(error, result,
            "transaction failure violates the shared contract");
    }
    if (result == MSCONNECTOR_TRANSACTION_TRANSITION_OK && terminal_rule_failure) {
        /* EngineDecision remains valid history, but the failed delivery now
         * requires its own once-only technical completion event. */
        transaction->terminal_event_emitted = 0;
    }
    transaction->request_blocked = 1;
    return emit_contract_terminal_event(transaction, error);
}
