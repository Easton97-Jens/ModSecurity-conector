/*
 * SPDX-License-Identifier: Apache-2.0
 *
 * Derived from ModSecurity-apache
 * (https://github.com/owasp-modsecurity/ModSecurity-apache) and modified for
 * ModSecurity-conector. Upstream notices below are retained; see
 * licenses/apache/ORIGIN.md and connectors/apache/SOURCE_MAP.json.
 */

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <apr_time.h>

#include "mod_security3.h"
#include "msc_apache_mapper.h"
#include "msc_utils.h"
#include "msc_config.h"
#include "msc_request_hold.h"
#include "msconnector/intervention.h"
#include "msconnector/limits.h"
#include "msconnector/options.h"
#include "msconnector/rule_id.h"
#include "connectors/profile_registry.h"

/*
 *
 */
msc_global *msc_apache;

/* Apache creates a new notes table for every internal redirect. Keep the
 * one permitted ErrorDocument transition bound to the exact request that
 * passed the core-derived proof below. */
static const char apache_phase4_terminal_error_redirect_note[] =
    "modsecurity-phase4-terminal-error-redirect";

static apr_status_t msc_module_cleanup(void *data);
static int hook_connection_early(conn_rec *conn);
static int msc_hook_pre_config(apr_pool_t *mp, apr_pool_t *mp_log,
    apr_pool_t *mp_temp);
static int msc_hook_post_config(apr_pool_t *mp, apr_pool_t *mp_log,
    apr_pool_t *mp_temp, server_rec *s);
static int hook_request_late(request_rec *r);
static int hook_request_early(request_rec *r);
static int hook_log_transaction(request_rec *r);
static void hook_insert_filter(request_rec *r);
static int process_request_headers(request_rec *r, msc_t *msr);

/* Apache configuration vectors carry mutable module state without treating it
 * as a string value in the request's public notes table. */
static msc_t *apache_request_context(const request_rec *r)
{
    if (r == NULL || r->request_config == NULL) {
        return NULL;
    }
    return ap_get_module_config(r->request_config, &security3_module);
}

static uint64_t apache_contract_now_ms(void)
{
    apr_time_t now = apr_time_now();

    /* APR exposes a wall-clock timestamp here, not a monotonic one.  It is
     * therefore retained only as bounded lifecycle evidence; the Common FSM
     * still owns ordering and never infers phase validity from this value. */
    if (now <= 0) {
        return 0U;
    }
    return (uint64_t)(now / (APR_USEC_PER_SEC / 1000));
}

int msc_apache_contract_begin(msc_t *msr, enum msconnector_phase phase)
{
    if (msr == NULL || !msr->contract_initialized)
        return 0;
    return msconnector_transaction_contract_begin_phase(&msr->contract,
        phase, apache_contract_now_ms()) ==
        MSCONNECTOR_TRANSACTION_TRANSITION_OK;
}

int msc_apache_contract_complete(msc_t *msr, enum msconnector_phase phase)
{
    if (msr == NULL || !msr->contract_initialized)
        return 0;
    return msconnector_transaction_contract_complete_phase(&msr->contract,
        phase, apache_contract_now_ms()) ==
        MSCONNECTOR_TRANSACTION_TRANSITION_OK;
}

static int apache_header_table_metrics(const apr_table_t *headers,
    size_t *count, size_t *bytes)
{
    const apr_array_header_t *entries;
    const apr_table_entry_t *header;

    if (headers == NULL || count == NULL || bytes == NULL) {
        return headers == NULL;
    }
    entries = apr_table_elts(headers);
    if (entries == NULL || entries->elts == NULL) {
        return 1;
    }
    header = (const apr_table_entry_t *)entries->elts;
    for (int index = 0; index < entries->nelts; ++index) {
        size_t name_size = header[index].key == NULL ? 0U : strlen(header[index].key);
        size_t value_size = header[index].val == NULL ? 0U : strlen(header[index].val);

        if (name_size == 0U || name_size > MSCONNECTOR_MAX_HEADER_NAME_LENGTH ||
            value_size > MSCONNECTOR_MAX_HEADER_VALUE_LENGTH ||
            *count >= MSCONNECTOR_MAX_HEADER_COUNT ||
            name_size > MSCONNECTOR_MAX_TOTAL_HEADER_BYTES - *bytes ||
            value_size > MSCONNECTOR_MAX_TOTAL_HEADER_BYTES - *bytes - name_size) {
            return 0;
        }
        ++*count;
        *bytes += name_size + value_size;
    }
    return 1;
}

int msc_apache_contract_record_request_metadata(msc_t *msr, request_rec *r)
{
    const msc_conf_t *conf;
    size_t header_count = 0U;
    size_t header_bytes = 0U;
    const char *content_type;
    msconnector_config effective_config;

    if (msr == NULL || r == NULL || !msr->contract_initialized ||
        r->per_dir_config == NULL) {
        return 0;
    }
    conf = (msc_conf_t *)ap_get_module_config(r->per_dir_config,
        &security3_module);
    if (conf == NULL) {
        return 0;
    }
    if (!apache_header_table_metrics(r->headers_in, &header_count, &header_bytes)) {
        return 0;
    }
    content_type = r->headers_in == NULL ? NULL :
        apr_table_get(r->headers_in, "Content-Type");
    if (!msconnector_config_merge(&effective_config, NULL,
            &conf->common_config)) {
        return 0;
    }
    return msconnector_transaction_contract_record_request_metadata(&msr->contract,
        r->method == NULL ? "GET" : r->method,
        msc_apache_request_target(r),
        content_type, header_count, header_bytes) ==
        MSCONNECTOR_TRANSACTION_TRANSITION_OK;
}

int msc_apache_contract_record_body(msc_t *msr, int response_direction,
    size_t bytes)
{
    if (msr == NULL || !msr->contract_initialized) {
        return 0;
    }
    return msconnector_transaction_contract_record_body(&msr->contract,
        response_direction, bytes) == MSCONNECTOR_TRANSACTION_TRANSITION_OK;
}

int msc_apache_contract_mark_response_committed(msc_t *msr)
{
    if (msr == NULL || !msr->contract_initialized) {
        return 0;
    }
    return msconnector_transaction_contract_set_response_committed(&msr->contract, 1) ==
        MSCONNECTOR_TRANSACTION_TRANSITION_OK;
}

int msc_apache_contract_record_decision(msc_t *msr,
    msconnector_transaction_decision_kind kind, const char *rule_id)
{
    if (msr == NULL || !msr->contract_initialized) {
        return 0;
    }
    return msconnector_transaction_contract_record_decision(&msr->contract,
        kind, rule_id, apache_contract_now_ms()) ==
        MSCONNECTOR_TRANSACTION_TRANSITION_OK;
}

/* process_intervention() normalizes native status before retaining it, so
 * status alone now carries the canonical host action at this boundary. */
static msconnector_transaction_decision_kind apache_intervention_decision_kind(
    int status)
{
    if (status >= HTTP_MULTIPLE_CHOICES && status < HTTP_BAD_REQUEST) {
        return MSCONNECTOR_TRANSACTION_DECISION_REDIRECT;
    }
    if (status == HTTP_TOO_MANY_REQUESTS) {
        return MSCONNECTOR_TRANSACTION_DECISION_RATE_LIMIT;
    }
    return MSCONNECTOR_TRANSACTION_DECISION_BLOCK;
}

/* process_intervention() retains the native log in request-pool storage
 * before it releases libModSecurity-owned buffers. All business-phase
 * callers use this mapper. A technical failure must not borrow a stale rule
 * merely because both the rule and the failure can return HTTP 500. */
int msc_apache_contract_record_intervention_decision(msc_t *msr)
{
    char rule_id[MSCONNECTOR_MAX_RULE_ID_LENGTH];
    msconnector_transaction_decision_kind kind;

    if (msr == NULL || !msr->contract_initialized ||
        msr->intervention.mandatory_event_failed ||
        msr->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        return 0;
    }
    if (msr->last_intervention_body_limit) {
        return msc_apache_contract_fail(msr,
            MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT);
    }
    if (msr->intervention.retained_rule_id[0] != '\0') {
        kind = apache_intervention_decision_kind(msr->last_intervention_status);
        return msc_apache_contract_record_decision(msr, kind,
            msr->intervention.retained_rule_id);
    }
    rule_id[0] = '\0';
    if (msconnector_rule_id_extract_from_message(msr->last_intervention_log,
            rule_id, sizeof(rule_id)) <= 0) {
        return 0;
    }
    kind = apache_intervention_decision_kind(msr->last_intervention_status);
    return msc_apache_contract_record_decision(msr, kind, rule_id);
}

const char *msc_apache_contract_intervention_action(const msc_t *msr)
{
    if (msr == NULL) {
        return "deny";
    }
    switch (apache_intervention_decision_kind(msr->last_intervention_status))
    {
        case MSCONNECTOR_TRANSACTION_DECISION_REDIRECT:
            return "redirect";
        case MSCONNECTOR_TRANSACTION_DECISION_RATE_LIMIT:
            return "rate_limit";
        case MSCONNECTOR_TRANSACTION_DECISION_BLOCK:
        default:
            return "deny";
    }
}

int msc_apache_contract_fail(msc_t *msr,
    msconnector_transaction_error_class error_class)
{
    if (msr == NULL || !msr->contract_initialized) {
        return 0;
    }
    return msconnector_transaction_contract_fail(&msr->contract, error_class,
        apache_contract_now_ms()) == MSCONNECTOR_TRANSACTION_TRANSITION_OK;
}

int msc_apache_contract_finish(msc_t *msr)
{
    if (msr == NULL || !msr->contract_initialized) {
        return 0;
    }
    /* Audit completion is a mandatory boundary even when the only failed
     * producer was a diagnostic callback after an earlier terminal event. */
    if (msr->intervention.event_sink_error != MSCONNECTOR_ERROR_NONE) {
        msr->intervention.mandatory_event_failed = 1;
        if (msr->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE) {
            (void)msc_apache_contract_fail(msr,
                msr->intervention.event_sink_error == MSCONNECTOR_ERROR_EVENT_TOO_LARGE
                    ? MSCONNECTOR_TRANSACTION_ERROR_EVENT_LIMIT
                    : MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR);
        }
        return 0;
    }
    if (msr->intervention.mandatory_event_failed) {
        return 0;
    }
    return msconnector_transaction_contract_finish(&msr->contract,
        apache_contract_now_ms()) == MSCONNECTOR_TRANSACTION_TRANSITION_OK;
}


static int apache_phase4_redirect_has_local_error_document_proof(
    const msc_t *msr, request_rec *r)
{
    const char *redirect_status;
    const char *previous_status;

    if (msr == NULL || r == NULL || r->prev == NULL)
    {
        return 0;
    }

    /* ap_die() marks a local ErrorDocument predecessor no_local_copy and
     * records its status in REDIRECT_STATUS. Require that Apache-core-derived
     * pair, even when the Phase-4 gate itself initiated the error. 3xx is
     * included for a legitimate redirect intervention with a local
     * ErrorDocument; 1xx/2xx cannot be a terminal intervention. An
     * unconditional gate-failed exception would let a nested or unrelated
     * producer redirect escape while the protocol guard is EMITTING. */
    if (!r->prev->no_local_copy || r->subprocess_env == NULL ||
        !(ap_is_HTTP_ERROR(r->prev->status) ||
            (r->prev->status >= HTTP_MULTIPLE_CHOICES &&
                r->prev->status < HTTP_BAD_REQUEST)))
    {
        return 0;
    }
    redirect_status = apr_table_get(r->subprocess_env, "REDIRECT_STATUS");
    previous_status = apr_itoa(r->pool, r->prev->status);
    return redirect_status != NULL && previous_status != NULL &&
        strcmp(redirect_status, previous_status) == 0 &&
        !msr->response_phase4_terminal_error_redirect_seen;
}


static int apache_phase4_redirect_is_terminal_error_emission(msc_t *msr,
    request_rec *r)
{
    if (msr == NULL || r == NULL || r->notes == NULL ||
        msr->response_phase4_terminal_output !=
            MSC_PHASE4_TERMINAL_OUTPUT_EMITTING)
    {
        return 0;
    }
    if (apr_table_get(r->notes,
            apache_phase4_terminal_error_redirect_note) != NULL)
    {
        return 1;
    }
    if (!apache_phase4_redirect_has_local_error_document_proof(msr, r))
    {
        return 0;
    }
    msr->response_phase4_terminal_error_redirect_seen = 1;
    apr_table_setn(r->notes, apache_phase4_terminal_error_redirect_note,
        "1");
    return 1;
}


static void apache_phase4_fail_normal_redirect(msc_t *msr,
    request_rec *r, const char *reason)
{
    if (msr != NULL)
    {
        msc_discard_response_brigade(msr);
        msr->response_phase4_gate_failed = 1;
        msr->response_phase4_terminal_output =
            MSC_PHASE4_TERMINAL_OUTPUT_SEALED;
    }
    if (r == NULL || r->connection == NULL)
    {
        return;
    }
    ap_log_rerror(APLOG_MARK, APLOG_ERR | APLOG_NOERRNO, 0, r,
        "ModSecurity: refusing normal internal redirect across the Phase 4 response boundary: %s",
        reason != NULL ? reason : "request transaction cannot be safely rebound");
    r->connection->keepalive = AP_CONN_CLOSE;
    r->connection->aborted = 1;
}


void modsecurity_log_cb(void *log, const void* data)
{
    const char *msg;
    char rule_id[MSCONNECTOR_MAX_RULE_ID_LENGTH + 1U];
    if (log == NULL || data == NULL) {
        return;
    }
    msg = (const char *) data;
    request_rec *r = (request_rec *) log;
    const msc_conf_t *conf = NULL;
    msc_t *msr = NULL;

    msr = apache_request_context(r);
    rule_id[0] = '\0';
    if (msr != NULL && msr->native_event_phase_active &&
        (msr->native_event_phase == MSCONNECTOR_PHASE_REQUEST_HEADERS ||
         msr->native_event_phase == MSCONNECTOR_PHASE_REQUEST_BODY) &&
        msconnector_rule_id_extract_from_message(msg, rule_id,
            sizeof(rule_id)) > 0)
    {
        /* Non-disruptive rule matches are diagnostic. The writer reports
         * failure and retains it for any later mandatory event, without
         * converting this void native callback into an enforcement hook. */
        (void)apache_log_rule_match_event(msr, r, msr->native_event_phase, rule_id);
    }

    if (r->per_dir_config != NULL) {
        conf = (msc_conf_t *)ap_get_module_config(r->per_dir_config,
                &security3_module);
        if (conf != NULL && conf->common_config.use_error_log == MSCONNECTOR_BOOL_OFF) {
            return;
        }
    }

#if AP_SERVER_MAJORVERSION_NUMBER > 1 && AP_SERVER_MINORVERSION_NUMBER > 2
    ap_log_rerror(APLOG_MARK, APLOG_ERR | APLOG_NOERRNO, 0, r,
        "%s", msg);

#else
    ap_log_error(APLOG_MARK, APLOG_ERR | APLOG_NOERRNO, 0, r->server,
        "%s", msg);
#endif

}


/* libModSecurity v3.0.12 allocates URL and log with strdup but does not
 * export msc_intervention_cleanup(). Keep their release in the connector
 * after any values retained by Apache have been copied into
 * request-owned memory. This is equivalent to the older public C++ helper's
 * free-and-reset behavior and avoids coupling the module to a newer symbol. */
static void msc_release_intervention_buffers(ModSecurityIntervention *intervention)
{
    if (intervention == NULL)
    {
        return;
    }

    free(intervention->url);
    intervention->url = NULL;
    free(intervention->log);
    intervention->log = NULL;
    intervention->status = N_INTERVENTION_STATUS;
    intervention->pause = 0;
    intervention->disruptive = 0;
}

static enum msconnector_phase apache_failure_phase(const msc_t *msr)
{
    if (msr->native_event_phase >= MSCONNECTOR_PHASE_REQUEST_HEADERS &&
        msr->native_event_phase <= MSCONNECTOR_PHASE_RESPONSE_BODY) {
        return msr->native_event_phase;
    }
    if (msr->contract.last_completed_phase >= MSCONNECTOR_PHASE_REQUEST_HEADERS &&
        msr->contract.last_completed_phase <= MSCONNECTOR_PHASE_RESPONSE_BODY) {
        return (enum msconnector_phase)msr->contract.last_completed_phase;
    }
    return MSCONNECTOR_PHASE_CONNECTION;
}

/* Do not turn a failed native call into a rule decision or retain borrowed
 * native text. The first canonical cause owns the event even if reporting it
 * encounters another failure. HTTP/transport enforcement belongs to callers. */
static int apache_record_failure(msc_t *msr, request_rec *r,
    msconnector_transaction_error_class cause)
{
    if (msr != NULL) {
        (void)msc_apache_contract_fail(msr, cause);
        if (msr->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE) {
            cause = msr->contract.error_class;
        }
        msr->last_intervention_log = "";
        msr->intervention.retained_rule_id[0] = '\0';
        msr->last_intervention_status = HTTP_INTERNAL_SERVER_ERROR;
        msr->last_intervention_body_limit = 0;
        msr->phase4_intervention = 0;
        apache_emit_contract_failure_event(msr, r, apache_failure_phase(msr),
            cause, HTTP_INTERNAL_SERVER_ERROR);
    }
    return HTTP_INTERNAL_SERVER_ERROR;
}

static int apache_store_native_intervention(msc_t *msr, request_rec *r,
    const ModSecurityIntervention *intervention)
{
    msconnector_intervention common_intervention;
    const msc_conf_t *config = NULL;
    const char *log;
    const char *location = NULL;
    int status;
    int body_limit;
    int redirect;
    int default_block_status;
    char rule_id[MSCONNECTOR_MAX_RULE_ID_LENGTH + 1U] = {0};

    if (r->per_dir_config != NULL) {
        config = (msc_conf_t *)ap_get_module_config(r->per_dir_config,
            &security3_module);
    }
    default_block_status = config == NULL ? MSCONNECTOR_DEFAULT_BLOCK_STATUS
        : config->common_config.default_block_status;
    if (intervention->disruptive != 1) {
        return apache_record_failure(msr, r,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE);
    }
    common_intervention = msconnector_intervention_make(
        intervention->disruptive, intervention->status, intervention->url,
        intervention->log);
    body_limit = msconnector_intervention_is_request_body_limit_rejection(
        msr->native_event_phase, &common_intervention);
    status = msconnector_intervention_normalize_status(intervention->url,
            intervention->status, default_block_status);
    if (msconnector_rule_id_extract_for_transaction(msr->t, intervention->log,
            rule_id, sizeof(rule_id)) < 0 && msr->response.body_append_active) {
        return apache_record_failure(msr, r,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE);
    }
    common_intervention.redirect_url = intervention->url;
    body_limit = body_limit ||
        msconnector_intervention_is_response_body_limit_rejection(
            msr->native_event_phase, &common_intervention, rule_id,
            msr->response.body_append_active, msr->response.body_eos_seen);
    if (msr->native_event_phase == MSCONNECTOR_PHASE_RESPONSE_BODY &&
        msr->response.body_append_active && !body_limit) {
        return apache_record_failure(msr, r,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE);
    }
    memcpy(msr->intervention.retained_rule_id, rule_id, sizeof(rule_id));
    /* The general log is the Apache error log. A rule decision goes there
     * unless modsecurity_use_error_log is off, as in the NGINX connector;
     * the log callback carries only non-disruptive engine messages. */
    if (intervention->log != NULL && (config == NULL ||
            config->common_config.use_error_log != MSCONNECTOR_BOOL_OFF)) {
        ap_log_rerror(APLOG_MARK, APLOG_ERR | APLOG_NOERRNO, 0, r, "%s",
            intervention->log);
    }
    /* A genuine late Safe EOS rule needs only bounded validated metadata.
     * The Engine retains its native audit record independently. */
    if (config != NULL &&
        msc_config_effective_phase4_mode(&config->common_config) ==
        MSCONNECTOR_PHASE4_MODE_SAFE &&
        msr->native_event_phase == MSCONNECTOR_PHASE_RESPONSE_BODY &&
        msr->response_body_processed && !msr->response.body_append_active &&
        (msr->response.committed || r->bytes_sent > 0) &&
        rule_id[0] != '\0' && !body_limit) {
        log = "";
    } else {
        log = apr_pstrdup(r->pool, intervention->log == NULL
            ? "(no log message was specified)" : intervention->log);
        if (log == NULL) {
            return apache_record_failure(msr, r,
                MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR);
        }
    }
    redirect = msconnector_intervention_has_redirect_url(intervention->url) &&
        status >= HTTP_MULTIPLE_CHOICES && status < HTTP_BAD_REQUEST;
    /* A late rule may be logged or terminate transport, but must not mutate
     * the response headers of the already committed original response. */
    if (redirect && !msr->response.committed && r->bytes_sent == 0) {
        location = apr_pstrdup(r->pool, intervention->url);
        if (location == NULL || r->headers_out == NULL) {
            return apache_record_failure(msr, r,
                MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR);
        }
    }
    msr->last_intervention_status = status;
    msr->last_intervention_log = log;
    msr->last_intervention_body_limit = body_limit;
    if (intervention->disruptive) {
        msr->phase4_intervention = 1;
    }
    if (location != NULL) {
        apr_table_setn(r->headers_out, "Location", location);
    }
    return status;
}

int process_intervention (Transaction *t, request_rec *r)
{
    ModSecurityIntervention intervention;
    msc_t *msr;
    int native_result;
    int result;

    if (r == NULL || r->request_config == NULL) {
        return HTTP_INTERNAL_SERVER_ERROR;
    }
    msr = apache_request_context(r);
    if (msr == NULL || !msr->contract_initialized || t == NULL ||
        msr->t != t || r->pool == NULL) {
        return apache_record_failure(msr, r,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR);
    }
    if (msr->intervention.mandatory_event_failed) {
        return HTTP_INTERNAL_SERVER_ERROR;
    }
    if (msr->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE ||
        msr->intervention.collecting) {
        return apache_record_failure(msr, r,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR);
    }
    memset(&intervention, 0, sizeof(intervention));
    intervention.status = N_INTERVENTION_STATUS;
    msr->intervention.collecting = 1;
    native_result = msc_intervention(t, &intervention);
    if (native_result != 0 && native_result != 1) {
        result = apache_record_failure(msr, r,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE);
    } else if (msr->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        result = apache_record_failure(msr, r,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR);
    } else if (native_result == 0 && !intervention.disruptive) {
        result = N_INTERVENTION_STATUS;
    } else {
        result = apache_store_native_intervention(msr, r, &intervention);
    }
    /* This includes the valid zero/no-intervention path and every failure. */
    msc_release_intervention_buffers(&intervention);
    msr->intervention.collecting = 0;
    return result;
}


/*
 * Called only once. Used to initialise the ModSecurity
 *
 */
int msc_apache_init(apr_pool_t *mp)
{
    msc_global *instance = apr_pcalloc(mp, sizeof(msc_global));

    if (instance == NULL) {
        return -1;
    }
    instance->modsec = msc_init();
    if (instance->modsec == NULL) {
        return -1;
    }
    msc_set_connector_info(instance->modsec, MSC_APACHE_CONNECTOR);
    msc_set_log_cb(instance->modsec, modsecurity_log_cb);
    msc_apache = instance;
    /* Bind cleanup to this exact configuration generation, not whichever
     * global instance a later graceful configuration happens to publish. */
    apr_pool_cleanup_register(mp, instance, msc_module_cleanup,
        apr_pool_cleanup_null);
    return 0;
}


/*
 * Used to cleanup the module
 *
 */
static apr_status_t msc_module_cleanup(void *data)
{
    msc_global *instance = data;
    ModSecurity *engine;

    if (instance == NULL) {
        return APR_SUCCESS;
    }
    engine = instance->modsec;
    instance->modsec = NULL;
    if (msc_apache == instance) {
        msc_apache = NULL;
    }
    if (engine != NULL) {
        msc_cleanup(engine);
    }
    return APR_SUCCESS;
}

int msc_apache_cleanup()
{
    return msc_module_cleanup(msc_apache) == APR_SUCCESS ? 0 : -1;
}


/**
 * Stores transaction context where it can be found in subsequent
 * phases, redirections, or subrequests.
 */
static void store_tx_context(msc_t *msr, request_rec *r)
{
    ap_set_module_config(r->request_config, &security3_module, msr);
}

typedef enum apache_tx_context_result {
    APACHE_TX_CONTEXT_RESULT_DISABLED = 0,
    APACHE_TX_CONTEXT_RESULT_READY,
    APACHE_TX_CONTEXT_RESULT_ERROR
} apache_tx_context_result;

static int apache_transaction_id_from_expression(request_rec *r,
    const msc_conf_t *config, const char **transaction_id)
{
    const char *expr_error = NULL;

    if (transaction_id == NULL) {
        return 0;
    }
    *transaction_id = ap_expr_str_exec(r, config->transaction_id_expr,
        &expr_error);
    if (expr_error != NULL) {
        return 0;
    }
    return 1;
}

static int apache_resolve_transaction_id(request_rec *r, const msc_conf_t *config,
    const char **transaction_id, const char **failure_reason)
{
    const char *resolved = NULL;

    if (transaction_id == NULL || failure_reason == NULL || config == NULL) {
        return 0;
    }
    *transaction_id = NULL;
    *failure_reason = "failed to resolve transaction identifier";

    if (config->transaction_id_expr != NULL) {
        if (!apache_transaction_id_from_expression(r, config, &resolved)) {
            *failure_reason =
                "failed to evaluate transaction identifier expression";
            return 0;
        }
    } else if (config->common_config.transaction_id != NULL &&
        config->common_config.transaction_id[0] != '\0') {
        resolved = config->common_config.transaction_id;
    }
    if (resolved == NULL || resolved[0] == '\0') {
        resolved = getenv("UNIQUE_ID");
    }
    *transaction_id = resolved;
    return 1;
}

static int apache_store_transaction_id(msc_t *msr, request_rec *r,
    const char *transaction_id, const char **failure_reason)
{
    size_t length = 0U;

    if (msr == NULL || r == NULL || failure_reason == NULL) {
        return 0;
    }
    *failure_reason = "failed to store transaction identifier";
    if (transaction_id != NULL && transaction_id[0] != '\0') {
        while (length + 1U < MSCONNECTOR_MAX_TRANSACTION_ID_LENGTH &&
            transaction_id[length] != '\0') {
            ++length;
        }
        if (transaction_id[length] != '\0') {
            *failure_reason = "transaction identifier exceeds canonical limit";
            return 0;
        }
        msr->event_transaction_id = apr_pstrdup(r->pool, transaction_id);
    } else {
        msr->event_transaction_id = apr_psprintf(r->pool, "%" APR_TIME_T_FMT "-%ld",
            r->request_time, r->connection->id);
    }
    if (msr->event_transaction_id == NULL) {
        *failure_reason = "failed to allocate canonical transaction identifier";
        return 0;
    }
    return 1;
}


static apache_tx_context_result create_tx_context(request_rec *r, msc_t **out,
    const char **failure_reason) {
    msc_t *msr = NULL;
    const msc_conf_t *z = NULL;
    const char *modsecurity_transaction_id = NULL;
    const char *transaction_id = NULL;

    if (out != NULL) {
        *out = NULL;
    }
    if (failure_reason != NULL) {
        *failure_reason = "request transaction context construction failed";
    }
    if (out == NULL || failure_reason == NULL || r == NULL) {
        return APACHE_TX_CONTEXT_RESULT_ERROR;
    }
    if (r->request_config == NULL) {
        *failure_reason = "request module configuration is unavailable";
        return APACHE_TX_CONTEXT_RESULT_ERROR;
    }
    z = (msc_conf_t *)ap_get_module_config(r->per_dir_config,
            &security3_module);

    if (z == NULL || z->common_config.enable != MSCONNECTOR_BOOL_ON) {
        return APACHE_TX_CONTEXT_RESULT_DISABLED;
    }
    if (msc_apache == NULL || msc_apache->modsec == NULL || z->rules_set == NULL) {
        *failure_reason = "native engine or rules are unavailable";
        return APACHE_TX_CONTEXT_RESULT_ERROR;
    }

    msr = (msc_t *)apr_pcalloc(r->pool, sizeof(msc_t));
    if (msr == NULL) {
        *failure_reason = "failed to allocate request transaction context";
        return APACHE_TX_CONTEXT_RESULT_ERROR;
    }

    msr->r = r;
    if (!apache_resolve_transaction_id(r, z, &transaction_id,
            failure_reason)) {
        return APACHE_TX_CONTEXT_RESULT_ERROR;
    }
    if (!apache_store_transaction_id(msr, r, transaction_id, failure_reason)) {
        return APACHE_TX_CONTEXT_RESULT_ERROR;
    }

    {
        const msconnector_transaction_profile *profile =
            msconnector_profile_registry_find("apache");
        const char *host_id = r->server != NULL &&
            r->server->server_hostname != NULL
            ? r->server->server_hostname : "apache";
        if (profile == NULL || msconnector_transaction_contract_init(
                &msr->contract, profile, msr->event_transaction_id,
                "apache", host_id,
                msc_config_effective_phase4_mode(&z->common_config) ==
                    MSCONNECTOR_PHASE4_MODE_STRICT
                    ? MSCONNECTOR_TRANSACTION_MODE_STRICT
                    : MSCONNECTOR_TRANSACTION_MODE_SAFE,
                apache_contract_now_ms()) != MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
            *failure_reason = "failed to initialize canonical transaction contract";
            return APACHE_TX_CONTEXT_RESULT_ERROR;
        }
        msr->contract_initialized = 1;
    }

    if (transaction_id != NULL && transaction_id[0] != '\0') {
        /* Validate and copy the request-derived ID through the bounded
         * canonical contract before libModSecurity receives it.  This keeps
         * malformed or oversized request IDs from reaching the native engine
         * and avoids an unregistered native allocation on contract failure. */
        modsecurity_transaction_id = apr_pstrdup(r->pool,
            msr->event_transaction_id);
        if (modsecurity_transaction_id == NULL) {
            (void)msconnector_transaction_contract_cleanup(&msr->contract,
                apache_contract_now_ms());
            msr->contract_initialized = 0;
            *failure_reason = "failed to allocate native transaction identifier";
            return APACHE_TX_CONTEXT_RESULT_ERROR;
        }
        msr->t = msc_new_transaction_with_id(msc_apache->modsec,
            z->rules_set, modsecurity_transaction_id, (void *)r);
    } else {
        msr->t = msc_new_transaction(msc_apache->modsec,
            z->rules_set, (void *)r);
    }
    if (msr->t == NULL)
    {
        (void)msconnector_transaction_contract_cleanup(&msr->contract,
            apache_contract_now_ms());
        msr->contract_initialized = 0;
        *failure_reason = "failed to create native ModSecurity transaction";
        return APACHE_TX_CONTEXT_RESULT_ERROR;
    }

    msr->owner_request = r;
    store_tx_context(msr, r);
    apr_pool_cleanup_register(r->pool, msr,
        msc_cleanup_request_transaction, apr_pool_cleanup_null);

    *out = msr;
    return APACHE_TX_CONTEXT_RESULT_READY;
}


/**
 * Retrieves a previously stored transaction context by
 * looking at the main request, and the previous requests.
 */
static msc_t *retrieve_tx_context(request_rec *r) {
    msc_t *msr = NULL;
    request_rec *rx = NULL;

    /* Look in the current request first. */
    msr = apache_request_context(r);
    if (msr != NULL)
    {
        msr->r = r;
        return msr;
    }

    /* If this is a subrequest then look in the main request. */
    if (r->main != NULL)
    {
        msr = apache_request_context(r->main);
        if (msr != NULL)
        {
            msr->r = r;
            return msr;
        }
    }

    /* If the request was redirected then look in the previous requests. */
    rx = r->prev;
    while (rx != NULL)
    {
        msr = apache_request_context(rx);
        if (msr != NULL)
        {
            msr->r = r;
            return msr;
        }
        rx = rx->prev;
    }

    return NULL;
}

static int apache_fail_closed_with_cause(request_rec *r, const char *operation,
    msconnector_transaction_error_class cause)
{
    msc_t *msr = r == NULL ? NULL : retrieve_tx_context(r);

    (void)apache_record_failure(msr, r, cause);
    if (r != NULL) {
        ap_log_rerror(APLOG_MARK, APLOG_ERR | APLOG_NOERRNO, 0, r,
            "ModSecurity: operation failed: %s",
            operation == NULL ? "unknown" : operation);
        if (r->connection != NULL) {
            r->connection->keepalive = AP_CONN_CLOSE;
        }
    }
    return HTTP_INTERNAL_SERVER_ERROR;
}

static int apache_fail_closed(request_rec *r, const char *operation)
{
    return apache_fail_closed_with_cause(r, operation,
        MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR);
}

static int apache_native_failed(request_rec *r, const char *operation)
{
    return apache_fail_closed_with_cause(r, operation,
        MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE);
}


/* ap_internal_redirect() runs quick handlers before request processing and
 * before ap_invoke_handler(). Refuse unsafe redirected requests here so a
 * target quick handler cannot perform side effects before the normal handler
 * guard has a chance to run. */
static int hook_phase4_redirect_quick_handler(request_rec *r, int lookup)
{
    msc_t *msr = NULL;

    (void)lookup;
    if (r == NULL || r->main != NULL || r->prev == NULL)
    {
        return DECLINED;
    }
    msr = retrieve_tx_context(r);
    if (msr == NULL)
    {
        return DECLINED;
    }
    if (apache_phase4_redirect_is_terminal_error_emission(msr, r))
    {
        return DECLINED;
    }
    apache_phase4_fail_normal_redirect(msr, r,
        "request transaction cannot be safely rebound to the target URI");
    return DONE;
}


/* insert_filter is void, so sealing and aborting a connection there does not
 * stop ap_run_handler(). This hook is the final guard for paths that enter
 * ap_invoke_handler() without first reaching the quick-handler hook. */
static int hook_phase4_redirect_handler(request_rec *r)
{
    msc_t *msr = NULL;

    if (r == NULL || r->main != NULL || r->prev == NULL)
    {
        return DECLINED;
    }
    msr = retrieve_tx_context(r);
    if (msr == NULL)
    {
        return DECLINED;
    }
    if (apache_phase4_redirect_is_terminal_error_emission(msr, r))
    {
        return DECLINED;
    }
    if (msr->response_phase4_terminal_output !=
        MSC_PHASE4_TERMINAL_OUTPUT_SEALED)
    {
        apache_phase4_fail_normal_redirect(msr, r,
            "request transaction cannot be safely rebound to the target URI");
    }
    return DONE;
}


static int msc_hook_pre_config(apr_pool_t *mp, apr_pool_t *mp_log,
    apr_pool_t *mp_temp)
{
    void *data = NULL;
    const char *key = "modsecurity-pre-config-init-flag";

    (void)mp_log;
    (void)mp_temp;

    if (apr_pool_userdata_get(&data, key, mp) != APR_SUCCESS) {
        return HTTP_INTERNAL_SERVER_ERROR;
    }
    if (data != NULL) {
        return msc_apache != NULL && msc_apache->modsec != NULL
            ? OK : HTTP_INTERNAL_SERVER_ERROR;
    }
    if (msc_apache_init(mp) != 0) {
        ap_log_error(APLOG_MARK, APLOG_STARTUP, 0, NULL,
            "ModSecurity: Failed to initialise.");
        return HTTP_INTERNAL_SERVER_ERROR;
    }
    /* An unsuccessful initialization must not mark the next pre-config call
     * successful. APR status values are not native byte-append results. */
    if (apr_pool_userdata_set((const void *)1, key,
            apr_pool_cleanup_null, mp) != APR_SUCCESS) {
        (void)msc_apache_cleanup();
        return HTTP_INTERNAL_SERVER_ERROR;
    }
    return OK;
}


static int msc_hook_post_config(apr_pool_t *mp, apr_pool_t *mp_log,
    apr_pool_t *mp_temp, server_rec *s)
{
    void *data = NULL;
    const char *key = "modsecurity-post-config-init-flag";
    int first_time = 0;

    (void)mp;
    (void)mp_log;
    (void)mp_temp;

    /* Figure out if we are here for the first time */
    apr_pool_userdata_get(&data, key, s->process->pool);
    if (data == NULL)
    {
        apr_pool_userdata_set((const void *) 1, key,
            apr_pool_cleanup_null, s->process->pool);
        first_time = 1;
    }

    if (!first_time)
    {
        return OK;
    }

    // Code to run only at the very first call.
    ap_log_error(APLOG_MARK, APLOG_NOTICE | APLOG_NOERRNO, 0, s,
                "ModSecurity: %s configured.", MSC_APACHE_CONNECTOR);

    return OK;
}



static int hook_connection_early(conn_rec *conn)
{
    (void)conn;
    // At this point there isn't a request_rec attached to the request,
    // therefore we can't create the config yet, lets wait till next phase.

    return DECLINED;
}


#if AP_SERVER_MAJORVERSION_NUMBER > 1 && AP_SERVER_MINORVERSION_NUMBER < 3
static const char *msc_apache_client_ip(const request_rec *r)
{
    return r->connection->remote_ip;
}


static int msc_apache_client_port(const request_rec *r)
{
    return r->connection->remote_addr->port;
}
#else
static const char *msc_apache_client_ip(const request_rec *r)
{
    if (r->useragent_ip != NULL) {
        return r->useragent_ip;
    }

    return r->connection->client_ip;
}


static int msc_apache_client_port(const request_rec *r)
{
    if (r->useragent_addr != NULL) {
        return r->useragent_addr->port;
    }

    if (r->connection->client_addr != NULL) {
        return r->connection->client_addr->port;
    }

    return 0;
}
#endif


/**
 * Initial request processing, executed immediatelly after
 * Apache receives the request headers. This function wil create
 * a transaction context.
 */
static int hook_request_early(request_rec *r) {
    (void)r;
#ifdef REQUEST_EARLY
    /* This function needs to run only once per transaction
     * (i.e. subrequests and redirects are excluded).
     */
    if ((r->main != NULL) || (r->prev != NULL)) {
        return DECLINED;
    }
#endif

    /* Initialise transaction context and
     * create the initial configuration.
     */
#ifdef REQUEST_EARLY
#error "Request Early is not ready for v3 yet."
    {
        apache_tx_context_result context_result;
        const char *context_failure =
            "request transaction context construction failed";

        context_result = create_tx_context(r, &msr, &context_failure);
        if (context_result == APACHE_TX_CONTEXT_RESULT_DISABLED) {
            return DECLINED;
        }
        if (context_result != APACHE_TX_CONTEXT_RESULT_READY || msr == NULL) {
            return apache_fail_closed(r, context_failure);
        }
    }
#endif

#ifndef LATE_CONNECTION_PROCESS
#error "Currently in v3 connection can only be processed late."
    if (msc_process_connection(msr->t, client_ip,
            client_port,
            msc_apache_local_address(r),
            msc_apache_local_port(r)) != 1)
    {
        return apache_native_failed(r, "msc_process_connection");
    }

    it = process_intervention(msr->t, r);
    if (it != N_INTERVENTION_STATUS)
    {
        return it;
    }
#endif

#ifdef REQUEST_EARLY
    it = process_request_headers(r, msr);
    if (it != N_INTERVENTION_STATUS)
    {
        return it;
    }
#endif

    return DECLINED;
}

/**
 * Invoked as the first hook in the handler chain, this function
 * executes the second phase of ModSecurity request processing.
 */
static int hook_request_late(request_rec *r)
{
    msc_t *msr = NULL;
#ifndef REQUEST_EARLY
    apache_tx_context_result context_result;
    const char *context_failure = "request transaction context construction failed";
#endif
    int it;
    const char *client_ip = msc_apache_client_ip(r);
    int client_port = msc_apache_client_port(r);

    /* This function needs to run only once per transaction
     * (i.e. subrequests and redirects are excluded).
     */
    if ((r->main != NULL) || (r->prev != NULL))
    {
        return DECLINED;
    }

    /* Find the transaction context and make sure
     * we are supposed to proceed.
     */
#ifdef REQUEST_EARLY
    msr = retrieve_tx_context(r);
#else
    context_result = create_tx_context(r, &msr, &context_failure);
#endif
    if (msr == NULL)
    {
#ifndef REQUEST_EARLY
        if (context_result == APACHE_TX_CONTEXT_RESULT_DISABLED) {
            return DECLINED;
        }
        return apache_fail_closed(r, context_failure);
#else
        /* If we can't find the context that probably means it's
         * a subrequest that was not initiated from the outside.
         */
        return DECLINED;
#endif
    }

#ifdef LATE_CONNECTION_PROCESS
    if (msc_process_connection(msr->t, client_ip,
            client_port,
            msc_apache_local_address(r),
            msc_apache_local_port(r)) != 1)
    {
        return apache_native_failed(r, "msc_process_connection");
    }

    it = process_intervention(msr->t, r);
    if (it != N_INTERVENTION_STATUS)
    {
        return it;
    }
#endif

#ifndef REQUEST_EARLY
    it = process_request_headers(r, msr);
    if (it != N_INTERVENTION_STATUS)
    {
        return it;
    }
#endif

    /* No-body requests have no input EOS to drive the filter. Complete P2
     * here. hook_hold_request_body() completes it for requests with a body. */
    if (!ap_request_has_body(r))
    {
        it = msc_finalize_request_body(msr, r);
        if (it != N_INTERVENTION_STATUS)
        {
            return it;
        }
    }

    return DECLINED;
}


/*
 * Decide Phase 2 before any handler runs, so that a denied request reaches
 * neither a backend nor a script. The insert_filter hook has already attached
 * MODSECURITY_IN, which inspects the body while it is read here.
 */
static int hook_hold_request_body(request_rec *r)
{
    const msc_t *msr;

    /* The same requests as in hook_request_late(). */
    if (r->main != NULL || r->prev != NULL || !ap_request_has_body(r))
    {
        return DECLINED;
    }
    msr = retrieve_tx_context(r);
    if (msr == NULL || msr->request_body_processed)
    {
        return DECLINED;
    }
    return msc_hold_request_body(msr, r);
}


/**
 * Invoked at the end of each transaction. Audit is one attempt, including
 * re-entrant native callbacks. It cannot replace HTTP status or Location.
 */
static int hook_log_transaction(request_rec *r)
{
    msc_t *msr = retrieve_tx_context(r);

    if (msr == NULL) {
        return DECLINED;
    }
    if (msr->intervention.logging_attempted) {
        return msr->intervention.logging_failed
            ? HTTP_INTERNAL_SERVER_ERROR : DECLINED;
    }
    msr->intervention.logging_attempted = 1;
    /* Until every stage succeeds, re-entry sees failure rather than a
     * half-completed successful audit. */
    msr->intervention.logging_failed = 1;
    if (msr->t == NULL) {
        return apache_fail_closed_with_cause(r, "missing audit transaction",
            MSCONNECTOR_TRANSACTION_ERROR_ENGINE_UNAVAILABLE);
    }
    if (!msr->contract_initialized || !msc_apache_contract_finish(msr)) {
        (void)apache_fail_closed_with_cause(r, "canonical audit completion",
            MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE);
    } else {
        msr->intervention.logging_failed = 0;
    }
    if (msc_update_status_code(msr->t, r->status) != 1) {
        msr->intervention.logging_failed = 1;
        return apache_native_failed(r, "msc_update_status_code");
    }
    if (msc_process_logging(msr->t) != 1) {
        msr->intervention.logging_failed = 1;
        return apache_native_failed(r, "msc_process_logging");
    }
    return msr->intervention.logging_failed
        ? HTTP_INTERNAL_SERVER_ERROR : DECLINED;
}


/**
 * Invoked right before request processing begins. This is
 * when we need to decide if we want to hook into the output
 * filter chain.
 */
static void hook_insert_filter(request_rec *r)
{
    msc_t *msr = NULL;

    /* Find the transaction context first. */
    msr = retrieve_tx_context(r);
    if (msr == NULL)
    {
        return;
    }

    /* A subrequest must not share the primary response lifecycle. */
    if (r->main != NULL)
    {
        return;
    }

    /* Apache internal redirects preserve protocol filters but replace the
     * resource/content chain and request target. The native transaction has
     * already processed the source URI, request headers, and body; the C API
     * cannot rewind or safely rebind it to the target request. Reattaching
     * MODSECURITY_OUT would therefore evaluate target response bytes against
     * stale request variables or a stale RulesSet. Fail closed for every
     * normal redirect. Apache's own synchronous ErrorDocument is the only
     * exception: it is a bounded terminal emission already protected by the
     * existing protocol guard while it is EMITTING. */
    if (r->prev != NULL)
    {
        if (!apache_phase4_redirect_is_terminal_error_emission(msr, r))
        {
            apache_phase4_fail_normal_redirect(msr, r,
                "request transaction cannot be safely rebound to the target URI");
        }
        return;
    }

#if 1
    /* An internal redirect, including a local ErrorDocument, inherits the
     * primary transaction but must never re-enter its already terminal P2
     * input filter. Attach MODSECURITY_IN only after redirect exclusion. */
    ap_add_input_filter("MODSECURITY_IN", msr, r, r->connection);
#endif


    /* Keep a terminal Phase-4 guard in the protocol chain as well as the
     * body filter in the content chain. Apache discards resource filters when
     * it emits an error response, while the protocol guard remains attached
     * to this request and seals invalid later producer output. */
    if (ap_add_output_filter("MODSECURITY_PHASE4_GUARD", msr, r,
            r->connection) == NULL)
    {
        ap_log_rerror(APLOG_MARK, APLOG_ERR | APLOG_NOERRNO, 0, r,
            "ModSecurity: unable to install the mandatory Phase 4 terminal guard; aborting request");
        r->connection->aborted = 1;
        return;
    }
    if (ap_add_output_filter("MODSECURITY_OUT", msr, r,
            r->connection) == NULL)
    {
        /* The protocol guard alone cannot perform the Phase-4 body decision.
         * Keep it sealed and fail closed rather than allowing an unavailable
         * content filter to turn the response path into an uninspected pass. */
        msr->response_phase4_gate_failed = 1;
        msr->response_phase4_terminal_output =
            MSC_PHASE4_TERMINAL_OUTPUT_SEALED;
        ap_log_rerror(APLOG_MARK, APLOG_ERR | APLOG_NOERRNO, 0, r,
            "ModSecurity: unable to install the mandatory Phase 4 content filter; aborting request");
        r->connection->keepalive = AP_CONN_CLOSE;
        r->connection->aborted = 1;
        return;
    }
}


static int apache_emit_phase1_intervention_event(msc_t *msr, request_rec *r,
    int intervention_status, const char *reason)
{
    apache_intervention_event_input event_input;
    const char *action = msc_apache_contract_intervention_action(msr);

    event_input.event_name = "phase1_intervention";
    event_input.phase = MSCONNECTOR_PHASE_REQUEST_HEADERS;
    event_input.wanted = action;
    event_input.actual = action;
    event_input.reason = reason;
    event_input.original_status = r->status;
    event_input.response_already_committed = 0;
    if (apache_emit_intervention_event(msr, r, &event_input) !=
        MSCONNECTOR_ERROR_NONE) {
        return HTTP_INTERNAL_SERVER_ERROR;
    }
    return intervention_status;
}


static int process_request_headers(request_rec *r, msc_t *msr) {
    if (r->unparsed_uri != NULL &&
        strlen(r->unparsed_uri) >= MSCONNECTOR_TRANSACTION_CONTRACT_URI_SIZE) {
        (void)msc_apache_contract_fail(msr,
            MSCONNECTOR_TRANSACTION_ERROR_PROTOCOL);
        apache_emit_contract_failure_event(msr, r,
            MSCONNECTOR_PHASE_REQUEST_HEADERS,
            MSCONNECTOR_TRANSACTION_ERROR_PROTOCOL,
            HTTP_REQUEST_URI_TOO_LARGE);
        ap_log_rerror(APLOG_MARK, APLOG_INFO | APLOG_NOERRNO, 0, r,
            "ModSecurity: request URI exceeds the canonical metadata limit");
        return HTTP_REQUEST_URI_TOO_LARGE;
    }

    /* P1 begins before URI processing because URI interventions are part of
     * the request-header phase. This binds a terminal URI intervention to
     * bounded request metadata rather than leaving a partial transaction. */
    if (!msc_apache_contract_record_request_metadata(msr, r)) {
        (void)msc_apache_contract_fail(msr,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR);
        apache_emit_contract_failure_event(msr, r,
            MSCONNECTOR_PHASE_REQUEST_HEADERS,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR,
            HTTP_INTERNAL_SERVER_ERROR);
        ap_log_rerror(APLOG_MARK, APLOG_ERR | APLOG_NOERRNO, 0, r,
            "ModSecurity: invalid canonical P1 request metadata");
        return HTTP_INTERNAL_SERVER_ERROR;
    }
    if (!msc_apache_contract_begin(msr, MSCONNECTOR_PHASE_REQUEST_HEADERS)) {
        (void)msc_apache_contract_fail(msr,
            MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE);
        apache_emit_contract_failure_event(msr, r,
            MSCONNECTOR_PHASE_REQUEST_HEADERS,
            MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE,
            HTTP_INTERNAL_SERVER_ERROR);
        ap_log_rerror(APLOG_MARK, APLOG_ERR | APLOG_NOERRNO, 0, r,
            "ModSecurity: invalid canonical P1 transition");
        return HTTP_INTERNAL_SERVER_ERROR;
    }

    /* process uri */
    {
        int it;
        int offset = (r->protocol != NULL
            && r->protocol[0] == 'H'
            && r->protocol[1] != '\0'
            && r->protocol[2] != '\0'
            && r->protocol[3] != '\0'
            && r->protocol[4] != '\0'
            && r->protocol[5] != '\0') ? 5 : 0;

        if (r->protocol == NULL) {
            return apache_fail_closed(r, "missing request protocol");
        }
        msr->native_event_phase = MSCONNECTOR_PHASE_REQUEST_HEADERS;
        msr->native_event_phase_active = 1;
        if (msc_process_uri(msr->t, msc_apache_request_target(r), r->method,
                r->protocol + offset) != 1)
        {
            msr->native_event_phase_active = 0;
            return apache_native_failed(r, "msc_process_uri");
        }
        msr->native_event_phase_active = 0;
        it = process_intervention(msr->t, r);
        if (it != N_INTERVENTION_STATUS)
        {
            if (!msc_apache_contract_record_intervention_decision(msr)) {
                (void)msc_apache_contract_fail(msr,
                    MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE);
                apache_emit_contract_failure_event(msr, r,
                    MSCONNECTOR_PHASE_REQUEST_HEADERS,
                    MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE,
                    HTTP_INTERNAL_SERVER_ERROR);
                ap_log_rerror(APLOG_MARK, APLOG_ERR | APLOG_NOERRNO, 0, r,
                    "ModSecurity: could not record canonical URI intervention decision");
                return HTTP_INTERNAL_SERVER_ERROR;
            }
            return apache_emit_phase1_intervention_event(msr, r, it,
                "request_uri_before_request_headers");
        }
    }

    /* add request headers */
    {
        const apr_array_header_t *arr = NULL;
        const apr_table_entry_t *te = NULL;
        int it;

        arr = apr_table_elts(r->headers_in);
        te = (apr_table_entry_t *)arr->elts;
        for (int i = 0; i < arr->nelts; i++)
        {
            const char *key = te[i].key;
            const char *val = te[i].val;
            /* Apache owns immutable NUL-terminated table strings while the
             * libmodsecurity C API declares the same header bytes as
             * unsigned. Keep the ownership and byte boundary explicit. */
            const unsigned char *key_bytes = (const unsigned char *)key;
            const unsigned char *val_bytes = (const unsigned char *)val;
            if (msc_add_request_header(msr->t, key_bytes, val_bytes) != 1)
            {
                return apache_native_failed(r, "msc_add_request_header");
            }
        }
        msr->native_event_phase = MSCONNECTOR_PHASE_REQUEST_HEADERS;
        msr->native_event_phase_active = 1;
        if (msc_process_request_headers(msr->t) != 1)
        {
            msr->native_event_phase_active = 0;
            return apache_native_failed(r, "msc_process_request_headers");
        }
        msr->native_event_phase_active = 0;

        it = process_intervention(msr->t, r);
        if (it != N_INTERVENTION_STATUS)
        {
            /* A failed native collector must not complete the phase or enter
             * the rule event path. Keep any previously established cause. */
            if (msr->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE) {
                return apache_native_failed(r, "request-header intervention");
            }
            if (!msc_apache_contract_complete(msr,
                    MSCONNECTOR_PHASE_REQUEST_HEADERS)) {
                return apache_fail_closed_with_cause(r, "canonical P1 completion",
                    MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE);
            }
            if (!msc_apache_contract_record_intervention_decision(msr)) {
                (void)msc_apache_contract_fail(msr,
                    MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE);
                apache_emit_contract_failure_event(msr, r,
                    MSCONNECTOR_PHASE_REQUEST_HEADERS,
                    MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE,
                    HTTP_INTERNAL_SERVER_ERROR);
                ap_log_rerror(APLOG_MARK, APLOG_ERR | APLOG_NOERRNO, 0, r,
                    "ModSecurity: could not record canonical P1 intervention decision");
                return HTTP_INTERNAL_SERVER_ERROR;
            }
            return apache_emit_phase1_intervention_event(msr, r, it,
                "request_headers_before_handler");
        }
    }

    if (!msc_apache_contract_complete(msr,
            MSCONNECTOR_PHASE_REQUEST_HEADERS)) {
        (void)msc_apache_contract_fail(msr,
            MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE);
        apache_emit_contract_failure_event(msr, r,
            MSCONNECTOR_PHASE_REQUEST_HEADERS,
            MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE,
            HTTP_INTERNAL_SERVER_ERROR);
        ap_log_rerror(APLOG_MARK, APLOG_ERR | APLOG_NOERRNO, 0, r,
            "ModSecurity: invalid canonical P1 completion");
        return HTTP_INTERNAL_SERVER_ERROR;
    }

    return N_INTERVENTION_STATUS;
}



static void msc_register_hooks(apr_pool_t *pool)
{
    (void)pool;
    static const char *const postconfig_beforeme_list[] = {
        "mod_unique_id.c",
        "mod_ssl.c",
        NULL
    };

    static const char *const postconfig_afterme_list[] = {
        "mod_fcgid.c",
        "mod_cgid.c",
        NULL
    };

    static const char *const postread_beforeme_list[] = {
        "mod_rpaf.c",
        "mod_rpaf-2.0.c",
        "mod_extract_forwarded.c",
        "mod_extract_forwarded2.c",
        "mod_remoteip.c",
        "mod_custom_header.c",
        "mod_breach_realip.c",
        "mod_breach_trans.c",
        "mod_unique_id.c",
        NULL
    };

    static const char *const postread_afterme_list[] = {
        "mod_log_forensic.c",
        NULL
    };

    static const char *const transaction_afterme_list[] = {
        "mod_log_config.c",
        NULL
    };

    static const char *const fixups_beforeme_list[] = {
        "mod_env.c",
        NULL
    };

    /* Module initialization */
    ap_hook_pre_config(&msc_hook_pre_config, NULL, NULL, APR_HOOK_FIRST);
    ap_hook_post_config(&msc_hook_post_config, postconfig_beforeme_list,
        postconfig_afterme_list, APR_HOOK_REALLY_LAST);


    /* Connection processing hooks - only global configuration. */
    ap_hook_post_read_request(&hook_request_early,
        postread_beforeme_list, postread_afterme_list, APR_HOOK_REALLY_FIRST);

    /* still, we don't have location configuration yet. */
    ap_hook_process_connection(&hook_connection_early, NULL, NULL, APR_HOOK_FIRST);

    ap_hook_fixups(hook_request_late, fixups_beforeme_list, NULL, APR_HOOK_REALLY_FIRST);

    /* Lets add the remaining hooks */
    ap_hook_quick_handler(hook_phase4_redirect_quick_handler, NULL, NULL,
        APR_HOOK_REALLY_FIRST);
    ap_hook_insert_filter(hook_insert_filter, NULL, NULL, APR_HOOK_FIRST);
    ap_hook_handler(hook_phase4_redirect_handler, NULL, NULL,
        APR_HOOK_REALLY_FIRST);
    ap_hook_handler(hook_hold_request_body, NULL, NULL,
        APR_HOOK_REALLY_FIRST);

    /* Logging */
    /* ap_hook_error_log is called for every error log entry that apache writes.
     * may not be necessary in our particular case. Disabling for now.
     *
     * ap_hook_error_log(hook_error_log, NULL, NULL, APR_HOOK_MIDDLE);
     *
     */
    ap_hook_log_transaction(hook_log_transaction, NULL, transaction_afterme_list, APR_HOOK_MIDDLE);

    /* request body */
    ap_register_input_filter("MODSECURITY_IN", input_filter,
        NULL, AP_FTYPE_CONTENT_SET);
    msc_register_request_hold();

    /* response body */
    ap_register_output_filter("MODSECURITY_OUT", output_filter,
        NULL, AP_FTYPE_CONTENT_SET - 3);
    ap_register_output_filter("MODSECURITY_PHASE4_GUARD",
        phase4_terminal_guard_filter, NULL, AP_FTYPE_PROTOCOL);
}



module AP_MODULE_DECLARE_DATA security3_module =
{
    STANDARD20_MODULE_STUFF,
    &msc_hook_create_config_directory,  // Per-directory configuration.
    msc_hook_merge_config_directory,   // Merge handler for per-directory.
    NULL,                              // Per-server conf handler.
    NULL,                              // Merge handler for per-server
                                       // configurations.
    module_directives,
    &msc_register_hooks,
    AP_MODULE_FLAG_NONE
};
