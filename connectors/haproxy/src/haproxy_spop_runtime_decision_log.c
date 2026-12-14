/* SPDX-License-Identifier: Apache-2.0 */
/*
 * JSON decision log and Phase 4 Common event records.
 *
 * SPOP runtime module compiled separately with the private declarations in
 * haproxy_spop_runtime_internal.h.
 */

#include "haproxy_spop_runtime_internal.h"

static void json_write_string(FILE *file, const char *value) {
    const unsigned char *cursor;
    size_t value_len;

    fputc('"', file);
    if (value == 0 || bounded_cstring_length(value, RUNTIME_TEXT_LIMIT, &value_len) != 0) {
        fputc('"', file);
        return;
    }
    if (*value == '\0') {
        fputc('"', file);
        return;
    }
    cursor = (const unsigned char *)value;
    for (size_t remaining = value_len; remaining > 0U; --remaining) {
        unsigned char ch = *cursor++;
        switch (ch) {
            case '\\':
                fputs("\\\\", file);
                break;
            case '"':
                fputs("\\\"", file);
                break;
            case '\b':
                fputs("\\b", file);
                break;
            case '\f':
                fputs("\\f", file);
                break;
            case '\n':
                fputs("\\n", file);
                break;
            case '\r':
                fputs("\\r", file);
                break;
            case '\t':
                fputs("\\t", file);
                break;
            default:
                if (ch < 0x20U) {
                    fprintf(file, "\\u%04x", ch);
                } else {
                    fputc(ch, file);
                }
                break;
        }
    }
    fputc('"', file);
}

const char *safe_decision_name(
        const char *decision_text,
        const haproxy_modsecurity_decision *decision) {
    static const char *const allowed[] = {
        "pass", "deny", "redirect", "drop", "fail-closed", "fail-open"
    };
    if (decision_text != 0) {
        for (size_t index = 0U; index < sizeof(allowed) / sizeof(allowed[0]); ++index) {
            if (strcmp(decision_text, allowed[index]) == 0) {
                return allowed[index];
            }
        }
    }
    if (decision != 0 && decision->disruptive != 0) {
        return decision->redirect_url[0] != '\0' ? "redirect" : "deny";
    }
    return "pass";
}

static const char *phase4_requested_action(
        const haproxy_modsecurity_decision *decision,
        const char *decision_text) {
    const char *name = safe_decision_name(decision_text, decision);

    return strcmp(name, "redirect") == 0 ? "redirect" : "deny";
}

static int phase4_common_event_write(
        FILE *file,
        const notify_request *request,
        const haproxy_modsecurity_decision *decision,
        const char *requested_action,
        const char *actual_action,
        const char *reason_code,
        msconnector_error *error) {
    msconnector_event event;
    char line[4096];
    char rule_id[32];
    int json_truncated = 0;
    int original_status;

    if (file == 0 || request == 0 || decision == 0 ||
            requested_action == 0 || actual_action == 0) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_INTERNAL,
            "SPOP event inputs are unavailable", "haproxy-spoe-spop");
        return 0;
    }

    original_status = request->http_metadata.has_response_status ?
        (int)request->response_status : 200;
    /* rule_id is a signed int. Like the rule_id > 0 guard of the SPOP wire
     * path, format only real (positive) rule IDs, with the matching %d
     * conversion; a missing or invalid ID is the empty string that the other
     * connectors' events use for "no rule". */
    if (decision->rule_id > 0) {
        (void)snprintf(rule_id, sizeof(rule_id), "%d", decision->rule_id);
    } else {
        rule_id[0] = '\0';
    }
    msconnector_event_init(&event);
    event.meta.message_id = MSCONN_EVENT_RESPONSE_BLOCKED;
    if (strcmp(actual_action, "abort_connection") == 0) {
        event.meta.message_id = MSCONN_EVENT_PHASE4_HARD_ABORT_AFTER_200;
    } else if (strcmp(actual_action, "log_only") == 0) {
        event.meta.message_id = MSCONN_EVENT_PHASE4_LATE_INTERVENTION;
    }
    event.meta.level = msconnector_event_default_level(event.meta.message_id);
    event.meta.message = msconnector_event_default_message(event.meta.message_id);
    event.meta.event = "phase4_intervention";
    event.meta.connector = "haproxy";
    event.meta.transaction_id = request->request_id;
    event.decision.phase = MSCONNECTOR_PHASE_RESPONSE_BODY;
    event.decision.status = MSCONNECTOR_STATUS_BLOCKED;
    event.decision.action = actual_action;
    event.decision.requested_action = requested_action;
    event.decision.actual_action = actual_action;
    event.decision.rule_id = rule_id;
    event.decision.reason = reason_code;
    event.http.http_status = decision->status;
    event.http.original_http_status = original_status;
    event.http.visible_http_status = original_status;
    if (strcmp(actual_action, "deny") == 0) {
        event.http.visible_http_status = decision->status;
    }
    event.http.transport_result = "not_observable";
    if (strcmp(actual_action, "abort_connection") == 0) {
        event.http.transport_result = "connection_aborted";
    } else if (strcmp(actual_action, "log_only") == 0) {
        event.http.transport_result = "log_only";
    }
    /* The SPOE response rules execute before HAProxy forwards this response.
     * This is source-level host-model metadata only; capability promotion still
     * requires the harness to independently observe the client outcome. */
    event.flags.late_intervention = 0;
    event.flags.response_started = 0;
    event.flags.response_committed = 0;
    event.flags.headers_sent = 0;
    event.flags.body_started = 0;
    event.flags.connection_aborted = 0;

    if (!msconnector_event_write_jsonl_line(&event, line, sizeof(line),
            &json_truncated) || json_truncated) {
        msconnector_error_set(error, json_truncated ? MSCONNECTOR_ERROR_EVENT_TOO_LARGE :
            MSCONNECTOR_ERROR_INTERNAL,
            "SPOP event serialization failed", "haproxy-spoe-spop");
        return 0;
    }
    if (!msconnector_event_file_write(file, line, error)) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_IO,
            "SPOP event write or flush failed", "haproxy-spoe-spop");
        return 0;
    }
    return 1;
}

const char *safe_decision_reason_code(
        const haproxy_modsecurity_decision *decision,
        int modsecurity_processed,
        const char *decision_text) {
    if (decision_text != 0 &&
            strcmp(decision_text, "response-phase-disabled") == 0) {
        return "response_phase_disabled_closed";
    }
    if (decision_text != 0 &&
            strcmp(decision_text, "correlation-failure") == 0) {
        return "response_transaction_correlation_missing_closed";
    }
    if (decision_text != 0 && strcmp(decision_text, "malformed-notify") == 0) {
        return "malformed_notify_closed";
    }
    const char *safe_decision = safe_decision_name(decision_text, decision);

    if (strcmp(safe_decision, "fail-closed") == 0) {
        return "modsecurity_processing_failed_closed";
    }
    if (strcmp(safe_decision, "fail-open") == 0) {
        return "modsecurity_processing_failed_open";
    }
    if (!modsecurity_processed) {
        return "modsecurity_not_processed";
    }
    if (decision != 0 && decision->disruptive != 0) {
        return strcmp(safe_decision, "redirect") == 0
            ? "modsecurity_redirect_intervention"
            : "modsecurity_disruptive_intervention";
    }
    if (decision != 0 && decision->rule_id > 0) {
        return "modsecurity_rule_observed";
    }
    return "modsecurity_allow";
}

static int decision_log_phase4_disruptive(
        const notify_request *request,
        const haproxy_modsecurity_decision *decision,
        int modsecurity_processed) {
    return modsecurity_processed && request->http_metadata.is_response_body &&
        decision->phase == 4 && decision->disruptive != 0 &&
        decision->error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE;
}

static void decision_log_render_metadata(
        FILE *file,
        const agent_state *state,
        const notify_request *request,
        const haproxy_modsecurity_decision *decision,
        int modsecurity_processed,
        const char *decision_text,
        const msconnector_event *request_body_event) {
    /* Canonical evidence never includes payloads or native intervention text. */
    const char *decision_name;
    const char *reason_code;
    const char *requested_action = NULL;
    const char *actual_action = NULL;
    const int phase4_disruptive = decision_log_phase4_disruptive(
        request, decision, modsecurity_processed);
    int original_status;
    time_t now;
    decision_name = safe_decision_name(decision_text, decision);
    reason_code = safe_decision_reason_code(
        decision, modsecurity_processed, decision_text);

    original_status = request->http_metadata.has_response_status ?
        (int)request->response_status : 200;
    if (phase4_disruptive) {
        requested_action = phase4_requested_action(decision, decision_text);
        /* ACK construction requests host control; no host outcome has yet
         * been observed. The native companion records its actual outcome later. */
        actual_action = "";
    }
    now = time(0);
    fputc('{', file);
#define JSON_FIELD_STRING(name, value) \
    fputs("\"" name "\":", file); \
    json_write_string(file, value); \
    fputc(',', file)
#define JSON_FIELD_UINT(name, value) \
    fprintf(file, "\"" name "\":%u,", (unsigned int)(value))
#define JSON_FIELD_INT(name, value) \
    fprintf(file, "\"" name "\":%d,", (int)(value))
#define JSON_FIELD_BOOL(name, value) \
    fprintf(file, "\"" name "\":%s,", (value) ? "true" : "false")
    JSON_FIELD_UINT("timestamp", (unsigned int)now);
    JSON_FIELD_STRING("connector", "haproxy");
    JSON_FIELD_STRING("integration_mode", "spoe-spop-agent");
    if (request_body_event != NULL) {
        /* Native P2 metadata is borrowed from the live owner before handoff.
         * Neither request samples nor ACK construction can supply it. */
        JSON_FIELD_STRING("status", msconnector_status_name(request_body_event->decision.status));
        JSON_FIELD_BOOL("eos_seen", request_body_event->flags.eos_seen);
        JSON_FIELD_BOOL("body_truncated", request_body_event->flags.body_truncated);
        fprintf(file, "\"body_bytes_seen\":%llu,\"body_bytes_inspected\":%llu,",
            (unsigned long long)request_body_event->body.bytes_seen,
            (unsigned long long)request_body_event->body.bytes_inspected);
    }
    JSON_FIELD_STRING("mode", state->config.mode);
    JSON_FIELD_STRING("runtime_mode", state->config.runtime_mode);
    JSON_FIELD_STRING("variant", state->config.variant);
    JSON_FIELD_STRING("case", state->config.case_name);
    JSON_FIELD_STRING("request_id", request->request_id);
    JSON_FIELD_STRING("transaction_id", request->request_id);
    JSON_FIELD_INT("phase", decision->phase);
    JSON_FIELD_BOOL("live_executed", 1);
    JSON_FIELD_BOOL("modsecurity_processed", modsecurity_processed);
    JSON_FIELD_BOOL("request_headers_seen", !request->http_metadata.is_response && request->header_count > 0U);
    JSON_FIELD_BOOL("request_body_seen", !request->http_metadata.is_response && request->has_body);
    JSON_FIELD_BOOL("response_headers_seen", request->http_metadata.is_response && request->header_count > 0U);
    JSON_FIELD_BOOL("response_body_seen", request->http_metadata.is_response_body && request->has_body);
    JSON_FIELD_UINT("expected_status", state->config.expected_status);
    JSON_FIELD_STRING("observed_status", "");
    JSON_FIELD_STRING("result", "");
    JSON_FIELD_STRING("decision", decision_name);
    JSON_FIELD_BOOL("disruptive", decision->disruptive != 0);
    JSON_FIELD_INT("intervention_status", decision->status);
    JSON_FIELD_INT("http_status", decision->status);
    if (phase4_disruptive) {
        JSON_FIELD_STRING("requested_action", requested_action);
        JSON_FIELD_STRING("actual_action", actual_action);
        JSON_FIELD_INT("original_http_status", original_status);
        JSON_FIELD_INT("visible_http_status", strcmp(actual_action, "deny") == 0 ?
            decision->status : original_status);
        JSON_FIELD_BOOL("late_intervention", 0);
        JSON_FIELD_BOOL("headers_sent", 0);
        JSON_FIELD_BOOL("body_started", 0);
        JSON_FIELD_BOOL("response_committed", 0);
        JSON_FIELD_BOOL("connection_aborted", 0);
        JSON_FIELD_STRING("transport_result", "not_observable");
    }
    JSON_FIELD_BOOL("redirect_present", decision->redirect_url[0] != '\0');
    JSON_FIELD_INT("rule_id", decision->rule_id);
    JSON_FIELD_INT("anomaly_score", decision->anomaly_score);
    JSON_FIELD_STRING("audit_log_path", state->config.audit_log);
    JSON_FIELD_STRING("haproxy_log_path", "");
    JSON_FIELD_STRING("spoa_log_path", state->config.log_file);
    JSON_FIELD_STRING("reason_code", reason_code);
    fputs("\"reason\":", file);
    json_write_string(file, reason_code);
    fputs("}\n", file);

#undef JSON_FIELD_STRING
#undef JSON_FIELD_UINT
#undef JSON_FIELD_INT
#undef JSON_FIELD_BOOL
}

static void decision_log_finish_staging(
        FILE *file,
        int event_serialized,
        const size_t *serialized_size,
        msconnector_error *error) {
    /* This FILE is the serialization memory stream, not the physical sink.
     * Its stdio failure is an allocation/serialization error at this boundary. */
    if (!event_serialized && error->code == MSCONNECTOR_ERROR_IO) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_INTERNAL,
            "SPOP event staging failed", "haproxy-spoe-spop");
    }
    if ((ferror(file) || fflush(file) != 0) &&
            error->code == MSCONNECTOR_ERROR_NONE) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_INTERNAL,
            "SPOP decision serialization failed", "haproxy-spoe-spop");
    }
    if (fclose(file) != 0 && error->code == MSCONNECTOR_ERROR_NONE) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_INTERNAL,
            "SPOP decision serialization close failed", "haproxy-spoe-spop");
    }
    if (!event_serialized && error->code == MSCONNECTOR_ERROR_NONE) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_INTERNAL,
            "SPOP event serialization result is unavailable", "haproxy-spoe-spop");
    }
    if (error->code == MSCONNECTOR_ERROR_NONE && *serialized_size > RUNTIME_TEXT_LIMIT) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_EVENT_TOO_LARGE,
            "SPOP decision record exceeds the bounded sink size", "haproxy-spoe-spop");
    }
}

static int decision_log_stage_error_event(FILE *file,
        const notify_request *request,
        const haproxy_modsecurity_decision *decision, msconnector_error *error) {
    char line[4096];
    if (!haproxy_modsecurity_error_event_write_checked(decision, request->request_id,
            line, sizeof(line), error)) {
        return 0;
    }
    if (fputs(line, file) == EOF || ferror(file)) {
        /* This is the bounded serialization stream, not the physical sink. */
        msconnector_error_set(error, MSCONNECTOR_ERROR_INTERNAL,
            "SPOP technical event serialization failed", "haproxy-spoe-spop");
        return 0;
    }
    return 1;
}

static int decision_log_write_observation(
        agent_state *state,
        const notify_request *request,
        const haproxy_modsecurity_decision *decision,
        int modsecurity_processed,
        const char *decision_text,
        const msconnector_event *request_body_event) {
    /*
     * Canonical evidence is metadata-only.  Do not serialize request values,
     * redirect targets, matched data, or libmodsecurity intervention messages:
     * those strings can contain bodies, credentials, cookies, or other input.
     */
    FILE *file;
    int phase4_disruptive;
    char *serialized = NULL;
    size_t serialized_size = 0U;
    msconnector_error error;
    int success = 0;
    int event_serialized = 1;

    if (state == 0 || request == 0 || decision == 0 ||
            !state->decision_log_lock_initialized ||
            pthread_mutex_lock(&state->decision_log_lock) != 0) {
        return 0;
    }
    /* An omitted decision log is optional. A configured failed sink is not. */
    if (state->decision_log_error.code != MSCONNECTOR_ERROR_NONE) {
        goto unlock;
    }
    if (state->decision_log == NULL) {
        success = state->config.decision_log[0] == '\0';
        if (!success) {
            msconnector_error_set(&state->decision_log_error, MSCONNECTOR_ERROR_IO,
                "SPOP decision sink is unavailable", "haproxy-spoe-spop");
        }
        goto unlock;
    }
    msconnector_error_init(&error);
    /* Stage both records so serialization failure never touches the sink. All
     * inputs are bounded fields; the combined record also has a hard size cap. */
    file = open_memstream(&serialized, &serialized_size);
    if (file == NULL) {
        msconnector_error_set(&state->decision_log_error, MSCONNECTOR_ERROR_INTERNAL,
            "SPOP decision serialization allocation failed", "haproxy-spoe-spop");
        goto unlock;
    }
    phase4_disruptive = decision_log_phase4_disruptive(
        request, decision, modsecurity_processed);
    decision_log_render_metadata(file, state, request, decision,
        modsecurity_processed, decision_text, request_body_event);
    if (phase4_disruptive) {
        event_serialized = phase4_common_event_write(file, request, decision,
            phase4_requested_action(decision, decision_text), "",
            safe_decision_reason_code(decision, modsecurity_processed, decision_text),
            &error);
    } else if (decision->error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        event_serialized = decision_log_stage_error_event(file, request, decision, &error);
    }
    decision_log_finish_staging(file, event_serialized, &serialized_size, &error);
    if (error.code == MSCONNECTOR_ERROR_NONE &&
            !msconnector_event_file_write(state->decision_log, serialized, &error)) {
        msconnector_error_set(&error, MSCONNECTOR_ERROR_IO,
            "SPOP decision sink write or flush failed", "haproxy-spoe-spop");
    }
    free(serialized);
    if (error.code != MSCONNECTOR_ERROR_NONE) {
        state->decision_log_error = error;
    } else {
        success = 1;
    }
unlock:
    (void)pthread_mutex_unlock(&state->decision_log_lock);
    return success;
}

int decision_log_write(
        agent_state *state, const notify_request *request,
        const haproxy_modsecurity_decision *decision,
        int modsecurity_processed, const char *decision_text) {
    return decision_log_write_observation(state, request, decision,
        modsecurity_processed, decision_text, NULL);
}

/* Project the live native P2 snapshot into the existing atomic metadata row. */
int decision_log_write_request_complete(
        agent_state *state, const notify_request *request,
        const haproxy_modsecurity_decision *decision,
        const char *decision_text,
        const haproxy_modsecurity_transaction *transaction) {
    msconnector_event event;
    msconnector_error error;
    msconnector_error_init(&error);
    if (!haproxy_modsecurity_transaction_request_body_event(transaction, &event, &error) ||
            event.meta.transaction_id == NULL ||
            strcmp(event.meta.transaction_id, request->request_id) != 0 ||
            event.meta.integration_mode == NULL ||
            strcmp(event.meta.integration_mode, "spoe-spop-agent") != 0) {
        if (error.code == MSCONNECTOR_ERROR_NONE) {
            msconnector_error_set(&error, MSCONNECTOR_ERROR_PHASE_SEQUENCE,
                "native P2 event owner mismatch", "haproxy-spoe-spop");
        }
        if (pthread_mutex_lock(&state->decision_log_lock) == 0) {
            if (state->decision_log_error.code == MSCONNECTOR_ERROR_NONE) {
                state->decision_log_error = error;
            }
            (void)pthread_mutex_unlock(&state->decision_log_lock);
        }
        return 0;
    }
    return decision_log_write_observation(state, request, decision, 1,
        decision_text, &event);
}

int decision_log_failed(agent_state *state) {
    int failed;
    if (state == NULL || !state->decision_log_lock_initialized ||
            pthread_mutex_lock(&state->decision_log_lock) != 0) {
        return 1;
    }
    failed = state->decision_log_error.code != MSCONNECTOR_ERROR_NONE;
    (void)pthread_mutex_unlock(&state->decision_log_lock);
    return failed;
}
