/*
 * SPDX-License-Identifier: Apache-2.0
 *
 * Derived from ModSecurity-nginx
 * (https://github.com/owasp-modsecurity/ModSecurity-nginx) and modified for
 * ModSecurity-conector. Upstream notices below are retained; see
 * licenses/nginx/ORIGIN.md and connectors/nginx/SOURCE_MAP.json.
 */
/*
 * ModSecurity connector for nginx, http://www.modsecurity.org/
 * Copyright (c) 2015 Trustwave Holdings, Inc. (http://www.trustwave.com/)
 * Copyright (c) 2026 OWASP Foundation (http://www.owasp.org/)
 *
 * You may not use this file except in compliance with
 * the License.  You may obtain a copy of the License at
 *
 *     http://www.apache.org/licenses/LICENSE-2.0
 *
 * If any of the files related to licensing are missing or if you have any
 * other questions related to licensing please contact Trustwave Holdings, Inc.
 * directly using the email address security@modsecurity.org.
 *
 */

#include <ngx_config.h>

#ifndef MODSECURITY_DDEBUG
#define MODSECURITY_DDEBUG 0
#endif
#include "ddebug.h"

#include "ngx_http_modsecurity_common.h"
#include "msconnector/event.h"
#include "msconnector/limits.h"
#include "msconnector/native_result.h"
#include "msconnector/rule_id.h"


void
ngx_http_modsecurity_log_rule_match_event(ngx_http_request_t *r,
    enum msconnector_phase phase, const char *rule_id)
{
    msconnector_event event;
    const ngx_http_modsecurity_ctx_t *ctx;
    const ngx_http_modsecurity_conf_t *mcf;
    ngx_http_modsecurity_event_request_metadata_t request_metadata;

    if (r == NULL || !msconnector_rule_id_validate(rule_id)) {
        return;
    }
    ctx = ngx_http_modsecurity_get_module_ctx(r);
    mcf = ngx_http_get_module_loc_conf(r, ngx_http_modsecurity_module);
    if (ctx == NULL || mcf == NULL || mcf->phase4_log_file == NULL ||
        mcf->phase4_log_file->fd == NGX_INVALID_FILE) {
        return;
    }

    request_metadata = ngx_http_modsecurity_event_request_metadata(r);

    /* This callback runs synchronously while the native module is executing
     * request processing.  It records only the rule identifier and host
     * metadata; the `pass` action deliberately reflects a non-disruptive
     * match and is not re-labelled as a deny or log-only intervention. */
    msconnector_event_init(&event);
    event.meta.level = "info";
    event.meta.message_id = "MSCONN_EVENT_RULE_MATCHED";
    event.meta.message = "Non-disruptive ModSecurity rule match observed in native NGINX module.";
    event.meta.event = "request_rule_match";
    event.meta.connector = "nginx";
    event.meta.integration_mode = "native-nginx-http-module";
    event.meta.transaction_id = ctx->event_transaction_id.len > 0U
        ? (const char *)ctx->event_transaction_id.data : "";
    event.decision.phase = phase;
    event.decision.status = MSCONNECTOR_STATUS_OK;
    event.decision.action = "pass";
    event.decision.requested_action = "pass";
    event.decision.actual_action = "pass";
    event.decision.rule_id = rule_id;
    event.decision.reason = "non_disruptive_rule_match";
    event.http.transport_result = "not_observable";
    event.request.method = request_metadata.method;
    event.request.uri = request_metadata.uri;
    event.body.content_type = request_metadata.content_type;

    if (!ngx_http_modsecurity_write_event_jsonl(
            r, mcf, &event,
            "modsecurity native rule-match event serialization failed",
            "modsecurity native rule-match log write failed")) {
        return;
    }
}


void
ngx_http_modsecurity_log(void *log, const void* data)
{
    char rule_id[MSCONNECTOR_MAX_RULE_ID_LENGTH + 1U];
    const char *msg;
    ngx_http_request_t *r;
    const ngx_http_modsecurity_ctx_t *ctx;
    const ngx_http_modsecurity_conf_t *mcf;

    if (log == NULL || data == NULL) {
        return;
    }
    msg = (const char *) data;
    ctx = (const ngx_http_modsecurity_ctx_t *)log;
    r = ctx->r;
    if (r == NULL || r->connection == NULL || r->connection->log == NULL) {
        return;
    }
    mcf = ctx->lifetime.conf;
    if (mcf == NULL) {
        return;
    }
    rule_id[0] = '\0';
    if (ctx != NULL && ctx->native_event_phase_active &&
        (ctx->native_event_phase == MSCONNECTOR_PHASE_REQUEST_HEADERS ||
         ctx->native_event_phase == MSCONNECTOR_PHASE_REQUEST_BODY) &&
        msconnector_rule_id_extract_from_message(msg, rule_id,
            sizeof(rule_id)) > 0) {
        ngx_http_modsecurity_log_rule_match_event(r,
            ctx->native_event_phase, rule_id);
    }

    if (mcf->common_config.use_error_log != MSCONNECTOR_BOOL_ON) {
        return;
    }
    ngx_log_error(NGX_LOG_INFO, r->connection->log, 0, "%s", msg);
}


static ngx_int_t
ngx_http_modsecurity_logging_failure(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx,
    msconnector_transaction_error_class cause, const char *message)
{
    ctx->native_logging_failed = 1;
    if (ctx->contract_initialized &&
        ctx->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        (void)msconnector_transaction_contract_fail(&ctx->contract, cause, 0U);
    }
    /* Do not recurse through the failed native audit sink or attempt a new
     * HTTP response from the logging phase. Earlier causes remain intact. */
    ngx_log_error(NGX_LOG_ERR, r->connection->log, 0, "%s", message);
    (void)ngx_http_modsecurity_log_technical_failure(r, ctx,
        MSCONNECTOR_PHASE_LOGGING,
        ctx->contract_initialized ? ctx->contract.error_class : cause, 0);
    return NGX_ERROR;
}

/* Record the actual unfinished host read before Common finish classifies a
 * missing EOS as a phase-sequence error. Host receive timeout is distinct from
 * the native engine-call timeout handled by the phase budget. */
static void
ngx_http_modsecurity_log_request_body_transport(ngx_http_modsecurity_ctx_t *ctx)
{
    ngx_http_request_t *r = ctx->r;
    const ngx_http_modsecurity_conf_t *mcf = ctx->lifetime.conf;
    ngx_http_modsecurity_event_request_metadata_t metadata;
    msconnector_event event;
    ngx_uint_t host_status;
    int timed_out;

    if (!ctx->contract_initialized || !ctx->body_requested ||
        ctx->request_body_processed || r->request_body == NULL ||
        r->request_body->rest <= 0 || r->connection->read == NULL ||
        ctx->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        return;
    }
    host_status = r->err_status ? r->err_status : r->headers_out.status;
    timed_out = r->connection->timedout || r->connection->read->timedout;
    if (!((timed_out && host_status == NGX_HTTP_REQUEST_TIME_OUT) ||
          ((r->connection->error || r->connection->read->eof) &&
           host_status == NGX_HTTP_BAD_REQUEST))) {
        return;
    }
    if (msconnector_transaction_contract_cancel(&ctx->contract, 0, 0U) !=
        MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        return;
    }
    if (mcf == NULL || mcf->phase4_log_file == NULL ||
        mcf->phase4_log_file->fd == NGX_INVALID_FILE) {
        return;
    }
    metadata = ngx_http_modsecurity_event_request_metadata(r);
    msconnector_event_init(&event);
    event.meta.event = "client_cancelled";
    event.meta.message_id = "MSCONN_REQUEST_BODY_CANCELLED";
    event.meta.message = "Native host request body read ended before EOS.";
    event.meta.connector = "nginx";
    event.meta.integration_mode = "native-nginx-http-module";
    event.meta.transaction_id = (const char *)ctx->event_transaction_id.data;
    event.decision.phase = MSCONNECTOR_PHASE_REQUEST_BODY;
    event.decision.status = MSCONNECTOR_STATUS_ERROR;
    event.decision.reason = timed_out ? "host_request_body_timeout" : "host_request_body_disconnect";
    event.http.http_status = (int)host_status;
    event.http.transport_result = timed_out ? "timeout" : "client_disconnected";
    event.flags.timeout_stage = timed_out ? "request_body" : NULL;
    event.flags.client_disconnected = !timed_out;
    event.flags.cancelled = 1;
    event.flags.body_started = ctx->request_body_bytes_seen > 0U;
    event.flags.eos_seen = 0;
    event.request.method = metadata.method;
    event.request.uri = metadata.uri;
    event.body.content_type = metadata.content_type;
    event.body.bytes_seen = ctx->request_body_bytes_seen;
    event.body.bytes_inspected = ctx->request_body_bytes_seen;
    (void)ngx_http_modsecurity_write_event_jsonl(r, mcf, &event,
        "modsecurity request transport event serialization failed",
        "modsecurity request transport log write failed");
}

/* An interrupted response has no host EOS: run native P4 on the bytes
 * already supplied before audit, without applying an intervention to the
 * committed response or claiming a completed canonical body inspection. */
static ngx_int_t
ngx_http_modsecurity_audit_incomplete_response(ngx_http_modsecurity_ctx_t *ctx)
{
    ngx_http_request_t *r = ctx->r;
    const ngx_http_modsecurity_conf_t *mcf = ctx->lifetime.conf;
    ngx_http_modsecurity_pcre_pool_snapshot_t old_pool;
    ngx_http_modsecurity_engine_call_budget budget;
    struct timespec start;
    struct timespec end;
    ModSecurityIntervention intervention;
    int result;
    int native_result;
    int timing;

    if (r != r->main || !ctx->response_headers_forwarded ||
        !ctx->response_headers_seen || ctx->no_response_body ||
        ctx->phase4_processed || ctx->intervention_triggered ||
        ctx->request_policy_superseded ||
        ctx->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        return NGX_OK;
    }
    ctx->phase4_processed = 1;
    ctx->response_body_truncated = 1;
    if (mcf == NULL || mcf->engine_call_budget_ms == NGX_CONF_UNSET_UINT ||
        (mcf->engine_call_budget_ms != 0U &&
         clock_gettime(CLOCK_MONOTONIC, &start) != 0) ||
        ngx_http_modsecurity_engine_budget_begin(&budget,
            (uint64_t)mcf->engine_call_budget_ms,
            mcf->engine_call_budget_ms == 0U ? NULL : &start) < 0) {
        return NGX_ERROR;
    }

    old_pool = ngx_http_modsecurity_pcre_malloc_init(ctx->lifetime.pool);
    ctx->native_event_phase = MSCONNECTOR_PHASE_RESPONSE_BODY;
    ctx->native_event_phase_active = 1;
    native_result = msc_process_response_body(ctx->modsec_transaction);
    ctx->native_event_phase_active = 0;
    ngx_http_modsecurity_pcre_malloc_done(old_pool);
    if (budget.enabled && clock_gettime(CLOCK_MONOTONIC, &end) != 0) {
        timing = -1;
    } else {
        timing = ngx_http_modsecurity_engine_budget_finish(&budget,
            budget.enabled ? &end : NULL);
    }

    /* Consume the pending intervention so the logging rules can run. This
     * is audit-only and never updates the original response's status. */
    ngx_memzero(&intervention, sizeof(intervention));
    intervention.status = 200;
    result = msc_intervention(ctx->modsec_transaction, &intervention);
    if (result == 1 && intervention.disruptive) {
        if (mcf->common_config.use_error_log == MSCONNECTOR_BOOL_ON) {
            ngx_log_error(NGX_LOG_ERR, r->connection->log, 0, "%s",
                intervention.log != NULL ? intervention.log :
                    "(no log message was specified)");
        }
        ngx_log_error(NGX_LOG_WARN, r->connection->log, 0,
            "ModSecurity: incomplete response inspected during audit; intervention not applied");
    }
    msc_intervention_cleanup(&intervention);
    if (!msconnector_native_phase_succeeded(native_result) ||
        (result != 0 && result != 1) || timing < 0 || timing == 2) {
        if (timing == 2 && msconnector_native_phase_succeeded(native_result)) {
            (void)msconnector_transaction_contract_fail(&ctx->contract,
                MSCONNECTOR_TRANSACTION_ERROR_ENGINE_TIMEOUT, 0U);
        }
        return NGX_ERROR;
    }
    /* Leave Common's missing host EOS visible to its ordinary finish.
     * No normal phase4_completion event is generated for this audit. */
    return NGX_OK;
}

ngx_int_t
ngx_http_modsecurity_log_context(ngx_http_modsecurity_ctx_t *ctx)
{
    ngx_http_modsecurity_pcre_pool_snapshot_t old_pool;
    ngx_http_request_t *r;
    int result;
    int contract_valid = 1;

    if (ctx == NULL || ctx->r == NULL || ctx->r->connection == NULL ||
        ctx->lifetime.pool == NULL) {
        return NGX_ERROR;
    }
    r = ctx->r;
    if (ctx->logged) {
        return ctx->native_logging_failed ? NGX_ERROR : NGX_OK;
    }

    /* Claim the one attempt before native callbacks can re-enter. Pending
     * completion is not a successful audit record. */
    ctx->logged = 1;
    ctx->native_logging_failed = 1;
    if (ctx->modsec_transaction == NULL) {
        return ngx_http_modsecurity_logging_failure(r, ctx,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR,
            "ModSecurity: native logging transaction is unavailable");
    }
    ngx_http_modsecurity_log_request_body_transport(ctx);
    if (ngx_http_modsecurity_audit_incomplete_response(ctx) != NGX_OK) {
        contract_valid = 0;
        (void)ngx_http_modsecurity_logging_failure(r, ctx,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE,
            "ModSecurity: incomplete response audit processing failed");
    }
    if (ctx->contract_initialized &&
        msconnector_transaction_contract_finish(&ctx->contract, 0U) !=
            MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        contract_valid = 0;
        (void)ngx_http_modsecurity_logging_failure(r, ctx,
            MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE,
            "ModSecurity: canonical transaction completed with an invalid phase sequence");
    }

    /* Still allow the native audit epilogue to record a prior phase failure.
     * Its success cannot repair a failed canonical completion. */
    old_pool = ngx_http_modsecurity_pcre_malloc_init(ctx->lifetime.pool);
    result = msc_process_logging(ctx->modsec_transaction);
    ngx_http_modsecurity_pcre_malloc_done(old_pool);
    if (!msconnector_native_phase_succeeded(result)) {
        return ngx_http_modsecurity_logging_failure(r, ctx,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE,
            "ModSecurity: native logging phase processing failed");
    }
    if (!contract_valid) {
        return NGX_ERROR;
    }
    ctx->native_logging_failed = 0;
    return NGX_OK;
}

/* Audit every owner from this request, including transactions superseded by
 * a different target policy. Cleanup independently provides the fallback. */
ngx_int_t
ngx_http_modsecurity_log_handler(ngx_http_request_t *r)
{
    return ngx_http_modsecurity_log_request_contexts(r);
}
