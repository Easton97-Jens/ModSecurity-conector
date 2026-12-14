/* SPDX-License-Identifier: Apache-2.0 */
/* Common runtime module: body progress, snapshots, finish and destroy. */
#include "msconnector_runtime_internal.h"

void msconnector_runtime_transaction_request_body_progress(
    const msconnector_runtime_transaction *transaction,
    msconnector_runtime_body_progress *progress) {
    if (progress == NULL) {
        return;
    }
    memset(progress, 0, sizeof(*progress));
    if (transaction != NULL) {
        progress->bytes_seen = transaction->request_body.bytes_seen;
        progress->bytes_inspected = transaction->request_body.bytes_inspected;
        progress->truncated = transaction->request_body.truncated;
        progress->finished = transaction->request_body.finished;
        progress->limit_outcome = transaction->request_body.limit_outcome;
        progress->bytes_retained = transaction->request_body.bytes_retained;
    }
}
void msconnector_runtime_transaction_response_body_progress(
    const msconnector_runtime_transaction *transaction,
    msconnector_runtime_body_progress *progress) {
    if (progress == NULL) {
        return;
    }
    memset(progress, 0, sizeof(*progress));
    if (transaction != NULL) {
        progress->bytes_seen = transaction->response_body.bytes_seen;
        progress->bytes_inspected = transaction->response_body.bytes_inspected;
        progress->truncated = transaction->response_body.truncated;
        progress->finished = transaction->response_body.finished;
        progress->limit_outcome = transaction->response_body.limit_outcome;
    }
}
int msconnector_runtime_transaction_snapshot_get(
    const msconnector_runtime_transaction *transaction,
    msconnector_runtime_transaction_snapshot *snapshot) {
    if (snapshot == NULL) return 0;
    memset(snapshot, 0, sizeof(*snapshot));
    if (transaction == NULL) return 0;
    snapshot->contract = transaction->contract;
    snapshot->request_body = transaction->request_body;
    snapshot->response_body = transaction->response_body;
    snapshot->response_original_status = transaction->response_original_status;
    snapshot->response_headers_processed = transaction->response_headers_processed;
    snapshot->response_headers_sent = transaction->response_headers_sent;
    snapshot->response_body_started = transaction->response_body_started;
    snapshot->finished = transaction->completion.finished;
    return 1;
}
static int runtime_transaction_cleanup_checked(
    msconnector_runtime_transaction *transaction,
    msconnector_error *error) {
    int cleanup_result;

    if (transaction == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "transaction is required", "runtime");
    }
    if (!msconnector_runtime_transaction_finish(transaction, error)) {
        return 0;
    }
    if (transaction->native_started) {
        msconnector_modsecurity_transaction_cleanup(&transaction->modsecurity);
        transaction->native_started = 0;
    }
    cleanup_result = msconnector_transaction_contract_cleanup(&transaction->contract,
        transaction_now_ms());
    if (cleanup_result != MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        return contract_error(error, cleanup_result,
            "transaction cleanup did not complete");
    }
    return emit_cleanup_event(transaction, error);
}
static void runtime_transaction_cleanup_best_effort(
    msconnector_runtime_transaction *transaction) {
    msconnector_error ignored;

    if (transaction == NULL) {
        return;
    }
    msconnector_error_init(&ignored);
    if (!transaction->completion.finish_attempted) {
        (void)msconnector_runtime_transaction_finish(transaction, &ignored);
    }
    if (transaction->completion.cleanup_event_sequence == 0UL && !transaction->flow.immutable) {
        (void)reserve_cleanup_event_sequence(transaction, &ignored);
    }
    if (transaction->native_started) {
        msconnector_modsecurity_transaction_cleanup(&transaction->modsecurity);
        transaction->native_started = 0;
    }
    (void)msconnector_transaction_contract_cleanup(&transaction->contract,
        transaction_now_ms());
    (void)emit_cleanup_event(transaction, &ignored);
}
int msconnector_runtime_transaction_finalize_and_snapshot(
    msconnector_runtime_transaction **transaction_pointer,
    msconnector_runtime_transaction_snapshot *snapshot,
    msconnector_error *error) {
    msconnector_runtime_transaction *transaction;

    if (error != NULL) {
        msconnector_error_init(error);
    }
    if (transaction_pointer == NULL || *transaction_pointer == NULL || snapshot == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "transaction and snapshot are required", "runtime");
    }
    transaction = *transaction_pointer;
    if (!runtime_transaction_cleanup_checked(transaction, error)) {
        return 0;
    }
    if (!msconnector_runtime_transaction_snapshot_get(transaction, snapshot) ||
        !snapshot->finished || !snapshot->contract.cleanup_started ||
        !snapshot->contract.cleanup_complete ||
        snapshot->contract.status != MSCONNECTOR_TRANSACTION_STATUS_CLEANED) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "transaction cleanup snapshot is incomplete", "runtime");
    }
    msconnector_secure_zero(transaction, sizeof(*transaction));
    free(transaction);
    *transaction_pointer = NULL;
    return 1;
}
int msconnector_runtime_transaction_process_response(
    msconnector_runtime_transaction *transaction,
    const msconnector_response *response,
    msconnector_decision *decision,
    msconnector_error *error) {
    const msconnector_runtime *runtime;
    if (error != NULL) {
        msconnector_error_init(error);
    }
    if (transaction == NULL || response == NULL || decision == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "transaction, response and decision are required", "runtime");
    }
    if (transaction->event_write_failed != MSCONNECTOR_ERROR_NONE) {
        return replay_event_write_failure(transaction, error);
    }
    runtime = transaction->runtime;
    msconnector_decision_set_allow(decision);
    if (transaction->completion.finish_attempted || transaction->response_headers_processed) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "response processing may only be attempted once", "runtime");
    }
    if (transaction->request_blocked) {
        return 1;
    }
    if (!msconnector_runtime_transaction_process_response_headers(
            transaction, response, decision, error)) {
        return 0;
    }
    if (transaction->request_blocked) {
        return 1;
    }
    if (runtime->body_policy.response_body_mode == MSCONNECTOR_BODY_MODE_NONE &&
        response->body.size > 0U) {
        return runtime_error(error, MSCONNECTOR_ERROR_UNSUPPORTED_PHASE,
            "response body is disabled", "runtime");
    }
    if (runtime->body_policy.response_body_mode != MSCONNECTOR_BODY_MODE_NONE &&
        !msconnector_runtime_transaction_append_response_body_chunk(
            transaction, response->body.data, response->body.size, error)) {
        return 0;
    }
    return msconnector_runtime_transaction_finish_response_body(
        transaction, decision, error);
}
static int finish_transaction_with_logging(
    msconnector_runtime_transaction *transaction,
    msconnector_error *error) {
    transaction->completion.finish_attempted = 1;
    if (transaction->native_started) {
        int logged;

        logged = msconnector_modsecurity_process_logging(&transaction->modsecurity, error);
        if (!logged) {
            msconnector_error terminal_error;
            transaction->completion.finish_error = error == NULL || error->code == MSCONNECTOR_ERROR_NONE ?
                MSCONNECTOR_ERROR_MODSECURITY_FAILURE : error->code;
            if (transaction->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE) {
                msconnector_transaction_error_class cause = transaction->completion.finish_error ==
                    MSCONNECTOR_ERROR_MODSECURITY_FAILURE ?
                    MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE :
                    MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR;
                (void)msconnector_transaction_contract_fail(&transaction->contract,
                    cause, transaction_now_ms());
                transaction->contract.error_phase = MSCONNECTOR_PHASE_LOGGING;
            }
            msconnector_error_init(&terminal_error);
            (void)emit_contract_terminal_event(transaction, &terminal_error);
            /* finish_attempted already seals host callbacks. Freeze event
             * metadata after the audit failure's terminal event attempt. */
            (void)reserve_cleanup_event_sequence(transaction, &terminal_error);
            (void)msconnector_flow_guard_mark_immutable(&transaction->flow);
            return 0;
        }
    }
    if (!reserve_cleanup_event_sequence(transaction, error)) return 0;
    if (msconnector_flow_guard_mark_immutable(&transaction->flow) !=
        MSCONNECTOR_FLOW_GUARD_OK) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "transaction could not be made immutable", "flow_guard");
    }
    transaction->completion.finished = 1;
    return 1;
}
static int prepare_transaction_finish(
    const msconnector_runtime_transaction *transaction,
    msconnector_error *error,
    int *already_finished) {
    *already_finished = 0;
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
    if (transaction->completion.finished) {
        *already_finished = 1;
        return 1;
    }
    if (transaction->completion.finish_attempted) {
        return runtime_error(error, transaction->completion.finish_error == MSCONNECTOR_ERROR_NONE ?
            MSCONNECTOR_ERROR_INTERNAL : transaction->completion.finish_error,
            "transaction finish previously failed", "runtime");
    }
    return 1;
}
int msconnector_runtime_transaction_finish_host_rejected_request_body(
    msconnector_runtime_transaction *transaction,
    msconnector_error *error) {
    int already_finished;

    if (!prepare_transaction_finish(transaction, error, &already_finished)) {
        return 0;
    }
    if (already_finished) {
        return 1;
    }
    if (!transaction->native_started) {
        return finish_transaction_with_logging(transaction, error);
    }
    if ((!transaction->defer_request_body_eos &&
         transaction->runtime->body_policy.request_body_mode != MSCONNECTOR_BODY_MODE_STREAMING) ||
        transaction->request_body.finished || transaction->response_headers_processed) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "host-rejected request body must be incomplete streaming before response processing",
            "runtime");
    }
    return finish_transaction_with_logging(transaction, error);
}
int msconnector_runtime_transaction_finish(
    msconnector_runtime_transaction *transaction,
    msconnector_error *error) {
    int already_finished;

    if (!prepare_transaction_finish(transaction, error, &already_finished)) {
        return 0;
    }
    if (already_finished) {
        return 1;
    }
    if (transaction->native_started && !transaction->request_blocked &&
        (transaction->defer_request_body_eos ||
         transaction->runtime->body_policy.request_body_mode == MSCONNECTOR_BODY_MODE_STREAMING) &&
        !transaction->request_body.finished) {
        (void)msconnector_transaction_contract_fail(&transaction->contract,
            MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE, transaction_now_ms());
        transaction->request_blocked = 1;
        if (!emit_contract_terminal_event(transaction, error)) {
            return 0;
        }
        return contract_error(error, MSCONNECTOR_TRANSACTION_TRANSITION_SKIPPED_PHASE,
            "streaming request body reached transaction finish without end-of-stream");
    }
    if (transaction->native_started && transaction->response_headers_processed &&
        !transaction->request_blocked &&
        !transaction->response_body.finished) {
        (void)msconnector_transaction_contract_fail(&transaction->contract,
            MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE, transaction_now_ms());
        transaction->request_blocked = 1;
        if (!emit_contract_terminal_event(transaction, error)) {
            return 0;
        }
        return contract_error(error, MSCONNECTOR_TRANSACTION_TRANSITION_SKIPPED_PHASE,
            "response reached transaction finish without response-body end-of-stream");
    }
    if (msconnector_transaction_contract_finish(&transaction->contract,
            transaction_now_ms()) != MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        if (!emit_contract_terminal_event(transaction, error)) {
            return 0;
        }
        return contract_error(error, MSCONNECTOR_TRANSACTION_TRANSITION_SKIPPED_PHASE,
            "transaction finish requires P1 through P4 or a terminal decision");
    }
    if (transaction->contract.status == MSCONNECTOR_TRANSACTION_STATUS_TERMINAL &&
        !emit_contract_terminal_event(transaction, error)) {
        return 0;
    }
    return finish_transaction_with_logging(transaction, error);
}
const char *msconnector_runtime_transaction_id(
    const msconnector_runtime_transaction *transaction) {
    return transaction == NULL ? NULL : transaction->metadata.transaction_id;
}
void msconnector_runtime_transaction_destroy(
    msconnector_runtime_transaction **transaction_pointer) {
    msconnector_runtime_transaction *transaction;
    if (transaction_pointer == NULL || *transaction_pointer == NULL) {
        return;
    }
    transaction = *transaction_pointer;
    runtime_transaction_cleanup_best_effort(transaction);
    msconnector_secure_zero(transaction, sizeof(*transaction));
    free(transaction);
    *transaction_pointer = NULL;
}
