/* SPDX-License-Identifier: Apache-2.0 */
#include "haproxy_modsecurity_binding.h"
#include "haproxy_modsecurity_mapper.h"

#include <dirent.h>
#include <errno.h>
#include <stdint.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>

#include <modsecurity/modsecurity.h>
#include <modsecurity/rules_set.h>
#include <modsecurity/transaction.h>

#include "msconnector/config_parser.h"
#include "msconnector/decision.h"
#include "msconnector/directive_adapter.h"
#include "msconnector/directive_spec.h"
#include "msconnector/directives.h"
#include "msconnector/dos_guard.h"
#include "msconnector/event.h"
#include "msconnector/event_jsonl.h"
#include "msconnector/flow_guard.h"
#include "msconnector/headers.h"
#include "msconnector/integrity_event.h"
#include "msconnector/limits.h"
#include "msconnector/intervention.h"
#include "msconnector/json_escape.h"
#include "msconnector/late_intervention.h"
#include "msconnector/native_result.h"
#include "msconnector/log_sanitize.h"
#include "msconnector/redaction.h"
#include "msconnector/resource_limits.h"
#include "msconnector/rule_id.h"
#include "msconnector/rule_loader.h"
#include "msconnector/rule_load_stats.h"
#include "msconnector/status.h"
#include "msconnector/transaction_contract.h"
#include "connectors/profile_registry.h"

#define HAPROXY_MODSECURITY_EXPECTED_STATUS 403
#define HAPROXY_PATH_LIMIT 4096U
#define HAPROXY_P4_MATCH_CAPACITY 256U

static int bounded_cstring_length(const char *value, size_t max_len, size_t *out_len) {
    if (value == 0 || out_len == 0 || max_len == 0) {
        return -1;
    }
    for (size_t length = 0U; length < max_len; ++length) {
        if (value[length] == '\0') {
            *out_len = length;
            return 0;
        }
    }
    return -1;
}

static void copy_message(char *dst, size_t dst_len, const char *src) {
    if (dst == 0 || dst_len == 0) {
        return;
    }
    if (src == 0) {
        dst[0] = '\0';
        return;
    }
    snprintf(dst, dst_len, "%s", src);
}

/* The Common contract and native ModSecurity transaction must use the same
 * byte-for-byte correlation ID.  Do not truncate a host-supplied ID here:
 * a prefix collision would split ownership and companion lookup semantics. */
static int copy_valid_haproxy_transaction_id(char *out, size_t out_size,
        const char *value) {
    size_t length = 0U;

    if (out == 0 || out_size == 0U ||
            bounded_cstring_length(value, out_size, &length) != 0 ||
            !msconnector_transaction_contract_validate_transaction_id_bytes(value,
                length)) {
        return 0;
    }
    memcpy(out, value, length);
    out[length] = '\0';
    return 1;
}

static void init_decision(haproxy_modsecurity_decision *decision, int phase) {
    msconnector_decision common_decision;
    msconnector_decision_init(&common_decision);
    if (decision == 0) {
        return;
    }
    memset(decision, 0, sizeof(*decision));
    decision->status = 200;
    decision->phase = phase;
    copy_message(decision->action, sizeof(decision->action), "pass");
}

static void native_error_decision(haproxy_modsecurity_decision *decision,
        const char *message) {
    if (decision == 0) {
        return;
    }
    decision->status = 500;
    decision->error_class = MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE;
    decision->disruptive = 1;
    decision->body_limit = 0;
    decision->rule_id = 0;
    decision->redirect_url[0] = '\0';
    copy_message(decision->action, sizeof(decision->action), "error");
    copy_message(decision->log_message, sizeof(decision->log_message), message);
}

static void init_intervention(ModSecurityIntervention *intervention) {
    intervention->status = 200;
    intervention->pause = 0;
    intervention->url = 0;
    intervention->log = 0;
    intervention->disruptive = 0;
}

struct haproxy_modsecurity_engine {
    msconnector_config common_config;
    ModSecurity *modsec;
    RulesSet *rules;
};

typedef struct haproxy_modsecurity_body_state {
    int processed;
    int started;
    uint64_t bytes_seen;
    uint64_t bytes_inspected;
} haproxy_modsecurity_body_state;

struct haproxy_modsecurity_transaction {
    haproxy_modsecurity_engine *engine;
    Transaction *transaction;
    int logging_done;
    int error_event_emitted;
    int request_headers_processed;
    haproxy_modsecurity_body_state request_body;
    int response_headers_processed;
    haproxy_modsecurity_body_state response_body;
    struct {
        int started;
        int valid;
        int completed;
        int emission_started;
        int emission_finished;
        size_t next_index;
        size_t before_count;
        size_t after_count;
        uint64_t body_length;
        int64_t before[HAPROXY_P4_MATCH_CAPACITY];
        int64_t after[HAPROXY_P4_MATCH_CAPACITY];
    } response_matches;
    haproxy_modsecurity_decision pending_request_intervention;
    int request_intervention_pending;
    haproxy_modsecurity_decision pending_response_intervention;
    int response_intervention_pending;
    char request_id[128];
    msconnector_transaction_contract contract;
    int contract_initialized;
    int request_authorization_only;
    /* Companion ownership and the actual returned host result share a lifetime. */
    struct {
        int response_phases_require_companion;
        int response_companion_handed_off;
        int response_companion_claimed;
        int outcome_recorded;
        int native_response_status;
        msconnector_decision_action response_companion_action;
        char response_companion_transport_result[32];
        int response_companion_visible_status;
        int response_companion_connection_aborted;
    } response_companion;
};

msconnector_transaction_error_class haproxy_modsecurity_transaction_error(
        const haproxy_modsecurity_transaction *transaction) {
    return transaction != NULL ? transaction->contract.error_class :
        MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR;
}

static enum msconnector_phase contract_phase_from_decision(int phase) {
    switch (phase) {
    case 1: return MSCONNECTOR_PHASE_REQUEST_HEADERS;
    case 2: return MSCONNECTOR_PHASE_REQUEST_BODY;
    case 3: return MSCONNECTOR_PHASE_RESPONSE_HEADERS;
    case 4: return MSCONNECTOR_PHASE_RESPONSE_BODY;
    default: return MSCONNECTOR_PHASE_LOGGING;
    }
}

static int decision_phase_from_contract(int phase) {
    switch (phase) {
    case MSCONNECTOR_PHASE_REQUEST_HEADERS: return 1;
    case MSCONNECTOR_PHASE_REQUEST_BODY: return 2;
    case MSCONNECTOR_PHASE_RESPONSE_HEADERS: return 3;
    case MSCONNECTOR_PHASE_RESPONSE_BODY: return 4;
    default: return 5;
    }
}

static msconnector_transaction_error_class retain_transaction_failure(
        haproxy_modsecurity_transaction *transaction,
        const haproxy_modsecurity_decision *decision,
        msconnector_transaction_error_class error_class) {
    if (transaction->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        return transaction->contract.error_class;
    }
    (void)msconnector_transaction_contract_fail(&transaction->contract, error_class, 0U);
    if (decision != NULL && (transaction->contract.error_phase < 0 ||
            transaction->contract.active_phase < 0)) {
        transaction->contract.error_phase = contract_phase_from_decision(decision->phase);
    }
    return error_class;
}

static void transaction_failure(haproxy_modsecurity_transaction *transaction,
        haproxy_modsecurity_decision *decision,
        msconnector_transaction_error_class error_class, const char *message) {
    if (transaction != NULL) {
        error_class = retain_transaction_failure(transaction, decision, error_class);
    }
    if (decision == NULL) {
        return;
    }
    native_error_decision(decision, message);
    decision->error_class = error_class;
    if (transaction != NULL && transaction->contract.error_phase >= 0) {
        decision->phase = decision_phase_from_contract(transaction->contract.error_phase);
    }
    if (error_class == MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT && transaction != NULL) {
        const haproxy_modsecurity_decision *pending = decision->phase == 4 ?
            &transaction->pending_response_intervention : &transaction->pending_request_intervention;
        const int has_pending = decision->phase == 4 ?
            transaction->response_intervention_pending : transaction->request_intervention_pending;
        if (has_pending && pending->body_limit &&
                (pending->status == 403 || pending->status == 413)) {
            /* The native Engine supplied this outcome. A typed cause alone
             * cannot justify manufacturing an HTTP inspection-limit status. */
            *decision = *pending;
        }
    }
}

int haproxy_modsecurity_error_event_write_checked(
        const haproxy_modsecurity_decision *decision, const char *transaction_id,
        char *line, size_t line_size, msconnector_error *error) {
    msconnector_event event;
    const char *id;
    int truncated = 0;
    if (line == NULL || line_size == 0U || decision == NULL) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_INTERNAL,
            "HAProxy error event serialization input is invalid", "haproxy");
        return 0;
    }
    line[0] = '\0';
    if (decision->error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        return 1;
    }
    switch (decision->error_class) {
    case MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE: id = MSCONN_EVENT_INVALID_ENGINE_RESPONSE; break;
    case MSCONNECTOR_TRANSACTION_ERROR_ENGINE_TIMEOUT: id = MSCONN_EVENT_ENGINE_TIMEOUT; break;
    case MSCONNECTOR_TRANSACTION_ERROR_ENGINE_UNAVAILABLE: id = MSCONN_EVENT_ENGINE_UNAVAILABLE; break;
    case MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT: id = MSCONN_EVENT_BODY_LIMIT; break;
    case MSCONNECTOR_TRANSACTION_ERROR_CLIENT_CANCEL: id = MSCONN_EVENT_CLIENT_CANCEL; break;
    case MSCONNECTOR_TRANSACTION_ERROR_UPSTREAM_DISCONNECT: id = MSCONN_EVENT_UPSTREAM_DISCONNECT; break;
    case MSCONNECTOR_TRANSACTION_ERROR_PROTOCOL:
    case MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE:
    case MSCONNECTOR_TRANSACTION_ERROR_CORRELATION_MISSING:
    case MSCONNECTOR_TRANSACTION_ERROR_CORRELATION_EXPIRED:
    case MSCONNECTOR_TRANSACTION_ERROR_CORRELATION_MISMATCH: id = MSCONN_EVENT_PROTOCOL_ERROR; break;
    default: id = MSCONN_EVENT_CONNECTOR_ERROR; break;
    }
    msconnector_event_init(&event);
    event.meta.connector = "haproxy";
    event.meta.transaction_id = transaction_id != NULL ? transaction_id : "";
    event.meta.message_id = id;
    event.decision.phase = contract_phase_from_decision(decision->phase);
    event.decision.status = decision->error_class == MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT ?
        MSCONNECTOR_STATUS_BLOCKED : MSCONNECTOR_STATUS_ERROR;
    event.decision.requested_action = decision->error_class == MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT ? "deny" : "error";
    event.decision.action = event.decision.requested_action;
    event.decision.actual_action = "";
    event.decision.rule_id = "";
    if (!msconnector_event_write_jsonl_line(&event, line, line_size, &truncated)) {
        msconnector_error_set(error, truncated ? MSCONNECTOR_ERROR_EVENT_TOO_LARGE :
            MSCONNECTOR_ERROR_INTERNAL, "HAProxy error event serialization failed", "haproxy");
        return 0;
    }
    return 1;
}

int haproxy_modsecurity_error_event_write(
        const haproxy_modsecurity_decision *decision, const char *transaction_id,
        char *line, size_t line_size) {
    return haproxy_modsecurity_error_event_write_checked(decision, transaction_id,
        line, line_size, NULL) && line[0] != '\0';
}

const char *haproxy_modsecurity_transaction_id(
        const haproxy_modsecurity_transaction *transaction) {
    return transaction != NULL ? transaction->request_id : "";
}

int haproxy_modsecurity_transaction_error_event_write_checked(
        haproxy_modsecurity_transaction *transaction,
        haproxy_modsecurity_decision *decision, char *line, size_t line_size,
        msconnector_error *error) {
    if (transaction == NULL || decision == NULL || line == NULL || line_size == 0U) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_INTERNAL,
            "HAProxy transaction error event input is invalid", "haproxy");
        return 0;
    }
    line[0] = '\0';
    if (transaction->error_event_emitted) {
        return 1;
    }
    if (transaction->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        decision->error_class = transaction->contract.error_class;
    }
    if (transaction->contract.error_phase >= 0) {
        decision->phase = decision_phase_from_contract(transaction->contract.error_phase);
    }
    if (!haproxy_modsecurity_error_event_write_checked(decision, transaction->request_id,
            line, line_size, error)) {
        return 0;
    }
    transaction->error_event_emitted = line[0] != '\0';
    return 1;
}

int haproxy_modsecurity_transaction_error_event_write(
        haproxy_modsecurity_transaction *transaction,
        haproxy_modsecurity_decision *decision, char *line, size_t line_size) {
    return haproxy_modsecurity_transaction_error_event_write_checked(transaction,
        decision, line, line_size, NULL) && line[0] != '\0';
}

typedef int (*haproxy_modsecurity_body_append)(
    Transaction *transaction,
    const unsigned char *body,
    size_t body_len);

typedef int (*haproxy_modsecurity_body_finish)(Transaction *transaction);

typedef struct haproxy_modsecurity_body_phase {
    int phase;
    int *headers_processed;
    int *body_processed;
    int *body_started;
    uint64_t *body_bytes_seen;
    uint64_t *body_bytes_inspected;
    const char *missing_message;
    const char *headers_required_message;
    const char *append_after_eos_message;
    const char *pointer_required_message;
    const char *append_failed_message;
    const char *finish_once_message;
    const char *finish_failed_message;
    haproxy_modsecurity_body_append append_body;
    haproxy_modsecurity_body_finish finish_body;
} haproxy_modsecurity_body_phase;

static int haproxy_common_sdk_probe_semantics(void) {
    enum msconnector_bool_option bool_value;
    enum msconnector_phase4_mode phase4_value;
    size_t size_value;
    int status_value;
    char adapter_error[128];

    if (msconnector_parse_bool("on", &bool_value) != 1 ||
            msconnector_parse_phase4_mode("safe", &phase4_value) != 1 ||
            msconnector_parse_size("1048576", &size_value) != 1 ||
            msconnector_parse_http_status("403", &status_value) != 1) {
        return -1;
    }
    if (msconnector_directive_spec_find(MSCONNECTOR_DIRECTIVE_RULES_FILE) == 0 ||
            msconnector_directive_adapter_validate_all(adapter_error, sizeof(adapter_error)) != 1) {
        return -1;
    }
    return bool_value == MSCONNECTOR_BOOL_UNSET || phase4_value == MSCONNECTOR_PHASE4_MODE_UNSET ||
        size_value == 0U || status_value == 0 ? -1 : 0;
}

static int file_exists(const char *path) {
    struct stat st;
    return path != 0 && path[0] != '\0' && stat(path, &st) == 0 && S_ISREG(st.st_mode);
}

static int dir_exists(const char *path) {
    struct stat st;
    return path != 0 && path[0] != '\0' && stat(path, &st) == 0 && S_ISDIR(st.st_mode);
}

static int has_conf_suffix(const char *name) {
    size_t len;

    if (name == 0) {
        return 0;
    }
    if (bounded_cstring_length(name, HAPROXY_PATH_LIMIT, &len) != 0) {
        return 0;
    }
    return len > 5U && strcmp(name + len - 5U, ".conf") == 0;
}

static int compare_strings(const void *left, const void *right) {
    const char *const *a = (const char *const *)left;
    const char *const *b = (const char *const *)right;
    return strcmp(*a, *b);
}

static void free_string_list(char **items, size_t count) {
    if (items == 0) {
        return;
    }
    for (size_t i = 0; i < count; ++i) {
        free(items[i]);
    }
    free(items);
}

static char *join_path(const char *dir, const char *name) {
    size_t dir_len;
    size_t name_len;
    char *path;

    if (dir == 0 || name == 0) {
        return 0;
    }
    if (bounded_cstring_length(dir, HAPROXY_PATH_LIMIT, &dir_len) != 0 ||
            bounded_cstring_length(name, HAPROXY_PATH_LIMIT, &name_len) != 0 ||
            dir_len > SIZE_MAX - name_len - 2U) {
        return 0;
    }
    path = (char *)calloc(dir_len + name_len + 2U, 1U);
    if (path == 0) {
        return 0;
    }
    memcpy(path, dir, dir_len);
    if (dir_len > 0 && dir[dir_len - 1U] != '/') {
        path[dir_len++] = '/';
    }
    memcpy(path + dir_len, name, name_len + 1U);
    return path;
}

/* Keep bounded Rule-ID decoding separate from intervention ownership and
 * enforcement. Missing or malformed IDs must leave the existing ID intact. */
static void capture_log_rule_id(haproxy_modsecurity_decision *decision,
        const char *log) {
    char common_rule_id[64] = {0};
    char *end = 0;
    long parsed;

    if (msconnector_rule_id_extract_from_message(log, common_rule_id,
            sizeof(common_rule_id)) <= 0) {
        return;
    }
    parsed = strtol(common_rule_id, &end, 10);
    if (end != common_rule_id && end != 0 && *end == '\0' &&
            parsed >= 0L && parsed <= (long)INT_MAX) {
        decision->rule_id = (int)parsed;
    }
}

static int capture_intervention_action(
        const ModSecurityIntervention *intervention,
        int body_limit,
        haproxy_modsecurity_decision *decision) {
    const char *redirect_url;
    size_t redirect_length = 0U;

    if (intervention == 0 || decision == 0) {
        return 1;
    }
    redirect_url = intervention->url;
    if (body_limit || redirect_url == 0 || redirect_url[0] == '\0') {
        copy_message(decision->action, sizeof(decision->action), "deny");
        return 0;
    }
    if (!haproxy_modsecurity_redirect_url_length(redirect_url,
            sizeof(decision->redirect_url), &redirect_length)) {
        native_error_decision(decision, "invalid native redirect URL");
        return 1;
    }
    copy_message(decision->action, sizeof(decision->action), "redirect");
    memcpy(decision->redirect_url, redirect_url, redirect_length + 1U);
    return 0;
}

static int capture_intervention_details(
        const ModSecurityIntervention *intervention,
        int phase, haproxy_modsecurity_decision *decision,
        int response_append_active, int response_body_eos) {
    msconnector_intervention common_intervention;
    int truncated = 0;
    int body_limit;
    enum msconnector_phase common_phase;
    char rule_id[MSCONNECTOR_MAX_RULE_ID_LENGTH + 1U] = {0};

    common_intervention = msconnector_intervention_make(
        intervention->disruptive, intervention->status, intervention->url,
        intervention->log);
    common_phase = MSCONNECTOR_PHASE_CONNECTION;
    if (phase == 2) {
        common_phase = MSCONNECTOR_PHASE_REQUEST_BODY;
    }
    body_limit = msconnector_intervention_is_request_body_limit_rejection(
        common_phase, &common_intervention);
    /* Preserve native NULL versus an invalid empty redirect pointer. */
    common_intervention.redirect_url = intervention->url;
    capture_log_rule_id(decision, intervention->log);
    if (msconnector_rule_id_extract_from_message(intervention->log,
            rule_id, sizeof(rule_id)) < 0 && phase == 4 &&
        response_append_active && intervention->disruptive) {
        native_error_decision(decision, "malformed response append metadata");
        return 1;
    }
    decision->body_limit = body_limit ||
        msconnector_intervention_is_response_body_limit_rejection(
            phase == 4 ? MSCONNECTOR_PHASE_RESPONSE_BODY : common_phase,
            &common_intervention, rule_id, response_append_active,
            response_body_eos);
    if (phase == 4 && response_append_active &&
        intervention->disruptive && !decision->body_limit) {
        native_error_decision(decision, "unexpected disruptive response append");
        return 1;
    }
    if (decision->body_limit) {
        decision->error_class = MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT;
    }
    decision->disruptive = intervention->disruptive;
    if (intervention->status > 0) {
        decision->status = intervention->status;
    } else {
        decision->status = HAPROXY_MODSECURITY_EXPECTED_STATUS;
    }
    if (capture_intervention_action(intervention, body_limit, decision) != 0) {
        return 1;
    }
    copy_message(decision->log_message, sizeof(decision->log_message),
        intervention->log);
    msconnector_sanitize_log_message(intervention->log, intervention->log != 0 ? strlen(intervention->log) : 0U,
        decision->log_message, sizeof(decision->log_message), &truncated);
    return 0;
}

static int capture_intervention(
        Transaction *transaction,
        int phase,
        haproxy_modsecurity_decision *decision,
        int response_append_active, int response_body_eos) {
    ModSecurityIntervention intervention;
    int native_result;

    if (transaction == 0 || decision == 0) {
        return 1;
    }
    init_decision(decision, phase);
    init_intervention(&intervention);
    native_result = msc_intervention(transaction, &intervention);
    if ((native_result != 0 && native_result != 1) ||
        (intervention.disruptive != 0 && intervention.disruptive != 1) ||
        (native_result == 0 && intervention.disruptive)) {
        native_error_decision(decision, "invalid native intervention result");
        msc_intervention_cleanup(&intervention);
        return 1;
    }
    if (native_result == 1 &&
        capture_intervention_details(&intervention, phase, decision,
            response_append_active, response_body_eos) != 0) {
        msc_intervention_cleanup(&intervention);
        return 1;
    }
    /* The structured logged-ID list is not causal metadata: it may contain
     * earlier non-disruptive matches and omit nolog rules. Never overwrite
     * the intervention record with an arbitrary list element. */
    msc_intervention_cleanup(&intervention);
    return 0;
}

static int record_contract_decision(
        haproxy_modsecurity_transaction *transaction,
        const haproxy_modsecurity_decision *decision) {
    msconnector_decision common;
    char rule_id[32];
    msconnector_transaction_decision_kind kind;

    if (transaction == 0 || decision == 0) {
        return MSCONNECTOR_TRANSACTION_TRANSITION_INVALID;
    }
    if (decision->body_limit != 0) {
        return msconnector_transaction_contract_fail(&transaction->contract,
            MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT, 0U);
    }
    if (strcmp(decision->action, "error") == 0) {
        return msconnector_transaction_contract_fail(&transaction->contract,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE, 0U);
    }
    msconnector_decision_init(&common);
    common.http_status = decision->status;
    common.disruptive = decision->disruptive;
    common.redirect_url = decision->redirect_url;
    if (decision->disruptive == 0) {
        common.kind = MSCONNECTOR_DECISION_KIND_ALLOW;
    } else if (strcmp(decision->action, "redirect") == 0) {
        common.kind = MSCONNECTOR_DECISION_KIND_REDIRECT;
    } else if (strcmp(decision->action, "deny") == 0) {
        common.kind = MSCONNECTOR_DECISION_KIND_DENY;
    } else if (strcmp(decision->action, "drop") == 0) {
        common.kind = MSCONNECTOR_DECISION_KIND_DROP;
    } else if (strcmp(decision->action, "abort") == 0) {
        common.kind = MSCONNECTOR_DECISION_KIND_CONNECTION_ABORT;
    } else if (decision->disruptive != 0) {
        common.kind = MSCONNECTOR_DECISION_KIND_ERROR;
    } else {
        common.kind = MSCONNECTOR_DECISION_KIND_ALLOW;
    }
    rule_id[0] = '\0';
    if (decision->rule_id > 0) {
        (void)snprintf(rule_id, sizeof(rule_id), "%d", decision->rule_id);
        common.rule_id = rule_id;
    }
    kind = msconnector_transaction_decision_kind_from_engine(&common);
    return msconnector_transaction_contract_record_decision(
        &transaction->contract, kind, common.rule_id, 0U);
}

/* Keep the distinction between a direct HTX phase and a response-companion
 * phase at the one native transaction owner.  In particular, no SPOP caller
 * may accidentally invoke the direct P3/P4 entry point after only receiving a
 * response notification: a real bridge must first hand off and then claim the
 * opaque correlation in the SPOP process. */
static int begin_contract_phase(haproxy_modsecurity_transaction *transaction,
        enum msconnector_phase phase) {
    if (transaction == 0) {
        return MSCONNECTOR_TRANSACTION_TRANSITION_INVALID;
    }
    if ((phase == MSCONNECTOR_TRANSACTION_PHASE_P3 ||
            phase == MSCONNECTOR_TRANSACTION_PHASE_P4) &&
            transaction->response_companion.response_phases_require_companion) {
        if (!transaction->response_companion.response_companion_claimed) {
            (void)msconnector_transaction_contract_fail(&transaction->contract,
                MSCONNECTOR_TRANSACTION_ERROR_CORRELATION_MISSING, 0U);
            return MSCONNECTOR_TRANSACTION_TRANSITION_CORRELATION_MISSING;
        }
        return msconnector_transaction_contract_begin_companion_phase(
            &transaction->contract, phase, 0U);
    }
    return msconnector_transaction_contract_begin_phase(&transaction->contract,
        phase, 0U);
}

static int capture_pending_body_intervention(
        haproxy_modsecurity_transaction *transaction,
        haproxy_modsecurity_decision *decision, int phase,
        int response_append_active, int response_body_eos) {
    haproxy_modsecurity_decision *pending = phase == 2 ?
        &transaction->pending_request_intervention : &transaction->pending_response_intervention;
    int *has_pending = phase == 2 ? &transaction->request_intervention_pending :
        &transaction->response_intervention_pending;
    /* Observe every native append and preserve the first disruptive outcome
     * through later chunks and EOS; an append rc alone never implies Allow. */
    if (capture_intervention(transaction->transaction, phase, decision,
            response_append_active, response_body_eos) != 0) {
        (void)msconnector_transaction_contract_fail(&transaction->contract,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE, 0U);
        return 1;
    }
    if (decision->disruptive && !*has_pending) {
        *pending = *decision;
        *has_pending = 1;
    }
    if (*has_pending) {
        *decision = *pending;
    }
    return 0;
}

static int validate_body_preconditions(
        haproxy_modsecurity_transaction *transaction,
        haproxy_modsecurity_decision *decision,
        const haproxy_modsecurity_body_phase *phase,
        const char *body_processed_message) {
    if (transaction == 0 || transaction->transaction == 0) {
        copy_message(decision->log_message, sizeof(decision->log_message), phase->missing_message);
        return 1;
    }
    if (msconnector_transaction_contract_is_terminal(&transaction->contract)) {
        transaction_failure(transaction, decision, MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE,
            "transaction is terminal");
        return 1;
    }
    if (!*phase->headers_processed) {
        transaction_failure(transaction, decision, MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE,
            phase->headers_required_message);
        return 1;
    }
    if (*phase->body_processed) {
        transaction_failure(transaction, decision, MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE,
            body_processed_message);
        return 1;
    }
    return 0;
}

/* Native message getters are transaction-local and run only while its
 * existing owner executes the P4 call. Never accept a truncated native list. */
static int read_native_rule_messages(const Transaction *native, int64_t *ids,
        size_t *count) {
#ifdef HAPROXY_HAVE_MSC_GET_RULES_MESSAGES_RULE_IDS
    size_t size = msc_get_rules_messages_size(native);
    if (size > HAPROXY_P4_MATCH_CAPACITY ||
            msc_get_rules_messages_rule_ids(native, ids, HAPROXY_P4_MATCH_CAPACITY) != size ||
            msc_get_rules_messages_size(native) != size) {
        return 0;
    }
    for (size_t index = 0U; index < size; ++index) {
        if (ids[index] <= 0) { return 0; }
    }
    *count = size;
    return 1;
#else
    (void)native;
    (void)ids;
    (void)count;
    return 0;
#endif
}

static void begin_native_p4_matches(haproxy_modsecurity_transaction *transaction) {
    if (transaction->response_matches.started) { return; }
    transaction->response_matches.started = 1;
    transaction->response_matches.valid = read_native_rule_messages(transaction->transaction,
        transaction->response_matches.before, &transaction->response_matches.before_count);
}

static void complete_native_p4_matches(haproxy_modsecurity_transaction *transaction) {
    transaction->response_matches.completed = 1;
    transaction->response_matches.body_length =
        (uint64_t)msc_get_response_body_length(transaction->transaction);
    if (transaction->response_matches.body_length > transaction->response_body.bytes_seen ||
            !transaction->response_matches.valid ||
            !read_native_rule_messages(transaction->transaction,
                transaction->response_matches.after, &transaction->response_matches.after_count) ||
            transaction->response_matches.after_count < transaction->response_matches.before_count ||
            memcmp(transaction->response_matches.before, transaction->response_matches.after,
                transaction->response_matches.before_count * sizeof(int64_t)) != 0) {
        transaction->response_matches.valid = 0;
    }
}

static int append_body_chunk(
        haproxy_modsecurity_transaction *transaction,
        const unsigned char *body,
        unsigned int body_len,
        haproxy_modsecurity_decision *decision,
        const haproxy_modsecurity_body_phase *phase) {
    const enum msconnector_phase contract_phase = phase->phase == 2 ?
        MSCONNECTOR_TRANSACTION_PHASE_P2 : MSCONNECTOR_TRANSACTION_PHASE_P4;

    init_decision(decision, phase->phase);
    if (validate_body_preconditions(transaction, decision, phase,
            phase->append_after_eos_message) != 0) {
        return 1;
    }
    if (body_len > 0U && body == 0) {
        transaction_failure(transaction, decision, MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR,
            phase->pointer_required_message);
        return 1;
    }
    /* Request limits retain their size_t contract. Response counters are
     * observations only and saturate without imposing a delivery limit. */
    if (phase->phase == 2 &&
        *phase->body_bytes_seen > (uint64_t)SIZE_MAX - (size_t)body_len) {
        transaction_failure(transaction, decision,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, "body accounting overflow");
        return 1;
    }
    if (transaction->contract.active_phase < 0 &&
            begin_contract_phase(transaction, contract_phase) !=
                MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
            transaction_failure(transaction, decision, MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE,
                "invalid body phase transition");
            return 1;
    }
    if (transaction->contract.active_phase != (int)contract_phase) {
        transaction_failure(transaction, decision, MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE,
            "Common body phase is not active");
        return 1;
    }
    /* Account in the canonical FSM before the native engine sees a chunk.
     * A rejected/late chunk must never leave Common state and native state
     * observing different byte sequences. */
    if (msconnector_transaction_contract_record_body(&transaction->contract,
            phase->phase == 4, (size_t)body_len) !=
            MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        transaction_failure(transaction, decision, MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE,
            "Common body accounting failed");
        return 1;
    }
    if (phase->phase == 2 &&
        *phase->body_bytes_inspected > (uint64_t)SIZE_MAX - (size_t)body_len) {
        transaction_failure(transaction, decision, MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR,
            "body accounting overflow");
        return 1;
    }
    *phase->body_bytes_seen = msconnector_transaction_counter_add(
        *phase->body_bytes_seen, (size_t)body_len);
    if (phase->phase == 4) { begin_native_p4_matches(transaction); }
    if (body_len > 0U && !msconnector_native_body_append_can_continue(
            phase->append_body(transaction->transaction, body, (size_t)body_len))) {
        native_error_decision(decision, phase->append_failed_message);
        (void)msconnector_transaction_contract_fail(&transaction->contract,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE, 0U);
        return 1;
    }
    *phase->body_started = 1;
    *phase->body_bytes_inspected = msconnector_transaction_counter_add(
        *phase->body_bytes_inspected, (size_t)body_len);
    return capture_pending_body_intervention(transaction, decision, phase->phase,
        phase->phase == 4 && body_len > 0U, 0);
}

static int finish_body(
        haproxy_modsecurity_transaction *transaction,
        haproxy_modsecurity_decision *decision,
        const haproxy_modsecurity_body_phase *phase) {
    const enum msconnector_phase contract_phase = phase->phase == 2 ?
        MSCONNECTOR_TRANSACTION_PHASE_P2 : MSCONNECTOR_TRANSACTION_PHASE_P4;

    init_decision(decision, phase->phase);
    if (validate_body_preconditions(transaction, decision, phase,
            phase->finish_once_message) != 0) {
        return 1;
    }
    if (transaction->contract.active_phase < 0 &&
            begin_contract_phase(transaction, contract_phase) !=
                MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
            transaction_failure(transaction, decision, MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE,
                "invalid body phase transition");
            return 1;
    }
    if (transaction->contract.active_phase != (int)contract_phase) {
        transaction_failure(transaction, decision, MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE,
            "Common body phase is not active before EOS");
        return 1;
    }
    if (phase->phase == 4) { begin_native_p4_matches(transaction); }
    if (!msconnector_native_phase_succeeded(phase->finish_body(transaction->transaction))) {
        native_error_decision(decision, phase->finish_failed_message);
        (void)msconnector_transaction_contract_fail(&transaction->contract,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE, 0U);
        return 1;
    }
    if (capture_pending_body_intervention(transaction, decision, phase->phase,
            0, phase->phase == 4) != 0) {
        transaction_failure(transaction, decision,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE,
            "invalid body intervention result");
        return 1;
    }
    if (msconnector_transaction_contract_complete_phase(&transaction->contract,
            contract_phase, 0U) !=
            MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        transaction_failure(transaction, decision, MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE,
            "request/response body phase completion failed");
        return 1;
    }
    *phase->body_processed = 1;
    if (record_contract_decision(transaction, decision) !=
            MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        transaction_failure(transaction, decision, MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE,
            "failed to record Common body decision");
        return 1;
    }
    if (phase->phase == 4) {
        transaction->response_companion.native_response_status = decision->status;
        complete_native_p4_matches(transaction);
    }
    return 0;
}

static haproxy_modsecurity_body_phase request_body_phase(
        haproxy_modsecurity_transaction *transaction) {
    return (haproxy_modsecurity_body_phase){
        2, &transaction->request_headers_processed, &transaction->request_body.processed,
        &transaction->request_body.started, &transaction->request_body.bytes_seen,
        &transaction->request_body.bytes_inspected,
        "missing transaction or request body",
        "request headers must be processed before request body chunks",
        "request body append after end-of-stream",
        "request body pointer is required when length is nonzero", "msc_append_request_body failed",
        "request body may only be finalized once", "msc_process_request_body failed",
        msc_append_request_body, msc_process_request_body
    };
}

static haproxy_modsecurity_body_phase response_body_phase(
        haproxy_modsecurity_transaction *transaction) {
    return (haproxy_modsecurity_body_phase){
        4, &transaction->response_headers_processed, &transaction->response_body.processed,
        &transaction->response_body.started, &transaction->response_body.bytes_seen,
        &transaction->response_body.bytes_inspected,
        "missing transaction or response body",
        "response headers must be processed before response body chunks",
        "response body append after end-of-stream",
        "response body pointer is required when length is nonzero", "msc_append_response_body failed",
        "response body may only be finalized once", "msc_process_response_body failed",
        msc_append_response_body, msc_process_response_body
    };
}

static int load_rules_file(
        RulesSet *rules,
        const char *rules_file,
        haproxy_modsecurity_decision *decision) {
    const char *rules_error = 0;
    int rc;

    if (rules_file != 0 && rules_file[0] != '\0') {
        msconnector_rule_load_stats common_stats;
        msconnector_rule_load_stats_init(&common_stats);
        msconnector_rule_load_stats_add_file(&common_stats, 1U);
        (void)common_stats;
        rc = msc_rules_add_file(rules, rules_file, &rules_error);
        if (rc < 0) {
            copy_message(decision->log_message, sizeof(decision->log_message),
                rules_error != 0 ? rules_error : "failed to load rules file");
            if (rules_error != 0) {
                msc_rules_error_cleanup(rules_error);
            }
            return -1;
        }
    }
    return 0;
}

static int load_rules_text(
        RulesSet *rules,
        const char *rules_text,
        haproxy_modsecurity_decision *decision) {
    const char *rules_error = 0;
    int rc;

    rules_error = 0;
    if (rules_text != 0 && rules_text[0] != '\0') {
        rc = msc_rules_add(rules, rules_text, &rules_error);
        if (rc < 0) {
            copy_message(decision->log_message, sizeof(decision->log_message),
                rules_error != 0 ? rules_error : "failed to load rules text");
            if (rules_error != 0) {
                msc_rules_error_cleanup(rules_error);
            }
            return -1;
        }
    }
    return 0;
}

static int load_rules_dir(
        RulesSet *rules,
        const char *rules_dir,
        haproxy_modsecurity_decision *decision) {
    DIR *dir;
    const struct dirent *entry;
    char **paths = 0;
    size_t count = 0;

    if (rules_dir == 0 || !dir_exists(rules_dir)) {
        return 0;
    }
    dir = opendir(rules_dir);
    if (dir == 0) {
        copy_message(decision->log_message, sizeof(decision->log_message),
            strerror(errno));
        return -1;
    }
    while ((entry = readdir(dir)) != 0) {
        char **next;
        char *path;
        if (entry->d_name[0] == '.' || !has_conf_suffix(entry->d_name)) {
            continue;
        }
        path = join_path(rules_dir, entry->d_name);
        if (path == 0) {
            closedir(dir);
            free_string_list(paths, count);
            copy_message(decision->log_message, sizeof(decision->log_message),
                "failed to allocate rules directory path");
            return -1;
        }
        next = (char **)realloc(paths, sizeof(*paths) * (count + 1U));
        if (next == 0) {
            free(path);
            closedir(dir);
            free_string_list(paths, count);
            copy_message(decision->log_message, sizeof(decision->log_message),
                "failed to allocate rules directory list");
            return -1;
        }
        paths = next;
        paths[count++] = path;
    }
    closedir(dir);
    if (paths != 0) {
        qsort(paths, count, sizeof(*paths), compare_strings);
    }
    for (size_t i = 0; i < count; ++i) {
        if (load_rules_file(rules, paths[i], decision) != 0) {
            free_string_list(paths, count);
            return -1;
        }
    }
    free_string_list(paths, count);
    return 0;
}

static int load_crs_rules(
        RulesSet *rules,
        const char *crs_root,
        haproxy_modsecurity_decision *decision,
        int *loaded) {
    char *crs_setup;
    char *crs_setup_example;
    char *crs_rules;
    const char *setup_file = 0;
    int rc = 0;

    if (!dir_exists(crs_root)) {
        return 0;
    }
    crs_setup = join_path(crs_root, "crs-setup.conf");
    crs_setup_example = join_path(crs_root, "crs-setup.conf.example");
    crs_rules = join_path(crs_root, "rules");
    if (crs_setup != 0 && file_exists(crs_setup)) {
        setup_file = crs_setup;
    } else if (crs_setup_example != 0 && file_exists(crs_setup_example)) {
        setup_file = crs_setup_example;
    }
    if (setup_file != 0 && load_rules_file(rules, setup_file, decision) != 0) {
        rc = -1;
    } else if (setup_file != 0) {
        *loaded = 1;
    }
    if (rc == 0 && crs_rules != 0 && load_rules_dir(rules, crs_rules, decision) != 0) {
        rc = -1;
    }
    if (rc == 0 && crs_rules != 0 && dir_exists(crs_rules)) {
        *loaded = 1;
    }
    free(crs_setup);
    free(crs_setup_example);
    free(crs_rules);
    return rc;
}

static int load_configured_rules(
        RulesSet *rules,
        const haproxy_modsecurity_engine_config *config,
        const char *rules_text,
        haproxy_modsecurity_decision *decision) {
    int loaded = 0;

    if (config != 0 && file_exists(config->modsecurity_conf)) {
        if (load_rules_file(rules, config->modsecurity_conf, decision) != 0) {
            return -1;
        }
        loaded = 1;
    }
    if (config != 0 && load_crs_rules(rules, config->crs_root, decision, &loaded) != 0) {
        return -1;
    }
    if (config != 0 && dir_exists(config->rules_dir)) {
        if (load_rules_dir(rules, config->rules_dir, decision) != 0) {
            return -1;
        }
        loaded = 1;
    }
    if (config != 0 && config->rules_file != 0 && config->rules_file[0] != '\0') {
        if (load_rules_file(rules, config->rules_file, decision) != 0) {
            return -1;
        }
        loaded = 1;
    }
    if (rules_text != 0 && rules_text[0] != '\0') {
        if (load_rules_text(rules, rules_text, decision) != 0) {
            return -1;
        }
        loaded = 1;
    }
    if (!loaded) {
        copy_message(decision->log_message, sizeof(decision->log_message),
            "no ModSecurity rules or configuration loaded");
        return -1;
    }
    return 0;
}

static const char *request_text_or_default(const char *value, const char *fallback) {
    return value != 0 && value[0] != '\0' ? value : fallback;
}

static int load_request_rules(
        RulesSet *rules,
        const haproxy_modsecurity_request *request,
        const char *rules_text,
        haproxy_modsecurity_decision *decision) {
    haproxy_modsecurity_engine_config config;

    memset(&config, 0, sizeof(config));
    config.rules_file = request->rules_file;
    return load_configured_rules(rules, &config, rules_text, decision);
}

static Transaction *create_request_transaction_with_id(
        ModSecurity *modsec,
        RulesSet *rules,
        const char *request_id) {
    if (request_id != 0 && request_id[0] != '\0') {
        return msc_new_transaction_with_id(modsec, rules, request_id, 0);
    }
    return msc_new_transaction(modsec, rules, 0);
}

static Transaction *create_request_transaction(
        ModSecurity *modsec,
        RulesSet *rules,
        const haproxy_modsecurity_request *request) {
    return create_request_transaction_with_id(modsec, rules,
        request == 0 ? 0 : request->request_id);
}

static int process_request_connection(
        Transaction *transaction,
        const haproxy_modsecurity_request *request,
        haproxy_modsecurity_decision *decision) {
    if (request == 0 || request->client_ip == 0 || request->client_ip[0] == '\0' ||
            request->server_ip == 0 || request->server_ip[0] == '\0') {
        copy_message(decision->log_message, sizeof(decision->log_message),
            "missing client or server endpoint");
        return -1;
    }
    if (request->client_port < 0 || request->client_port > 65535 ||
            request->server_port < 0 || request->server_port > 65535) {
        copy_message(decision->log_message, sizeof(decision->log_message),
            "client or server endpoint port is outside the valid range");
        return -1;
    }

    if (msc_process_connection(transaction, request->client_ip, request->client_port,
            request->server_ip, request->server_port) != 1) {
        native_error_decision(decision, "msc_process_connection failed");
        return -1;
    }
    return 0;
}

static int process_request_headers(
        Transaction *transaction,
        const haproxy_modsecurity_request *request,
        haproxy_modsecurity_decision *decision) {
    for (unsigned int i = 0; i < request->header_count; ++i) {
        const char *name = request->headers[i].name;
        const char *value = request->headers[i].value;

        if (name == 0 || name[0] == '\0') {
            continue;
        }
        if (value == 0) {
            value = "";
        }
        if (msc_add_request_header(transaction, (const unsigned char *)name,
                (const unsigned char *)value) != 1) {
            native_error_decision(decision, "msc_add_request_header failed");
            return -1;
        }
    }
    if (!msconnector_native_phase_succeeded(msc_process_request_headers(transaction))) {
        native_error_decision(decision, "msc_process_request_headers failed");
        return -1;
    }
    return 0;
}

static int process_request_body(
        Transaction *transaction,
        const haproxy_modsecurity_request *request,
        haproxy_modsecurity_decision *decision) {
    haproxy_modsecurity_decision pending;
    int has_pending;

    if (request == 0 || (request->body_len > 0U && request->body == 0)) {
        native_error_decision(decision, "invalid request body pointer");
        return -1;
    }
    if (request->body != 0 && request->body_len > 0 &&
            !msconnector_native_body_append_can_continue(
                msc_append_request_body(transaction, request->body,
                    (size_t)request->body_len))) {
        native_error_decision(decision, "msc_append_request_body failed");
        return -1;
    }
    if (capture_intervention(transaction, 2, decision, 0, 0) != 0) {
        return -1;
    }
    pending = *decision;
    has_pending = decision->disruptive;
    if (!msconnector_native_phase_succeeded(msc_process_request_body(transaction))) {
        native_error_decision(decision, "msc_process_request_body failed");
        return -1;
    }
    if (capture_intervention(transaction, 2, decision, 0, 0) != 0) {
        return -1;
    }
    if (has_pending) {
        *decision = pending;
    }
    return 0;
}

static int validate_common_mapped_request(
        const haproxy_modsecurity_engine *engine,
        const haproxy_modsecurity_request *request,
        haproxy_modsecurity_decision *decision);

/* The one-shot evaluator owns these resources in dependency order. Release
 * only initialized resources, with the transaction before rules and engine. */
static void cleanup_evaluation_resources(Transaction *transaction,
        RulesSet *rules, ModSecurity *modsec) {
    if (transaction != 0) {
        msc_transaction_cleanup(transaction);
    }
    if (rules != 0) {
        msc_rules_cleanup(rules);
    }
    if (modsec != 0) {
        msc_cleanup(modsec);
    }
}

static int evaluate_request_phases(Transaction *transaction,
        const haproxy_modsecurity_request *request,
        const char *safe_uri, const char *safe_method,
        haproxy_modsecurity_decision *decision) {
    if (process_request_connection(transaction, request, decision) != 0) {
        return 1;
    }
    if (msc_process_uri(transaction, safe_uri, safe_method, request->http_version) != 1) {
        native_error_decision(decision, "msc_process_uri failed");
        return 1;
    }
    if (process_request_headers(transaction, request, decision) != 0 ||
            capture_intervention(transaction, 1, decision, 0, 0) != 0) {
        return 1;
    }
    if (decision->disruptive != 0) {
        return 0;
    }
    if (process_request_body(transaction, request, decision) != 0) {
        return 1;
    }
    /* process_request_body owns append capture and preserves native Reject
     * through EOS; another collection here would overwrite that decision. */
    return 0;
}

static int finish_evaluation_logging(Transaction *transaction,
        haproxy_modsecurity_decision *decision) {
    if (!msconnector_native_phase_succeeded(msc_process_logging(transaction))) {
        decision->phase = 5;
        native_error_decision(decision, "msc_process_logging failed");
        return 1;
    }
    return 0;
}

static int eval_request_internal(
        const haproxy_modsecurity_request *request,
        const char *rules_text,
        haproxy_modsecurity_decision *decision) {
    ModSecurity *modsec = 0;
    RulesSet *rules = 0;
    Transaction *transaction = 0;
    int rc = 1;
    const char *safe_method;
    const char *safe_uri;

    if (decision == 0 || request == 0) {
        return 1;
    }
    init_decision(decision, 0);
    safe_method = request_text_or_default(request->method, "GET");
    safe_uri = request_text_or_default(request->uri, "/");
    if (!validate_common_mapped_request(0, request, decision)) {
        return 1;
    }

    modsec = msc_init();
    if (modsec == 0) {
        native_error_decision(decision, "msc_init returned null");
        decision->error_class = MSCONNECTOR_TRANSACTION_ERROR_ENGINE_UNAVAILABLE;
        goto cleanup;
    }
    msc_set_connector_info(modsec,
        "HAProxy SPOA live YAML runtime binding");

    rules = msc_create_rules_set();
    if (rules == 0) {
        native_error_decision(decision, "msc_create_rules_set returned null");
        decision->error_class = MSCONNECTOR_TRANSACTION_ERROR_ENGINE_UNAVAILABLE;
        goto cleanup;
    }
    if (load_request_rules(rules, request, rules_text, decision) != 0) {
        goto cleanup;
    }
    transaction = create_request_transaction(modsec, rules, request);
    if (transaction == 0) {
        native_error_decision(decision, "msc_new_transaction returned null");
        decision->error_class = MSCONNECTOR_TRANSACTION_ERROR_ENGINE_UNAVAILABLE;
        goto cleanup;
    }
    if (evaluate_request_phases(transaction, request, safe_uri, safe_method, decision) != 0 ||
            finish_evaluation_logging(transaction, decision) != 0) {
        goto cleanup;
    }
    rc = 0;

cleanup:
    cleanup_evaluation_resources(transaction, rules, modsec);
    return rc;
}

int haproxy_modsecurity_engine_create(
        const haproxy_modsecurity_engine_config *config,
        haproxy_modsecurity_engine **engine,
        haproxy_modsecurity_decision *decision) {
    haproxy_modsecurity_engine *created;

    if (engine == 0) {
        return 1;
    }
    *engine = 0;
    init_decision(decision, 0);
    created = (haproxy_modsecurity_engine *)calloc(1U, sizeof(*created));
    if (created == 0) {
        copy_message(decision->log_message, sizeof(decision->log_message),
            "failed to allocate ModSecurity engine");
        return 1;
    }
    if (haproxy_common_sdk_probe_semantics() != 0) {
        copy_message(decision->log_message, sizeof(decision->log_message),
            "Common SDK directive/parser semantics unavailable");
        free(created);
        return 1;
    }
    msconnector_config_init(&created->common_config);
    msconnector_config_apply_defaults(&created->common_config);
    if (config != 0) {
        char config_error[256];
        config_error[0] = '\0';
        if (msconnector_config_merge(&created->common_config, &created->common_config,
                &config->common_config) != 1 ||
                msconnector_config_validate(&created->common_config, config_error,
                    sizeof(config_error)) != 1) {
            copy_message(decision->log_message, sizeof(decision->log_message),
                config_error[0] != '\0' ? config_error : "Common config validation failed");
            haproxy_modsecurity_engine_destroy(created);
            return 1;
        }
    }
    created->modsec = msc_init();
    if (created->modsec == 0) {
        native_error_decision(decision, "msc_init returned null");
        decision->error_class = MSCONNECTOR_TRANSACTION_ERROR_ENGINE_UNAVAILABLE;
        haproxy_modsecurity_engine_destroy(created);
        return 1;
    }
    msc_set_connector_info(created->modsec,
        config != 0 && config->connector_info != 0 && config->connector_info[0] != '\0' ?
            config->connector_info : "HAProxy ModSecurity SPOA production agent");
    created->rules = msc_create_rules_set();
    if (created->rules == 0) {
        native_error_decision(decision, "msc_create_rules_set returned null");
        decision->error_class = MSCONNECTOR_TRANSACTION_ERROR_ENGINE_UNAVAILABLE;
        haproxy_modsecurity_engine_destroy(created);
        return 1;
    }
    if (load_configured_rules(created->rules, config, 0, decision) != 0) {
        haproxy_modsecurity_engine_destroy(created);
        return 1;
    }
    *engine = created;
    return 0;
}

void haproxy_modsecurity_engine_destroy(haproxy_modsecurity_engine *engine) {
    if (engine == 0) {
        return;
    }
    if (engine->rules != 0) {
        msc_rules_cleanup(engine->rules);
    }
    if (engine->modsec != 0) {
        msc_cleanup(engine->modsec);
    }
    free(engine);
}

static void transaction_cleanup(haproxy_modsecurity_transaction *transaction, int process_logging) {
    if (transaction == 0) {
        return;
    }
    if (transaction->transaction != 0) {
        if (process_logging && !transaction->logging_done) {
            /* Normal finish checks logging before freeing the decision state.
             * This fallback is only used by an explicitly owned cleanup. */
            if (!msconnector_native_phase_succeeded(msc_process_logging(transaction->transaction))) {
                transaction_failure(transaction, NULL,
                    MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE,
                    "msc_process_logging failed");
            }
            transaction->logging_done = 1;
        }
        msc_transaction_cleanup(transaction->transaction);
    }
    if (transaction->contract_initialized) {
        (void)msconnector_transaction_contract_cleanup(&transaction->contract, 0U);
        transaction->contract_initialized = 0;
    }
    free(transaction);
}

static int validate_common_mapped_request(
        const haproxy_modsecurity_engine *engine,
        const haproxy_modsecurity_request *request,
        haproxy_modsecurity_decision *decision) {
    haproxy_modsecurity_mapped_request mapped_request;
    msconnector_request_mapper_contract contract;
    char mapper_error[256];

    haproxy_modsecurity_mapped_request_init(&mapped_request);
    mapper_error[0] = '\0';
    msconnector_request_mapper_contract_init(&contract);
    contract.max_header_count = MSCONNECTOR_MAX_HEADER_COUNT;
    if ((request->body_len > 0U && request->body == 0) ||
            haproxy_modsecurity_map_owned_request(request, &contract, &mapped_request,
            mapper_error, sizeof(mapper_error)) != 1) {
        if (request->body_len > 0U && request->body == 0) {
            copy_message(mapper_error, sizeof(mapper_error),
                "request body pointer is required when length is nonzero");
        }
        copy_message(decision->log_message, sizeof(decision->log_message),
            mapper_error[0] != '\0' ? mapper_error :
            "common request mapper validation failed");
        decision->disruptive = 1;
        decision->status = engine != 0 && engine->common_config.default_error_status > 0 ?
            engine->common_config.default_error_status : 500;
        decision->error_class = MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR;
        copy_message(decision->action, sizeof(decision->action), "deny");
        haproxy_modsecurity_mapped_request_cleanup(&mapped_request);
        return 0;
    }
    haproxy_modsecurity_mapped_request_cleanup(&mapped_request);
    return 1;
}

static int begin_transaction_protocol(
        haproxy_modsecurity_transaction *transaction,
        const haproxy_modsecurity_request *request,
        haproxy_modsecurity_decision *decision) {
    const char *safe_method = request_text_or_default(request->method, "GET");
    const char *safe_uri = request_text_or_default(request->uri, "/");

    decision->phase = 1;

    if (process_request_connection(transaction->transaction, request, decision) != 0) {
        transaction_failure(transaction, decision, decision->error_class != 0 ?
            decision->error_class : MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR,
            "request connection failed");
        return -1;
    }
    if (msc_process_uri(transaction->transaction, safe_uri, safe_method, request->http_version) != 1) {
        transaction_failure(transaction, decision,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE, "msc_process_uri failed");
        return -1;
    }
    if (msconnector_transaction_contract_begin_phase(&transaction->contract,
            MSCONNECTOR_TRANSACTION_PHASE_P1, 0U) !=
            MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        transaction_failure(transaction, decision, MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE,
            "failed to begin Common P1");
        return -1;
    }
    if (process_request_headers(transaction->transaction, request, decision) != 0) {
        transaction_failure(transaction, decision,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE, "request headers failed");
        return -1;
    }
    if (capture_intervention(transaction->transaction, 1, decision, 0, 0) != 0) {
        transaction_failure(transaction, decision,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE,
            "invalid request intervention result");
        return -1;
    }
    if (msconnector_transaction_contract_record_request_metadata(
            &transaction->contract, safe_method, safe_uri, 0,
            request->header_count, 0U) !=
            MSCONNECTOR_TRANSACTION_TRANSITION_OK ||
        msconnector_transaction_contract_complete_phase(&transaction->contract,
            MSCONNECTOR_TRANSACTION_PHASE_P1, 0U) !=
            MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        transaction_failure(transaction, decision, MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE,
            "failed to complete Common P1");
        return -1;
    }
    transaction->request_headers_processed = 1;
    if (record_contract_decision(transaction, decision) !=
            MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        transaction_failure(transaction, decision, MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE,
            "failed to record Common P1 decision");
        return -1;
    }
    return 0;
}

static int profile_has_haproxy_phase_routes(
        const msconnector_transaction_profile *profile) {
    msconnector_transaction_phase_route response_route;

    if (profile == 0) {
        return 0;
    }
    switch (profile->profile_id) {
    case MSCONNECTOR_PROFILE_HAPROXY_HTX:
        response_route = MSCONNECTOR_TRANSACTION_PHASE_ROUTE_DIRECT;
        break;
    case MSCONNECTOR_PROFILE_HAPROXY_SPOE_SPOP:
        response_route = MSCONNECTOR_TRANSACTION_PHASE_ROUTE_COMPANION_REQUIRED;
        break;
    default:
        return 0;
    }
    return msconnector_transaction_profile_phase_route(profile,
               MSCONNECTOR_PHASE_REQUEST_HEADERS) ==
               MSCONNECTOR_TRANSACTION_PHASE_ROUTE_DIRECT &&
           msconnector_transaction_profile_phase_route(profile,
               MSCONNECTOR_PHASE_REQUEST_BODY) ==
               MSCONNECTOR_TRANSACTION_PHASE_ROUTE_DIRECT &&
           msconnector_transaction_profile_phase_route(profile,
               MSCONNECTOR_PHASE_RESPONSE_HEADERS) == response_route &&
           msconnector_transaction_profile_phase_route(profile,
               MSCONNECTOR_PHASE_RESPONSE_BODY) == response_route;
}

static int begin_request_with_scope(
        haproxy_modsecurity_engine *engine,
        const haproxy_modsecurity_request *request,
        const char *profile_id,
        int request_authorization_only,
        haproxy_modsecurity_decision *decision,
        haproxy_modsecurity_transaction **transaction) {
    haproxy_modsecurity_transaction *created;
    const msconnector_transaction_profile *profile;
    msconnector_transaction_profile authorization_profile;
    char canonical_request_id[MSCONNECTOR_MAX_TRANSACTION_ID_LENGTH] = {0};
    int has_request_id;

    if (transaction != 0) {
        *transaction = 0;
    }
    init_decision(decision, 0);
    if (engine == 0 || request == 0 || transaction == 0 || profile_id == 0) {
        copy_message(decision->log_message, sizeof(decision->log_message),
            "missing engine, request, profile, or transaction output");
        return 1;
    }
    profile = msconnector_profile_registry_find(profile_id);
    if (!profile_has_haproxy_phase_routes(profile)) {
        copy_message(decision->log_message, sizeof(decision->log_message),
            "HAProxy transaction profile does not define the required direct P1/P2 and owned P3/P4 routes");
        return 1;
    }
    if (request_authorization_only) {
        if (profile->profile_id != MSCONNECTOR_PROFILE_HAPROXY_SPOE_SPOP) {
            copy_message(decision->log_message, sizeof(decision->log_message),
                "request authorization requires the SPOP profile");
            return 1;
        }
        authorization_profile = *profile;
        authorization_profile.companion_phase_mask = 0U;
        profile = &authorization_profile;
    }
    if (!validate_common_mapped_request(engine, request, decision)) {
        return 1;
    }
    has_request_id = request->request_id != 0 && request->request_id[0] != '\0';
    if (has_request_id && !copy_valid_haproxy_transaction_id(canonical_request_id,
            sizeof(canonical_request_id), request->request_id)) {
        init_decision(decision, 1);
        decision->disruptive = 1;
        decision->status = engine->common_config.default_error_status > 0 ?
            engine->common_config.default_error_status : 500;
        copy_message(decision->action, sizeof(decision->action), "deny");
        copy_message(decision->log_message, sizeof(decision->log_message),
            "invalid HAProxy transaction id");
        return 1;
    }
    created = (haproxy_modsecurity_transaction *)calloc(1U, sizeof(*created));
    if (created == 0) {
        copy_message(decision->log_message, sizeof(decision->log_message),
            "failed to allocate ModSecurity transaction");
        return 1;
    }
    created->engine = engine;
    if (has_request_id) {
        memcpy(created->request_id, canonical_request_id,
            sizeof(canonical_request_id));
    } else {
        (void)snprintf(created->request_id, sizeof(created->request_id),
            "haproxy-%p", (void *)created);
    }
    if (msconnector_transaction_contract_init(&created->contract,
            profile, created->request_id, profile->connector_id, profile->host_adapter_id,
            MSCONNECTOR_TRANSACTION_MODE_STRICT, 0U) !=
            MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        copy_message(decision->log_message, sizeof(decision->log_message),
            "failed to initialize Common transaction contract");
        transaction_cleanup(created, 0);
        return 1;
    }
    created->contract_initialized = 1;
    created->request_authorization_only = request_authorization_only;
    created->response_companion.response_phases_require_companion =
        !request_authorization_only &&
        profile->profile_id == MSCONNECTOR_PROFILE_HAPROXY_SPOE_SPOP;
    created->transaction = create_request_transaction_with_id(engine->modsec,
        engine->rules, created->request_id);
    if (created->transaction == 0) {
        transaction_failure(created, decision, MSCONNECTOR_TRANSACTION_ERROR_ENGINE_UNAVAILABLE,
            "msc_new_transaction returned null");
        transaction_cleanup(created, 0);
        return 1;
    }
    if (begin_transaction_protocol(created, request, decision) != 0) {
        transaction_cleanup(created, 0);
        return 1;
    }
    *transaction = created;
    return 0;
}

int haproxy_modsecurity_transaction_begin_request_with_profile(
        haproxy_modsecurity_engine *engine,
        const haproxy_modsecurity_request *request,
        const char *profile_id,
        haproxy_modsecurity_decision *decision,
        haproxy_modsecurity_transaction **transaction) {
    return begin_request_with_scope(engine, request, profile_id, 0, decision,
        transaction);
}

int haproxy_modsecurity_transaction_begin_request(
        haproxy_modsecurity_engine *engine,
        const haproxy_modsecurity_request *request,
        haproxy_modsecurity_decision *decision,
        haproxy_modsecurity_transaction **transaction) {
    return haproxy_modsecurity_transaction_begin_request_with_profile(engine,
        request, "haproxy-spoe-spop", decision, transaction);
}

int haproxy_modsecurity_transaction_append_request_body_chunk(
        haproxy_modsecurity_transaction *transaction,
        const unsigned char *body,
        unsigned int body_len,
        haproxy_modsecurity_decision *decision) {
    if (transaction == 0) {
        init_decision(decision, 2);
        copy_message(decision->log_message, sizeof(decision->log_message),
            "missing transaction or request body");
        return 1;
    }
    const haproxy_modsecurity_body_phase phase = request_body_phase(transaction);
    return append_body_chunk(transaction, body, body_len, decision, &phase);
}

int haproxy_modsecurity_transaction_finish_request_body(
        haproxy_modsecurity_transaction *transaction,
        haproxy_modsecurity_decision *decision) {
    if (transaction == 0) {
        init_decision(decision, 2);
        copy_message(decision->log_message, sizeof(decision->log_message),
            "missing transaction or request body");
        return 1;
    }
    haproxy_modsecurity_body_phase phase = request_body_phase(transaction);
    phase.headers_required_message = "request headers must be processed before request body finalization";
    return finish_body(transaction, decision, &phase);
}

static int begin_atomic_request(
        haproxy_modsecurity_engine *engine,
        const haproxy_modsecurity_request *request,
        int request_authorization_only,
        haproxy_modsecurity_decision *decision,
        haproxy_modsecurity_transaction **transaction) {
    haproxy_modsecurity_transaction *created = 0;
    int rc;

    if (transaction == 0) {
        init_decision(decision, 0);
        copy_message(decision->log_message, sizeof(decision->log_message),
            "missing transaction output");
        return 1;
    }
    *transaction = 0;
    rc = begin_request_with_scope(engine, request, "haproxy-spoe-spop",
        request_authorization_only, decision, transaction);
    created = *transaction;
    if (rc != 0 || created == 0 || decision->disruptive != 0) {
        return rc;
    }
    if (request != 0 && request->body != 0 && request->body_len > 0U &&
            haproxy_modsecurity_transaction_append_request_body_chunk(created,
                request->body, request->body_len, decision) != 0) {
        return 1;
    }
    return haproxy_modsecurity_transaction_finish_request_body(created, decision);
}

int haproxy_modsecurity_transaction_begin(
        haproxy_modsecurity_engine *engine,
        const haproxy_modsecurity_request *request,
        haproxy_modsecurity_decision *decision,
        haproxy_modsecurity_transaction **transaction) {
    return begin_atomic_request(engine, request, 0, decision, transaction);
}

int haproxy_modsecurity_transaction_begin_request_authorization(
        haproxy_modsecurity_engine *engine,
        const haproxy_modsecurity_request *request,
        haproxy_modsecurity_decision *decision,
        haproxy_modsecurity_transaction **transaction) {
    return begin_atomic_request(engine, request, 1, decision, transaction);
}

int haproxy_modsecurity_transaction_handoff_response_companion(
        haproxy_modsecurity_transaction *transaction) {
    if (transaction == 0 || !transaction->contract_initialized ||
            !transaction->response_companion.response_phases_require_companion ||
            transaction->response_companion.response_companion_handed_off) {
        return 1;
    }
    if (msconnector_transaction_contract_handoff_response_companion(
            &transaction->contract, 0U) != MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        return 1;
    }
    transaction->response_companion.response_companion_handed_off = 1;
    return 0;
}

int haproxy_modsecurity_transaction_claim_response_companion(
        haproxy_modsecurity_transaction *transaction) {
    if (transaction == 0 || !transaction->contract_initialized ||
            !transaction->response_companion.response_phases_require_companion ||
            !transaction->response_companion.response_companion_handed_off ||
            transaction->response_companion.response_companion_claimed) {
        return 1;
    }
    if (msconnector_transaction_contract_claim_response_companion(
            &transaction->contract, 0U) != MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        return 1;
    }
    transaction->response_companion.response_companion_claimed = 1;
    return 0;
}

msconnector_transaction_error_class haproxy_modsecurity_transaction_error_class(
        const haproxy_modsecurity_transaction *transaction) {
    return transaction != NULL && transaction->contract_initialized ?
        transaction->contract.error_class : MSCONNECTOR_TRANSACTION_ERROR_NONE;
}

int haproxy_modsecurity_transaction_set_response_commit_state(
        haproxy_modsecurity_transaction *transaction,
        int headers_sent, int body_started) {
    if (transaction == 0 || !transaction->contract_initialized ||
            (transaction->response_companion.response_phases_require_companion &&
                !transaction->response_companion.response_companion_claimed) ||
            headers_sent < 0 || headers_sent > 1 || body_started < 0 || body_started > 1 ||
            (headers_sent == 0 && body_started != 0)) {
        return 1;
    }
    if (msconnector_transaction_contract_set_response_committed(
            &transaction->contract, headers_sent != 0) !=
            MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        return 1;
    }
    return 0;
}

int haproxy_modsecurity_transaction_record_response_companion_outcome(
        haproxy_modsecurity_transaction *transaction,
        msconnector_decision_action actual_action,
        const char *transport_result,
        int visible_http_status, int connection_aborted) {
    size_t transport_len;
    if (transaction == 0 || !transaction->contract_initialized ||
            !transaction->response_companion.response_companion_claimed ||
            transaction->response_companion.outcome_recorded ||
            (msconnector_transaction_contract_is_terminal(&transaction->contract) &&
                ((transaction->contract.status != MSCONNECTOR_TRANSACTION_STATUS_TERMINAL &&
                  transaction->contract.status != MSCONNECTOR_TRANSACTION_STATUS_COMPLETED) ||
                 (transaction->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE &&
                  transaction->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT))) ||
            actual_action < MSCONNECTOR_DECISION_ACTION_ALLOW ||
            actual_action > MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION ||
            transport_result == 0 || transport_result[0] == '\0' ||
            strcmp(transport_result, "not_observable") == 0 ||
            visible_http_status < 0 || visible_http_status > 999 ||
            connection_aborted < 0 || connection_aborted > 1) {
        return 1;
    }
    transport_len = 0U;
    while (transport_len < sizeof(transaction->response_companion.response_companion_transport_result) &&
            transport_result[transport_len] != '\0') {
        ++transport_len;
    }
    if (transport_len >= sizeof(transaction->response_companion.response_companion_transport_result)) {
        return 1;
    }
    transaction->response_companion.outcome_recorded = 1;
    transaction->response_companion.response_companion_action = actual_action;
    memcpy(transaction->response_companion.response_companion_transport_result, transport_result,
        transport_len + 1U);
    transaction->response_companion.response_companion_visible_status = visible_http_status;
    transaction->response_companion.response_companion_connection_aborted = connection_aborted;
    /* A native blocking decision (including native body-limit Reject) can
     * already be terminal without a technical error;
     * the host must still acknowledge its observed response before RELEASE.
     * OUTCOME describes the host's observed action. It must not be fed back
     * as a second engine decision; the Common contract's engine decision was
     * already recorded during P1/P2/P3/P4 evaluation. */
    return 0;
}

int haproxy_modsecurity_transaction_request_body_event(
        const haproxy_modsecurity_transaction *transaction, msconnector_event *event,
        msconnector_error *error) {
    const char *integration_mode;
    uint64_t native_body_length;
    if (event != NULL) { msconnector_event_init(event); }
    if (transaction == NULL || event == NULL || transaction->transaction == NULL ||
            !transaction->contract_initialized || !transaction->request_body.processed ||
            transaction->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE ||
            transaction->contract.last_completed_phase != MSCONNECTOR_PHASE_REQUEST_BODY ||
            transaction->contract.active_phase >= 0 ||
            transaction->contract.completed_phase_mask !=
                (MSCONNECTOR_TRANSACTION_PHASE_MASK_P1 | MSCONNECTOR_TRANSACTION_PHASE_MASK_P2) ||
            transaction->contract.status != MSCONNECTOR_TRANSACTION_STATUS_WAITING_FOR_NEXT_PHASE ||
            transaction->contract.engine_decision != MSCONNECTOR_TRANSACTION_DECISION_ALLOW ||
            transaction->contract.cleanup_started || transaction->contract.cleanup_complete ||
            transaction->response_companion.response_companion_handed_off) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_PHASE_SEQUENCE,
            "request event requires its healthy completed native P2 before handoff", "haproxy");
        return 0;
    }
    /* ProcessPartial can accept an append call while retaining only a
     * prefix. The native P2 buffer length, read after successful processing,
     * is the inspection observation; supplied host bytes are not proof that
     * the Engine retained or inspected all of them. A failed native stream
     * position is returned as an out-of-range size and is rejected here. */
    native_body_length = (uint64_t)msc_get_request_body_length(transaction->transaction);
    if (native_body_length > transaction->request_body.bytes_seen ||
            native_body_length > transaction->request_body.bytes_inspected) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_INTERNAL,
            "native request body length exceeds observed input", "haproxy");
        return 0;
    }
    switch (transaction->contract.profile_id) {
    case MSCONNECTOR_PROFILE_HAPROXY_HTX: integration_mode = "native-htx"; break;
    case MSCONNECTOR_PROFILE_HAPROXY_SPOE_SPOP: integration_mode = "spoe-spop-agent"; break;
    default:
        msconnector_error_set(error, MSCONNECTOR_ERROR_PHASE_SEQUENCE,
            "request event requires a native HAProxy owner", "haproxy");
        return 0;
    }
    event->meta.connector = "haproxy";
    event->meta.integration_mode = integration_mode;
    event->meta.transaction_id = transaction->request_id;
    event->meta.message_id = "MSCONN_EVENT_TRANSACTION_PHASE";
    event->meta.event = "phase_complete";
    event->decision.phase = MSCONNECTOR_PHASE_REQUEST_BODY;
    event->decision.status = MSCONNECTOR_STATUS_OK;
    event->decision.action = "allow";
    event->decision.requested_action = "allow";
    event->decision.reason = native_body_length < transaction->request_body.bytes_seen ?
        "native_request_body_partial" : "native_request_body_complete";
    event->flags.eos_seen = 1;
    event->flags.body_truncated = native_body_length < transaction->request_body.bytes_seen;
    event->body.bytes_seen = transaction->request_body.bytes_seen;
    event->body.bytes_inspected = native_body_length;
    return 1;
}

int haproxy_modsecurity_transaction_begin_p4_match_events(
        haproxy_modsecurity_transaction *transaction, msconnector_error *error) {
    if (transaction == NULL || !transaction->contract_initialized ||
            !transaction->response_body.processed ||
            transaction->contract.last_completed_phase != MSCONNECTOR_PHASE_RESPONSE_BODY ||
            transaction->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE ||
            transaction->contract.engine_decision != MSCONNECTOR_TRANSACTION_DECISION_ALLOW ||
            transaction->contract.cleanup_started || transaction->contract.cleanup_complete) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_PHASE_SEQUENCE,
            "P4 match emission requires its completed native Allow", "haproxy");
        return 0;
    }
    if (transaction->response_matches.emission_started) { return 2; }
    transaction->response_matches.emission_started = 1;
    return 1;
}

/* Match observations describe a completed native Allow. The acknowledged
 * host action is independent: an abort must never be rendered as healthy
 * Allow merely because a benign native rule matched. */
static void prepare_native_p4_observation(
        const haproxy_modsecurity_transaction *transaction,
        const char *mode, msconnector_event *event) {
    event->meta.connector = "haproxy";
    event->meta.integration_mode = mode;
    event->meta.transaction_id = transaction->request_id;
    event->decision.phase = MSCONNECTOR_PHASE_RESPONSE_BODY;
    event->decision.status = MSCONNECTOR_STATUS_OK;
    event->decision.action = "allow";
    event->decision.requested_action = "allow";
    event->http.original_http_status = transaction->contract.response_status;
    event->http.transport_result = "not_observable";
    event->flags.response_committed = transaction->contract.response_committed;
    event->flags.headers_sent = transaction->contract.response_committed;
    event->flags.response_started = transaction->contract.response_committed;
    event->flags.body_started = transaction->response_body.started;
    event->flags.eos_seen = 1;
    event->body.bytes_seen = transaction->response_body.bytes_seen;
    event->body.content_type = transaction->contract.response_content_type;
    if (transaction->contract.profile_id == MSCONNECTOR_PROFILE_HAPROXY_SPOE_SPOP &&
            transaction->response_companion.outcome_recorded) {
        msconnector_decision_action actual =
            transaction->response_companion.response_companion_action;
        event->decision.actual_action = msconnector_decision_action_name(actual);
        event->decision.action = event->decision.actual_action;
        event->decision.status = msconnector_decision_action_is_disruptive(actual) ||
            transaction->response_companion.response_companion_connection_aborted ?
            MSCONNECTOR_STATUS_BLOCKED : MSCONNECTOR_STATUS_OK;
        event->http.visible_http_status =
            transaction->response_companion.response_companion_visible_status;
        event->http.transport_result =
            transaction->response_companion.response_companion_transport_result;
        event->flags.connection_aborted =
            transaction->response_companion.response_companion_connection_aborted;
        /* MRC1 derives these tokens from the acknowledged host action.
         * Preserve an incompatible or unknown observation, but never label
         * it as a healthy Allow or invent an abort to explain it. */
        const char *expected_transport = event->flags.connection_aborted ?
            "connection_aborted" : actual == MSCONNECTOR_DECISION_ACTION_LOG_ONLY ?
            "log_only" : "http_status";
        if (strcmp(event->http.transport_result, expected_transport) != 0 ||
                (actual == MSCONNECTOR_DECISION_ACTION_ALLOW &&
                 event->http.visible_http_status != event->http.original_http_status)) {
            event->decision.status = MSCONNECTOR_STATUS_UNSUPPORTED;
        }
    }
}

haproxy_modsecurity_p4_event_result haproxy_modsecurity_transaction_p4_match_event(
        haproxy_modsecurity_transaction *transaction, size_t index,
        msconnector_event *event, char *rule_id, size_t rule_id_size,
        msconnector_error *error) {
    const char *mode;
    int rendered;
    size_t count;
    if (event != NULL) { msconnector_event_init(event); }
    if (transaction == NULL || event == NULL || rule_id == NULL || rule_id_size == 0U ||
            transaction->transaction == NULL || !transaction->contract_initialized ||
            transaction->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE ||
            transaction->contract.engine_decision != MSCONNECTOR_TRANSACTION_DECISION_ALLOW ||
            transaction->contract.last_completed_phase != MSCONNECTOR_PHASE_RESPONSE_BODY ||
            transaction->contract.active_phase >= 0 || !transaction->response_body.processed ||
            transaction->contract.completed_phase_mask != MSCONNECTOR_TRANSACTION_PHASE_MASK_ALL ||
            transaction->contract.cleanup_started || transaction->contract.cleanup_complete ||
            !transaction->response_matches.emission_started ||
            transaction->response_matches.emission_finished ||
            index != transaction->response_matches.next_index) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_PHASE_SEQUENCE,
            "P4 match requires its completed native owner and ordered one-shot emission", "haproxy");
        return HAPROXY_MODSECURITY_P4_EVENT_ERROR;
    }
    if (transaction->contract.profile_id == MSCONNECTOR_PROFILE_HAPROXY_HTX) {
        mode = "native-htx";
    } else if (transaction->contract.profile_id == MSCONNECTOR_PROFILE_HAPROXY_SPOE_SPOP &&
            transaction->response_companion.response_companion_claimed) {
        mode = "spop-htx-response-companion";
    } else {
        msconnector_error_set(error, MSCONNECTOR_ERROR_PHASE_SEQUENCE,
            "P4 match requires the native HTX or claimed companion owner", "haproxy");
        return HAPROXY_MODSECURITY_P4_EVENT_ERROR;
    }
    prepare_native_p4_observation(transaction, mode, event);
    rule_id[0] = '\0';
    /* Missing/unsupported getters, overflow and changed native prefixes
     * invalidate this observation. They do not change the engine or host
     * decision and never poison the mandatory event sink. */
    if (!transaction->response_matches.started || !transaction->response_matches.completed ||
            !transaction->response_matches.valid) {
        event->meta.message_id = "MSCONN_EVENT_TRANSACTION_PHASE";
        event->meta.event = "observation_incomplete";
        event->decision.status = MSCONNECTOR_STATUS_UNSUPPORTED;
        event->decision.reason = "native_phase4_matches_incomplete";
        transaction->response_matches.emission_finished = 1;
        return HAPROXY_MODSECURITY_P4_EVENT_INCOMPLETE;
    }
    event->flags.body_truncated = transaction->response_matches.body_length <
        transaction->response_body.bytes_seen;
    event->body.bytes_inspected = transaction->response_matches.body_length;
    count = transaction->response_matches.after_count - transaction->response_matches.before_count;
    if (index == count) {
        event->meta.message_id = "MSCONN_EVENT_TRANSACTION_PHASE";
        event->meta.event = "phase_complete";
        event->decision.reason = "native_phase4_matches_complete";
        transaction->response_matches.emission_finished = 1;
        return HAPROXY_MODSECURITY_P4_EVENT_COMPLETE;
    }
    if (index > count) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_PHASE_SEQUENCE,
            "native P4 match index exceeds complete snapshot", "haproxy");
        return HAPROXY_MODSECURITY_P4_EVENT_ERROR;
    }
    rendered = snprintf(rule_id, rule_id_size, "%lld", (long long)
        transaction->response_matches.after[transaction->response_matches.before_count + index]);
    if (rendered <= 0 || (size_t)rendered >= rule_id_size) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_EVENT_TOO_LARGE,
            "native P4 rule ID does not fit event metadata", "haproxy");
        return HAPROXY_MODSECURITY_P4_EVENT_ERROR;
    }
    event->meta.message_id = "MSCONN_EVENT_RULE_MATCHED";
    event->meta.event = "rule_match";
    event->decision.rule_id = rule_id;
    event->decision.reason = "native_phase4_rule_match";
    ++transaction->response_matches.next_index;
    return HAPROXY_MODSECURITY_P4_EVENT_MATCH;
}

int haproxy_modsecurity_transaction_response_event(
        const haproxy_modsecurity_transaction *transaction,
        const msconnector_decision *requested, msconnector_event *event,
        msconnector_error *error) {
    msconnector_decision canonical;
    if (transaction == NULL || requested == NULL || event == NULL ||
            !transaction->contract_initialized ||
            !transaction->response_companion.response_companion_claimed ||
            !transaction->response_companion.outcome_recorded ||
            (!msconnector_decision_is_disruptive(requested) &&
             requested->kind != MSCONNECTOR_DECISION_KIND_ALLOW) ||
            (int)requested->phase != transaction->contract.last_completed_phase ||
            (msconnector_decision_is_disruptive(requested) &&
             requested->http_status != transaction->response_companion.native_response_status) ||
            (requested->rule_id != NULL && strcmp(requested->rule_id, transaction->contract.rule_id) != 0) ||
            (transaction->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT &&
             requested->kind != MSCONNECTOR_DECISION_KIND_DENY) ||
            (requested->phase != MSCONNECTOR_PHASE_RESPONSE_HEADERS &&
             requested->phase != MSCONNECTOR_PHASE_RESPONSE_BODY) ||
            (transaction->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE &&
             transaction->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT) ||
            (transaction->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE &&
             msconnector_transaction_decision_kind_from_engine(requested) !=
                transaction->contract.engine_decision)) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_PHASE_SEQUENCE,
            "response event requires its completed native phase and recorded OUTCOME", "haproxy");
        return 0;
    }
    if (!msconnector_decision_is_disruptive(requested)) {
        msconnector_event_init(event);
        if (requested->phase != MSCONNECTOR_PHASE_RESPONSE_BODY) {
            return 2; /* Native P3 Allow has no Common decision event. */
        }
        /* Native matches were observed at EOS before the normal RELEASE.
         * A separately supplied OUTCOME annotates host behavior only; it
         * must not replay those matches or imply a new native decision. */
        prepare_native_p4_observation(transaction, "spop-htx-response-companion", event);
        event->meta.message_id = "MSCONN_EVENT_TRANSACTION_PHASE";
        event->meta.event = "host_outcome";
        event->decision.reason = "native_phase4_host_outcome";
        if (transaction->response_matches.valid && transaction->response_matches.completed) {
            event->body.bytes_inspected = transaction->response_matches.body_length;
            event->flags.body_truncated = transaction->response_matches.body_length <
                transaction->response_body.bytes_seen;
        }
        return 1;
    }
    msconnector_decision_init(&canonical);
    canonical.phase = (enum msconnector_phase)transaction->contract.last_completed_phase;
    canonical.kind = requested->kind; /* Matched against the native contract above. */
    canonical.status = MSCONNECTOR_STATUS_BLOCKED;
    canonical.disruptive = 1;
    canonical.http_status = transaction->response_companion.native_response_status;
    canonical.rule_id = transaction->contract.rule_id;
    canonical.reason = "native_response_intervention";
    canonical.body_limit = transaction->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT;
    if (!msconnector_decision_to_event(&canonical, event, "haproxy", transaction->request_id)) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_INTERNAL,
            "response decision has no Common event", "haproxy");
        return 0;
    }
    event->meta.integration_mode = "spop-htx-response-companion";
    event->decision.rule_id = transaction->contract.rule_id;
    event->decision.reason = "native_response_intervention";
    event->decision.actual_action = msconnector_decision_action_name(
        transaction->response_companion.response_companion_action);
    event->http.original_http_status = transaction->contract.response_status;
    event->http.visible_http_status = transaction->response_companion.response_companion_visible_status;
    event->http.transport_result = transaction->response_companion.response_companion_transport_result;
    event->flags.response_committed = transaction->contract.response_committed;
    event->flags.headers_sent = transaction->contract.response_committed;
    event->flags.response_started = transaction->contract.response_committed;
    event->flags.body_started = transaction->response_body.started;
    event->flags.connection_aborted = transaction->response_companion.response_companion_connection_aborted;
    event->flags.eos_seen = (transaction->contract.completed_phase_mask &
        MSCONNECTOR_TRANSACTION_PHASE_MASK_P4) != 0U;
    event->flags.late_intervention = requested->phase == MSCONNECTOR_PHASE_RESPONSE_BODY &&
        transaction->contract.response_committed;
    /* OUTCOME carries no host phase4-mode; the owner default is not evidence. */
    event->flags.late_intervention_mode = NULL;
    event->body.bytes_seen = transaction->response_body.bytes_seen;
    event->body.bytes_inspected = transaction->response_body.bytes_inspected;
    event->body.content_type = transaction->contract.response_content_type;
    return 1;
}

static int map_response_for_transaction(
        haproxy_modsecurity_transaction *transaction,
        const haproxy_modsecurity_response *response,
        haproxy_modsecurity_decision *decision) {
    haproxy_modsecurity_mapped_response mapped_response;
    msconnector_response_mapper_contract contract;
    char mapper_error[256];

    haproxy_modsecurity_response normalized_response;

    init_decision(decision, 3);
    if (transaction == 0 || transaction->transaction == 0 || response == 0) {
        copy_message(decision->log_message, sizeof(decision->log_message),
            "missing transaction or response");
        return 0;
    }
    normalized_response = *response;
    normalized_response.status = response->status > 0 ? response->status : 200;
    normalized_response.protocol = response->protocol != 0 && response->protocol[0] != '\0' ?
        response->protocol : "HTTP/1.1";
    haproxy_modsecurity_mapped_response_init(&mapped_response);
    mapper_error[0] = '\0';
    msconnector_response_mapper_contract_init(&contract);
    contract.max_header_count = MSCONNECTOR_MAX_HEADER_COUNT;
    if ((response->body_len > 0U && response->body == 0) ||
            haproxy_modsecurity_map_owned_response(&normalized_response, &contract,
                &mapped_response, mapper_error, sizeof(mapper_error)) != 1) {
        if (response->body_len > 0U && response->body == 0) {
            copy_message(mapper_error, sizeof(mapper_error),
                "response body pointer is required when length is nonzero");
        }
        copy_message(decision->log_message, sizeof(decision->log_message),
            mapper_error[0] != '\0' ? mapper_error :
            "common response mapper validation failed");
        haproxy_modsecurity_mapped_response_cleanup(&mapped_response);
        transaction_failure(transaction, decision, MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR,
            "response mapper validation failed");
        return 0;
    }
    haproxy_modsecurity_mapped_response_cleanup(&mapped_response);
    return 1;
}

static int add_response_headers(
        haproxy_modsecurity_transaction *transaction,
        const haproxy_modsecurity_response *response,
        haproxy_modsecurity_decision *decision) {
    for (unsigned int i = 0U; i < response->header_count; ++i) {
        const char *name = response->headers[i].name;
        const char *value = response->headers[i].value;
        if (name == 0 || name[0] == '\0') {
            continue;
        }
        if (value == 0) {
            value = "";
        }
        if (msc_add_response_header(transaction->transaction,
                (const unsigned char *)name,
                (const unsigned char *)value) != 1) {
            transaction_failure(transaction, decision,
                MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE, "msc_add_response_header failed");
            return 0;
        }
    }
    return 1;
}

int haproxy_modsecurity_transaction_process_response_headers(
        haproxy_modsecurity_transaction *transaction,
        const haproxy_modsecurity_response *response,
        haproxy_modsecurity_decision *decision) {
    const char *protocol;
    int status;

    init_decision(decision, 3);
    if (transaction == 0 || transaction->transaction == 0 || response == 0) {
        copy_message(decision->log_message, sizeof(decision->log_message),
            "missing transaction or response");
        return 1;
    }
    if (begin_contract_phase(transaction, MSCONNECTOR_TRANSACTION_PHASE_P3) !=
            MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        transaction_failure(transaction, decision, MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE,
            "invalid Common P3 transition");
        return 1;
    }
    if (!map_response_for_transaction(transaction, response, decision)) {
        return 1;
    }
    if (!add_response_headers(transaction, response, decision)) {
        return 1;
    }
    status = response->status > 0 ? response->status : 200;
    protocol = response->protocol != 0 && response->protocol[0] != '\0' ?
        response->protocol : "HTTP/1.1";
    if (!msconnector_native_phase_succeeded(
            msc_process_response_headers(transaction->transaction, status, protocol))) {
        native_error_decision(decision, "msc_process_response_headers failed");
        (void)msconnector_transaction_contract_fail(&transaction->contract,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE, 0U);
        return 1;
    }
    if (capture_intervention(transaction->transaction, 3, decision, 0, 0) != 0) {
        transaction_failure(transaction, decision,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE,
            "invalid response intervention result");
        return 1;
    }
    if (msconnector_transaction_contract_record_response_metadata(
            &transaction->contract, status, 0, response->header_count, 0U) !=
            MSCONNECTOR_TRANSACTION_TRANSITION_OK ||
        msconnector_transaction_contract_complete_phase(&transaction->contract,
            MSCONNECTOR_TRANSACTION_PHASE_P3, 0U) !=
            MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        transaction_failure(transaction, decision, MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE,
            "failed to complete Common P3");
        return 1;
    }
    transaction->response_headers_processed = 1;
    if (record_contract_decision(transaction, decision) !=
            MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        transaction_failure(transaction, decision, MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE,
            "failed to record Common P3 decision");
        return 1;
    }
    transaction->response_companion.native_response_status = decision->status;
    return 0;
}

int haproxy_modsecurity_transaction_append_response_body_chunk(
        haproxy_modsecurity_transaction *transaction,
        const unsigned char *body,
        unsigned int body_len,
        haproxy_modsecurity_decision *decision) {
    if (transaction == 0) {
        init_decision(decision, 4);
        copy_message(decision->log_message, sizeof(decision->log_message),
            "missing transaction or response body");
        return 1;
    }
    const haproxy_modsecurity_body_phase phase = response_body_phase(transaction);
    return append_body_chunk(transaction, body, body_len, decision, &phase);
}

int haproxy_modsecurity_transaction_finish_response_body(
        haproxy_modsecurity_transaction *transaction,
        haproxy_modsecurity_decision *decision) {
    if (transaction == 0) {
        init_decision(decision, 4);
        copy_message(decision->log_message, sizeof(decision->log_message),
            "missing transaction or response body");
        return 1;
    }
    haproxy_modsecurity_body_phase phase = response_body_phase(transaction);
    phase.headers_required_message = "response headers must be processed before response body finalization";
    return finish_body(transaction, decision, &phase);
}

int haproxy_modsecurity_transaction_process_response_body(
        haproxy_modsecurity_transaction *transaction,
        const haproxy_modsecurity_response *response,
        haproxy_modsecurity_decision *decision) {
    init_decision(decision, 4);
    if (transaction == 0 || transaction->transaction == 0 || response == 0) {
        copy_message(decision->log_message, sizeof(decision->log_message),
            "missing transaction or response body");
        return 1;
    }
    if (!transaction->response_headers_processed) {
        /* A binding failure can also set disruptive. Never convert its
         * nonzero return into success merely because enforcement is needed. */
        if (haproxy_modsecurity_transaction_process_response_headers(
                transaction, response, decision) != 0) {
            return 1;
        }
        if (decision->disruptive != 0) {
            return 0;
        }
        init_decision(decision, 4);
    }
    if (haproxy_modsecurity_transaction_append_response_body_chunk(
            transaction, response->body, response->body_len, decision) != 0) {
        return 1;
    }
    return haproxy_modsecurity_transaction_finish_response_body(
        transaction, decision);
}

int haproxy_modsecurity_transaction_finish(
        haproxy_modsecurity_transaction *transaction) {
    return haproxy_modsecurity_transaction_finish_with_decision(transaction, NULL);
}

static int process_transaction_logging(
        haproxy_modsecurity_transaction *transaction,
        haproxy_modsecurity_decision *decision) {
    if (transaction->transaction == NULL || transaction->logging_done) {
        return 0;
    }
    const int logging_result = msc_process_logging(transaction->transaction);
    transaction->logging_done = 1;
    if (msconnector_native_phase_succeeded(logging_result)) {
        return 0;
    }
    if (decision != NULL) {
        init_decision(decision, 5);
    }
    transaction_failure(transaction, decision,
        MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE,
        "msc_process_logging failed");
    return 1;
}

int haproxy_modsecurity_transaction_finish_with_decision(
        haproxy_modsecurity_transaction *transaction,
        haproxy_modsecurity_decision *decision) {
    if (transaction == NULL) {
        return 0;
    }
    int result = process_transaction_logging(transaction, decision);
    /* Native body-limit Reject is a completed policy decision. A logging
     * failure still owns its nonzero result even when first cause is retained. */
    if (transaction->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE &&
            transaction->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT) {
        result = 1;
        if (decision != NULL && decision->error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE) {
            transaction_failure(transaction, decision, transaction->contract.error_class,
                "transaction finish failed");
        }
    }
    if (result == 0) {
        int finished = transaction->request_authorization_only ?
            msconnector_transaction_contract_finish_request_authorization(&transaction->contract, 0U) :
            msconnector_transaction_contract_finish(&transaction->contract, 0U);
        result = finished == MSCONNECTOR_TRANSACTION_TRANSITION_OK ? 0 : 1;
        if (result != 0 && decision != NULL) {
            transaction_failure(transaction, decision,
                MSCONNECTOR_TRANSACTION_ERROR_CLEANUP_INCOMPLETE,
                "incomplete transaction at finish");
        }
    }
    transaction_cleanup(transaction, 0);
    return result;
}

void haproxy_modsecurity_transaction_abort(
        haproxy_modsecurity_transaction *transaction) {
    haproxy_modsecurity_transaction_abort_with_error(transaction,
        MSCONNECTOR_TRANSACTION_ERROR_CLIENT_CANCEL);
}

void haproxy_modsecurity_transaction_abort_with_error(
        haproxy_modsecurity_transaction *transaction,
        msconnector_transaction_error_class error_class) {
    if (transaction != 0) {
        transaction_failure(transaction, NULL, error_class, "transaction aborted");
        (void)msconnector_transaction_contract_cleanup(&transaction->contract, 0U);
    }
    transaction_cleanup(transaction, 0);
}

const char *haproxy_modsecurity_binding_scope(void) {
    return "HAProxy libmodsecurity SPOA production binding with request, response-header, and bounded response-body support";
}

int haproxy_modsecurity_eval_request(
        const haproxy_modsecurity_request *request,
        haproxy_modsecurity_decision *decision) {
    return eval_request_internal(request, 0, decision);
}

int haproxy_modsecurity_phase1_header_eval(
        const char *method,
        const char *uri,
        const char *host,
        const char *test_header_value,
        haproxy_modsecurity_decision *decision) {
    static const char rules_text[] =
        "SecRuleEngine On\n"
        "SecRequestBodyAccess Off\n"
        "SecRule REQUEST_HEADERS:X-Haproxy-ModSecurity-Test "
        "\"@streq block\" "
        "\"id:1000001,phase:1,deny,status:403,"
        "msg:'HAProxy ModSecurity binding self-test block'\"\n";
    haproxy_modsecurity_header headers[2];
    haproxy_modsecurity_request request;

    if (host == 0 || host[0] == '\0') {
        init_decision(decision, 1);
        copy_message(decision->log_message, sizeof(decision->log_message),
            "missing or invalid Host header");
        return 1;
    }
    headers[0].name = "Host";
    headers[0].value = host;
    headers[1].name = "X-Haproxy-ModSecurity-Test";
    headers[1].value = test_header_value != 0 ? test_header_value : "";
    memset(&request, 0, sizeof(request));
    request.method = method;
    request.http_version = "1.1";
    request.uri = uri;
    request.client_ip = "192.0.2.10";
    request.client_port = 12345;
    request.server_ip = "198.51.100.20";
    request.server_port = 8080;
    request.headers = headers;
    request.header_count = test_header_value != 0 && test_header_value[0] != '\0' ? 2U : 1U;
    return eval_request_internal(&request, rules_text, decision);
}

int haproxy_modsecurity_crs_sqli_eval(
        const char *method,
        const char *uri,
        const char *host,
        const char *crs_preamble_file,
        haproxy_modsecurity_decision *decision) {
    static const char rules_text[] =
        "SecRuleEngine On\n"
        "SecAction \"id:199901,phase:2,pass,nolog\"\n";
    haproxy_modsecurity_header headers[1];
    haproxy_modsecurity_request request;

    if (host == 0 || host[0] == '\0') {
        init_decision(decision, 1);
        copy_message(decision->log_message, sizeof(decision->log_message),
            "missing or invalid Host header");
        return 1;
    }
    headers[0].name = "Host";
    headers[0].value = host;
    memset(&request, 0, sizeof(request));
    request.method = method;
    request.http_version = "1.1";
    request.uri = uri;
    request.client_ip = "192.0.2.10";
    request.client_port = 12345;
    request.server_ip = "198.51.100.20";
    request.server_port = 8080;
    request.headers = headers;
    request.header_count = 1U;
    request.rules_file = crs_preamble_file;
    return eval_request_internal(&request, rules_text, decision);
}
