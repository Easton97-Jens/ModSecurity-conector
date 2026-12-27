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
#include "connectors/profile_registry.h"

#include "ngx_http_modsecurity_common.h"
#include "ngx_http_modsecurity_response_body_limit.h"
#include "ngx_http_modsecurity_cleanup_observation.h"
#include "msconnector/config.h"
#include "msconnector/config_parser.h"
#include "msconnector/directive_adapter.h"
#include "msconnector/directive_spec.h"
#include "msconnector/directives.h"
#include "msconnector/intervention.h"
#include "msconnector/options.h"
#include "msconnector/rule_id.h"
#include "stdio.h"
#include <ctype.h>
#include <inttypes.h>
#include <ngx_core.h>
#include <ngx_http.h>

#ifdef _MSC_VER
#define strdup _strdup
#endif

static ngx_int_t ngx_http_modsecurity_init(ngx_conf_t *cf);
static void *ngx_http_modsecurity_create_main_conf(ngx_conf_t *cf);
static char *ngx_http_modsecurity_init_main_conf(ngx_conf_t *cf, void *conf);
static void *ngx_http_modsecurity_create_conf(ngx_conf_t *cf);
static char *ngx_http_modsecurity_merge_conf(ngx_conf_t *cf, void *parent, void *child);
static void ngx_http_modsecurity_cleanup_instance(void *data);
static void ngx_http_modsecurity_cleanup_rules(void *data);
static void ngx_http_modsecurity_cleanup_phase4_log(void *data);
static char *ngx_conf_set_phase4_mode(ngx_conf_t *cf, ngx_command_t *cmd, void *conf);
static char *ngx_conf_set_phase4_log(ngx_conf_t *cf, ngx_command_t *cmd, void *conf);
static char *ngx_conf_set_engine_call_budget(ngx_conf_t *cf, ngx_command_t *cmd, void *conf);
static char *ngx_conf_set_common_flag_slot(ngx_conf_t *cf, ngx_command_t *cmd, void *conf);
static int ngx_http_modsecurity_process_redirect_intervention(
    ngx_http_request_t *r, ngx_http_modsecurity_ctx_t *ctx,
    const ModSecurityIntervention *intervention);
static int ngx_http_modsecurity_process_status_intervention(
    ngx_http_request_t *r, ngx_http_modsecurity_ctx_t *ctx,
    const ModSecurityIntervention *intervention, ngx_int_t early_log);
static ngx_int_t ngx_http_modsecurity_contract_record_intervention(
    ngx_http_request_t *r, ngx_http_modsecurity_ctx_t *ctx,
    const ModSecurityIntervention *intervention);

int ngx_http_modsecurity_contract_begin(ngx_http_modsecurity_ctx_t *ctx,
    enum msconnector_phase phase)
{
    if (ctx == NULL || !ctx->contract_initialized)
        return NGX_ERROR;
    return msconnector_transaction_contract_begin_phase(&ctx->contract,
        phase, 0U) == MSCONNECTOR_TRANSACTION_TRANSITION_OK
        ? NGX_OK : NGX_ERROR;
}

int ngx_http_modsecurity_contract_complete(ngx_http_modsecurity_ctx_t *ctx,
    enum msconnector_phase phase)
{
    if (ctx == NULL || !ctx->contract_initialized)
        return NGX_ERROR;
    return msconnector_transaction_contract_complete_phase(&ctx->contract,
        phase, 0U) == MSCONNECTOR_TRANSACTION_TRANSITION_OK
        ? NGX_OK : NGX_ERROR;
}

/* Budget telemetry contains only actual clock/API metadata. The phase-specific
 * caller retains the existing technical error writer and host terminal action.
 * Nothing here interrupts an Engine call or claims a hard deadline. */
static ngx_int_t
ngx_http_modsecurity_engine_call_log_budget(ngx_http_request_t *r,
    const ngx_http_modsecurity_conf_t *mcf, const ngx_http_modsecurity_ctx_t *ctx,
    enum msconnector_phase phase,
    const ngx_http_modsecurity_engine_call_measurement *measurement,
    int native_result)
{
    msconnector_event event;
    ngx_http_modsecurity_event_request_metadata_t metadata;
    char reason[160];
    int length;

    if (mcf->phase4_log_file == NULL ||
        mcf->phase4_log_file->fd == NGX_INVALID_FILE) return NGX_OK;
    length = snprintf(reason, sizeof(reason),
        "budget_ms=%" PRIu64 ";elapsed_ns=%" PRIu64
        ";native_return=%d;common_completed=0",
        measurement->budget_ns / UINT64_C(1000000),
        measurement->elapsed_ns, native_result);
    if (length < 0 || (size_t)length >= sizeof(reason)) return NGX_ERROR;
    metadata = ngx_http_modsecurity_event_request_metadata(r);
    msconnector_event_init(&event);
    event.meta.message_id = "MSCONN_ENGINE_CALL_BUDGET";
    event.meta.message = "Synchronous Engine call exceeded post-return budget.";
    event.meta.event = "engine_call_budget_exceeded";
    event.meta.connector = "nginx";
    event.meta.integration_mode = "native-nginx-http-module";
    event.meta.transaction_id = ctx->contract.transaction_id;
    event.decision.phase = phase;
    event.decision.status = MSCONNECTOR_STATUS_ERROR;
    event.decision.action = "error";
    event.decision.requested_action = "error";
    event.decision.rule_id = "";
    event.decision.reason = reason;
    event.http.http_status = NGX_HTTP_GATEWAY_TIME_OUT;
    event.http.transport_result = "not_observable";
    event.request.method = metadata.method;
    event.request.uri = metadata.uri;
    event.flags.eos_seen = phase == MSCONNECTOR_PHASE_RESPONSE_BODY &&
        ctx->native_response_body_eos;
    if (ngx_http_modsecurity_write_phase_event_jsonl(r, mcf, &event, "budget")
            != NGX_OK) return NGX_ERROR;
    /* P1/P2 and P4 have existing terminal error writers. P3's header filter
     * returns directly, so pair its timing observation here with the same
     * strict Common technical taxonomy rather than inventing a rule deny. */
    if (phase != MSCONNECTOR_PHASE_RESPONSE_HEADERS) return NGX_OK;
    event.meta.message_id = MSCONN_EVENT_ENGINE_TIMEOUT;
    event.meta.message = msconnector_event_default_message(event.meta.message_id);
    event.meta.event = "engine_timeout";
    event.decision.reason = "engine_timeout";
    event.flags.timeout_stage = msconnector_phase_name(phase);
    event.flags.headers_sent = r->header_sent ? 1 : 0;
    event.flags.response_committed = event.flags.headers_sent;
    return ngx_http_modsecurity_write_phase_event_jsonl(r, mcf, &event, "budget");
}

ngx_int_t
ngx_http_modsecurity_engine_call_begin(ngx_http_request_t *r,
    enum msconnector_phase phase,
    ngx_http_modsecurity_engine_call_measurement *measurement)
{
    ngx_http_modsecurity_ctx_t *ctx;
    const ngx_http_modsecurity_conf_t *mcf;
    struct timespec start;

    if (r == NULL || measurement == NULL ||
        phase < MSCONNECTOR_PHASE_REQUEST_HEADERS ||
        phase > MSCONNECTOR_PHASE_LOGGING) return NGX_ERROR;
    ctx = ngx_http_modsecurity_get_module_ctx(r);
    mcf = ngx_http_get_module_loc_conf(r, ngx_http_modsecurity_module);
    if (ctx == NULL || !ctx->contract_initialized || mcf == NULL) return NGX_ERROR;
    if (mcf->engine_call_budget_ms == NGX_CONF_UNSET_UINT ||
        (mcf->engine_call_budget_ms != 0U &&
         clock_gettime(CLOCK_MONOTONIC, &start) != 0) ||
        ngx_http_modsecurity_engine_budget_begin(measurement,
            (uint64_t)mcf->engine_call_budget_ms,
            mcf->engine_call_budget_ms == 0U ? NULL : &start) < 0) {
        (void)msconnector_transaction_contract_fail(&ctx->contract,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, 0U);
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: Engine budget clock initialization failed");
        return NGX_ERROR;
    }
    return NGX_OK;
}

ngx_int_t
ngx_http_modsecurity_engine_call_finish(ngx_http_request_t *r,
    enum msconnector_phase phase,
    ngx_http_modsecurity_engine_call_measurement *measurement,
    int native_result)
{
    ngx_http_modsecurity_ctx_t *ctx;
    const ngx_http_modsecurity_conf_t *mcf;
    struct timespec end;
    int result;

    if (r == NULL || measurement == NULL) return NGX_ERROR;
    ctx = ngx_http_modsecurity_get_module_ctx(r);
    mcf = ngx_http_get_module_loc_conf(r, ngx_http_modsecurity_module);
    if (ctx == NULL || !ctx->contract_initialized || mcf == NULL) return NGX_ERROR;
    if (measurement->enabled && clock_gettime(CLOCK_MONOTONIC, &end) != 0) {
        result = -1;
    } else {
        result = ngx_http_modsecurity_engine_budget_finish(measurement,
            measurement->enabled ? &end : NULL);
    }
    if (result < 0) {
        (void)msconnector_transaction_contract_fail(&ctx->contract,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, 0U);
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: Engine budget clock completion failed");
        return NGX_ERROR;
    }
    /* These phase-processing APIs succeed only with exactly one. Let their
     * unchanged native-result gate classify a slow invalid return; elapsed
     * time must not hide an actual failed/undocumented Engine response. */
    if (result != 2 || native_result != 1) return NGX_OK;
    if (msconnector_transaction_contract_fail(&ctx->contract,
            MSCONNECTOR_TRANSACTION_ERROR_ENGINE_TIMEOUT, 0U) !=
        MSCONNECTOR_TRANSACTION_TRANSITION_OK) return NGX_ERROR;
    (void)ngx_http_modsecurity_engine_call_log_budget(r, mcf, ctx, phase,
        measurement, native_result);
    ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
        "ModSecurity: synchronous Engine call exceeded post-return budget");
    return NGX_ERROR;
}

/* Keep native redirect/status delivery as a small host translation. The
 * shared contract owns the canonical terminal meaning and rejects a missing
 * required rule correlation before NGINX emits a host-visible decision. */
static ngx_int_t
ngx_http_modsecurity_contract_record_intervention(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx,
    const ModSecurityIntervention *intervention)
{
    msconnector_transaction_decision_kind kind;

    if (r == NULL || ctx == NULL || intervention == NULL) {
        return NGX_ERROR;
    }
    if (!ctx->contract_initialized) {
        return NGX_OK;
    }
    if (ctx->native_request_body_limit_rejection ||
        ctx->native_response_body_limit_rejection) {
        if (msconnector_transaction_contract_fail(&ctx->contract,
                MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT, 0U) !=
            MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
            ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
                "ModSecurity: canonical body limit decision is invalid");
            return NGX_ERROR;
        }
        return NGX_OK;
    }
    if (msconnector_intervention_has_redirect_url(intervention->url)) {
        kind = MSCONNECTOR_TRANSACTION_DECISION_REDIRECT;
    } else if (intervention->status == NGX_HTTP_TOO_MANY_REQUESTS) {
        kind = MSCONNECTOR_TRANSACTION_DECISION_RATE_LIMIT;
    } else {
        kind = MSCONNECTOR_TRANSACTION_DECISION_BLOCK;
    }
    if (msconnector_transaction_contract_record_decision(&ctx->contract, kind,
            ctx->last_intervention_rule_id, 0U) !=
        MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: canonical intervention decision is invalid");
        return NGX_ERROR;
    }
    return NGX_OK;
}

/*
 * PCRE malloc/free workaround, based on
 * https://github.com/openresty/lua-nginx-module/blob/master/src/ngx_http_lua_pcrefix.c
 */

#if (NGX_PCRE) && !(NGX_PCRE2)
static void *(*old_pcre_malloc)(size_t);
static void (*old_pcre_free)(void *ptr);
static ngx_pool_t *ngx_http_modsec_pcre_pool = NULL;

static void *
ngx_http_modsec_pcre_malloc(size_t size)
{
    if (ngx_http_modsec_pcre_pool) {
        return ngx_palloc(ngx_http_modsec_pcre_pool, size);
    }

    fprintf(stderr, "error: modsec pcre malloc failed due to empty pcre pool");

    return NULL;
}

static void
ngx_http_modsec_pcre_free(void *ptr)
{
    if (ngx_http_modsec_pcre_pool) {
        ngx_pfree(ngx_http_modsec_pcre_pool, ptr);
        return;
    }

#if 0
    /* this may happen when called from cleanup handlers */
    fprintf(stderr, "error: modsec pcre free failed due to empty pcre pool");
#endif

    return;
}

ngx_pool_t *
ngx_http_modsecurity_pcre_malloc_init(ngx_pool_t *pool)
{
    ngx_http_modsecurity_pcre_pool_snapshot_t old_pool;

    if (pcre_malloc != ngx_http_modsec_pcre_malloc) {
        ngx_http_modsec_pcre_pool = pool;

        old_pcre_malloc = pcre_malloc;
        old_pcre_free = pcre_free;

        pcre_malloc = ngx_http_modsec_pcre_malloc;
        pcre_free = ngx_http_modsec_pcre_free;

        return NULL;
    }

    old_pool = ngx_http_modsec_pcre_pool;
    ngx_http_modsec_pcre_pool = pool;

    return old_pool;
}

void
ngx_http_modsecurity_pcre_malloc_done(ngx_pool_t *old_pool)
{
    ngx_http_modsec_pcre_pool = old_pool;

    if (old_pool == NULL) {
        pcre_malloc = old_pcre_malloc;
        pcre_free = old_pcre_free;
    }
}
#endif

/*
 * Release the error message handed out by msc_rules_add(), msc_rules_add_file(),
 * msc_rules_add_remote() and msc_rules_merge(). libmodsecurity allocates it with
 * strdup() and transfers the ownership to the caller; msc_rules_error_cleanup()
 * is the documented release call, available since libmodsecurity v3.0.13.
 */
static ngx_inline void
ngx_http_modsecurity_rules_error_free(const char *error)
{
    if (error == NULL) {
        return;
    }
#if defined(MODSECURITY_CHECK_VERSION)
#if MODSECURITY_VERSION_NUM >= 30130100
    msc_rules_error_cleanup(error);
#else
    free((void *) error);
#endif
#else
    free((void *) error);
#endif
}

/*
 * Copy a libmodsecurity error message into cf->pool, NUL-terminated as
 * ngx_conf_handler() prints it with "%s", and release the original.
 */
static char *
ngx_http_modsecurity_rules_error(ngx_conf_t *cf, const char *error)
{
    size_t   len;
    u_char  *rv;

    if (error == NULL) {
        return NGX_CONF_ERROR;
    }

    len = ngx_strlen(error);
    rv = ngx_pnalloc(cf->pool, len + 1);

    if (rv != NULL) {
        ngx_memcpy(rv, error, len + 1);
    }

    ngx_http_modsecurity_rules_error_free(error);

    return rv != NULL ? (char *) rv : NGX_CONF_ERROR;
}

/*
 * ngx_string's are not null-terminated in common case, so we need to convert
 * them into null-terminated ones before passing to ModSecurity
 */
ngx_inline char *ngx_str_to_char(ngx_str_t a, ngx_pool_t *p)
{
    char *str = NULL;

    if (a.len == 0) {
        return NULL;
    }

    str = ngx_pnalloc(p, a.len+1);
    if (str == NULL) {
        dd("failed to allocate memory to convert space ngx_string to C string");
        /* We already returned NULL for an empty string, so return -1 here to indicate allocation error */
        return (char *)-1;
    }
    ngx_memcpy(str, a.data, a.len);
    str[a.len] = '\0';

    return str;
}

/* An invalid native redirect is a technical failure, not a redirect or
 * an opportunity to proxy the rejected request through a custom 500 page. */
static int
ngx_http_modsecurity_redirect_failed(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx)
{
    (void)msconnector_transaction_contract_fail(&ctx->contract,
        MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE, 0U);
    ctx->intervention_triggered = 1;
    r->error_page = 1;
    msc_update_status_code(ctx->modsec_transaction,
        NGX_HTTP_INTERNAL_SERVER_ERROR);
    return NGX_HTTP_INTERNAL_SERVER_ERROR;
}

static int
ngx_http_modsecurity_process_redirect_intervention(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, const ModSecurityIntervention *intervention)
{
    ngx_str_t location_value;
    ngx_table_elt_t *location;
    ngx_table_elt_t *headers;
    const u_char *redirect_url;
    u_char location_name[] = "Location";

    if (r->header_sent) {
        dd("Headers are already sent. Cannot perform the redirection at this point.");
        return -1;
    }

    /* The Location header follows NGINX's error-page allocation and hash
     * conventions, independently of the phase that produced the redirect. */
    location_value.len = ngx_strlen(intervention->url);
    redirect_url = (const u_char *) intervention->url;
    for (size_t i = 0; i < location_value.len; i++) {
        if (redirect_url[i] == '\r' || redirect_url[i] == '\n') {
            if (ctx->lifetime.conf->common_config.use_error_log == MSCONNECTOR_BOOL_ON) {
                ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
                    "modsecurity intervention redirect URL contains CR or LF");
            }
            return ngx_http_modsecurity_redirect_failed(r, ctx);
        }
    }
    dd("intervention -- redirecting to: %s with status code: %d",
        intervention->url, intervention->status);
    if (location_value.len > NGX_MAX_SIZE_T_VALUE - 1U) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "modsecurity intervention redirect URL is too long");
        return ngx_http_modsecurity_redirect_failed(r, ctx);
    }
    location_value.data = ngx_pnalloc(r->pool, location_value.len + 1U);
    if (location_value.data == NULL) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "modsecurity intervention redirect URL allocation failed");
        return ngx_http_modsecurity_redirect_failed(r, ctx);
    }
    ngx_memcpy(location_value.data, intervention->url, location_value.len);
    location_value.data[location_value.len] = '\0';

    location = ngx_list_push(&r->headers_out.headers);
    if (location == NULL) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "modsecurity intervention Location header allocation failed");
        return ngx_http_modsecurity_redirect_failed(r, ctx);
    }
    ngx_http_clear_location(r);
    /* NGINX leaves a relative upstream Location in the output list without
     * indexing it at headers_out.location.  Replace every old active
     * Location only for this connector-owned redirect, including entries
     * in chained list parts; the newly pushed entry is not initialized yet. */
    for (ngx_list_part_t *part = &r->headers_out.headers.part; part != NULL;
            part = part->next) {
        headers = part->elts;
        for (ngx_uint_t j = 0; j < part->nelts; j++) {
            if (&headers[j] != location && headers[j].hash != 0 &&
                headers[j].key.len == sizeof("Location") - 1U &&
                ngx_strncasecmp(headers[j].key.data, location_name,
                    sizeof("Location") - 1U) == 0) {
                headers[j].hash = 0;
            }
        }
    }
    /* The redirect is a body-less replacement for the pending upstream
     * response.  Do not retain entity metadata for bytes that will be
     * discarded by the body filter. */
    ngx_http_clear_content_length(r);
    ngx_http_clear_last_modified(r);
    ngx_http_clear_etag(r);
    ngx_http_clear_accept_ranges(r);
    ngx_str_null(&r->headers_out.content_type);
    r->headers_out.content_type_len = 0;
    if (r->headers_out.content_encoding != NULL) {
        r->headers_out.content_encoding->hash = 0;
        r->headers_out.content_encoding = NULL;
    }
    ngx_str_set(&location->key, "Location");
    location->value = location_value;
#if defined(nginx_version) && nginx_version >= 1023000
    location->next = NULL;
#endif
    r->headers_out.location = location;
    r->headers_out.location->hash = 1;
    ctx->intervention_redirect_location_installed = 1;
    msc_update_status_code(ctx->modsec_transaction, intervention->status);

#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
    ngx_http_modsecurity_store_ctx_header(r, &location->key, &location->value);
#endif

    return intervention->status;
}

/* Capture the exact configured local error-page destination before core
 * changes locations. A later error_page flag alone never authorizes bypass. */
static void
ngx_http_modsecurity_capture_error_page(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, ngx_int_t status)
{
    ngx_http_core_loc_conf_t *clcf;
    ngx_http_err_page_t *pages;
    ngx_str_t target;
    const u_char *args;

    if (ctx->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE ||
        (ctx->native_event_phase != MSCONNECTOR_PHASE_REQUEST_HEADERS &&
         ctx->native_event_phase != MSCONNECTOR_PHASE_REQUEST_BODY) ||
        (ctx->contract.engine_decision != MSCONNECTOR_TRANSACTION_DECISION_BLOCK &&
         ctx->contract.engine_decision != MSCONNECTOR_TRANSACTION_DECISION_RATE_LIMIT)) {
        return;
    }
    clcf = ngx_http_get_module_loc_conf(r, ngx_http_core_module);
    if (clcf == NULL || clcf->error_pages == NULL) {
        return;
    }
    pages = clcf->error_pages->elts;
    for (ngx_uint_t index = 0; index < clcf->error_pages->nelts; ++index) {
        if (pages[index].status != status) {
            continue;
        }
        if (ngx_http_complex_value(r, &pages[index].value, &target) != NGX_OK ||
            target.len == 0U || target.data == NULL ||
            (target.data[0] != '/' && target.data[0] != '@')) {
            return;
        }
        args = ngx_strlchr(target.data, target.data + target.len, '?');
        if (args != NULL) {
            target.len = (size_t)(args - target.data);
        }
        ctx->error_page.target = target;
        ctx->error_page.status = status;
        ctx->error_page.response_status = pages[index].overwrite >= 0
            ? pages[index].overwrite : status;
        return;
    }
}

static int
ngx_http_modsecurity_process_status_intervention(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, const ModSecurityIntervention *intervention,
    ngx_int_t early_log)
{
    /* Preserve the intervention status in the audit log when an NGINX
     * error-page redirect changes the later response lifecycle. */
    msc_update_status_code(ctx->modsec_transaction, intervention->status);
    ngx_http_modsecurity_capture_error_page(r, ctx, intervention->status);

    if (early_log) {
        dd("intervention -- calling log handler manually with code: %d",
            intervention->status);
        ngx_http_modsecurity_log_handler(r);
        ctx->logged = 1;
    }

    if (r->header_sent) {
        dd("Headers are already sent. Cannot perform the redirection at this point.");
        return -1;
    }

    dd("intervention -- returning code: %d", intervention->status);
    return intervention->status;
}

static int
ngx_http_modsecurity_reject_native_intervention(ngx_http_modsecurity_ctx_t *ctx,
    msconnector_transaction_error_class cause)
{
    if (ctx != NULL) {
        if (ctx->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE) {
            (void)msconnector_transaction_contract_fail(&ctx->contract, cause, 0U);
        }
        ctx->last_intervention_status = 0;
        ctx->last_intervention_rule_id[0] = '\0';
        ctx->native_request_body_limit_rejection = 0;
        ctx->native_response_body_limit_rejection = 0;
        ctx->intervention_triggered = 1;
    }
    return NGX_ERROR;
}

/* Only the direct native boolean result is classified here. The caller owns
 * the output buffers and releases them once even when the result is invalid. */
static ngx_int_t
ngx_http_modsecurity_collect_native_intervention(Transaction *transaction,
    ngx_http_modsecurity_ctx_t *ctx, ModSecurityIntervention *intervention)
{
    int native_result;

    if (transaction == NULL || ctx == NULL || intervention == NULL) {
        return ngx_http_modsecurity_reject_native_intervention(ctx,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR);
    }
    ctx->native_request_body_limit_rejection = 0;
    ctx->native_response_body_limit_rejection = 0;
    ctx->last_intervention_status = 0;
    ctx->last_intervention_rule_id[0] = '\0';
    native_result = msc_intervention(transaction, intervention);
    if (native_result != 0 && native_result != 1) {
        return ngx_http_modsecurity_reject_native_intervention(ctx,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE);
    }
    return native_result;
}

/* Safe/Strict Phase 4 owns late dispatch. A successfully collected rule must
 * not be converted to a technical error by trying to replace committed HTTP
 * headers first. Off retains the legacy native host-dispatch path. */
static int
ngx_http_modsecurity_defer_late_phase4_intervention(const ngx_http_request_t *r,
    const ngx_http_modsecurity_ctx_t *ctx, const ngx_http_modsecurity_conf_t *mcf)
{
    return r->header_sent && ctx->contract.last_completed_phase ==
        MSCONNECTOR_PHASE_RESPONSE_BODY &&
        (mcf->phase4_mode == MSCONNECTOR_PHASE4_MODE_SAFE ||
         mcf->phase4_mode == MSCONNECTOR_PHASE4_MODE_STRICT);
}

static void
ngx_http_modsecurity_extract_intervention_rule_id(ngx_http_modsecurity_ctx_t *ctx,
    const ModSecurityIntervention *intervention)
{
    if (intervention->log != NULL) {
        (void)msconnector_rule_id_extract_from_message(intervention->log,
            ctx->last_intervention_rule_id,
            sizeof(ctx->last_intervention_rule_id));
    }
}

ngx_int_t
ngx_http_modsecurity_capture_request_body_intervention(ngx_http_request_t *r)
{
    ngx_http_modsecurity_ctx_t *ctx = ngx_http_modsecurity_get_module_ctx(r);
    ModSecurityIntervention intervention;
    msconnector_intervention common;
    ngx_int_t result;

    ngx_memzero(&intervention, sizeof(intervention));
    intervention.status = 200;
    result = ngx_http_modsecurity_collect_native_intervention(
        ctx != NULL ? ctx->modsec_transaction : NULL, ctx, &intervention);
    if (result == 1 && intervention.disruptive) {
        common = msconnector_intervention_make(intervention.disruptive,
            intervention.status, intervention.url, intervention.log);
        if (!msconnector_intervention_is_request_body_limit_rejection(
                MSCONNECTOR_PHASE_REQUEST_BODY, &common)) {
            result = ngx_http_modsecurity_reject_native_intervention(ctx,
                MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE);
        } else if (!ctx->request_intervention_pending) {
            ctx->pending_request_intervention = intervention;
            ctx->request_intervention_pending = 1;
            ngx_memzero(&intervention, sizeof(intervention));
        }
    }
    msc_intervention_cleanup(&intervention);
    return result == NGX_ERROR ? NGX_ERROR : NGX_OK;
}

static void
ngx_http_modsecurity_log_native_intervention(ngx_http_request_t *r,
    const ModSecurityIntervention *intervention)
{
    const char *log = intervention->log != NULL ? intervention->log :
        "(no log message was specified)";

    ngx_log_error(NGX_LOG_ERR, (ngx_log_t *)r->connection->log, 0, "%s", log);
}

int
ngx_http_modsecurity_process_intervention (Transaction *transaction, ngx_http_request_t *r, ngx_int_t early_log)
{
    ModSecurityIntervention intervention;
    msconnector_intervention common_intervention;
    int result = 0;
    ngx_int_t native_result;
    ngx_http_modsecurity_ctx_t *ctx = NULL;
    const ngx_http_modsecurity_conf_t  *mcf;
    int request_body_limit_rejection;

    ngx_memzero(&intervention, sizeof(intervention));
    intervention.status = 200;

    dd("processing intervention");

    if (r == NULL) {
        result = NGX_ERROR;
        goto cleanup;
    }
    ctx = ngx_http_modsecurity_get_module_ctx(r);
    native_result = ngx_http_modsecurity_collect_native_intervention(transaction,
        ctx, &intervention);
    if (native_result == NGX_ERROR) {
        result = NGX_ERROR;
        goto cleanup;
    }
    if (ctx->native_event_phase == MSCONNECTOR_PHASE_REQUEST_BODY &&
        ctx->request_intervention_pending) {
        msc_intervention_cleanup(&intervention);
        intervention = ctx->pending_request_intervention;
        ngx_memzero(&ctx->pending_request_intervention,
            sizeof(ctx->pending_request_intervention));
        ctx->request_intervention_pending = 0;
        native_result = 1;
    }
    if (native_result == 0 || !intervention.disruptive) {
        dd("nothing to do");
        goto cleanup;
    }
    mcf = ngx_http_get_module_loc_conf(r, ngx_http_modsecurity_module);
    if (mcf == NULL) {
        result = ngx_http_modsecurity_reject_native_intervention(ctx,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR);
        goto cleanup;
    }
    common_intervention = msconnector_intervention_make(
        intervention.disruptive, intervention.status, intervention.url,
        intervention.log);
    request_body_limit_rejection =
        msconnector_intervention_is_request_body_limit_rejection(
            ctx->native_event_phase, &common_intervention);
    ctx->native_request_body_limit_rejection =
        request_body_limit_rejection != 0;
    intervention.status = msconnector_intervention_normalize_status(intervention.url,
            intervention.status, mcf->common_config.default_block_status);
    ctx->last_intervention_status = intervention.status;
    ctx->last_intervention_rule_id[0] = '\0';

    /* Extract only the bounded rule ID before libmodsecurity's message is
     * released.  Phase-4 evidence is metadata-only, so retaining a complete
     * intervention message in the request pool is unnecessary. */
    ngx_http_modsecurity_extract_intervention_rule_id(ctx, &intervention);

    ctx->native_response_body_limit_rejection =
        ngx_http_modsecurity_is_response_body_limit_rejection(
            ctx->native_event_phase, &common_intervention,
            ctx->last_intervention_rule_id,
            ctx->native_response_body_append_active &&
                ctx->contract.last_completed_phase != MSCONNECTOR_PHASE_RESPONSE_BODY,
            ctx->native_response_body_eos) != 0;

    /* Response rules are evaluated by process_response_body at Engine EOS.
     * Do not turn an unexpected append-time rule into a fabricated completed
     * Safe intervention. Only a validated append-boundary limit is valid here. */
    if (ctx->native_event_phase == MSCONNECTOR_PHASE_RESPONSE_BODY &&
        ctx->contract.last_completed_phase != MSCONNECTOR_PHASE_RESPONSE_BODY &&
        !ctx->native_response_body_limit_rejection) {
        result = ngx_http_modsecurity_reject_native_intervention(ctx,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE);
        goto cleanup;
    }

    if (ngx_http_modsecurity_contract_record_intervention(r, ctx, &intervention)
        != NGX_OK) {
        result = NGX_ERROR;
        goto cleanup;
    }

    // logging to nginx error log can be disable by setting `modsecurity_use_error_log` to off
    if (mcf->common_config.use_error_log == MSCONNECTOR_BOOL_ON) {
        ngx_http_modsecurity_log_native_intervention(r, &intervention);
    }

    /* Native response-body Reject is a technical limit failure, not a rule
     * decision. It must never enter Safe's rule-only log-only path. */
    if (ctx->native_response_body_limit_rejection) {
        ctx->intervention_triggered = 1;
        result = NGX_ERROR;
        goto cleanup;
    }
    if (ngx_http_modsecurity_defer_late_phase4_intervention(r, ctx, mcf)) {
        result = intervention.status;
        goto cleanup;
    }
    if (msconnector_intervention_has_redirect_url(intervention.url))
    {
        result = ngx_http_modsecurity_process_redirect_intervention(r, ctx,
            &intervention);
        goto cleanup;
    }

    if (intervention.status != 200)
    {
        result = ngx_http_modsecurity_process_status_intervention(r, ctx,
            &intervention, early_log);
    }

cleanup:
    msc_intervention_cleanup(&intervention);
    return result;
}


ngx_int_t
ngx_http_modsecurity_log_technical_failure(ngx_http_request_t *r,
    const ngx_http_modsecurity_ctx_t *ctx, enum msconnector_phase phase,
    msconnector_transaction_error_class cause, ngx_int_t http_status)
{
    msconnector_event event;
    const ngx_http_modsecurity_conf_t *mcf;
    ngx_http_modsecurity_event_request_metadata_t metadata;
    const char *message_id;
    const char *event_name;

    if (r == NULL || r->connection == NULL || ctx == NULL) return NGX_ERROR;
    mcf = ctx->lifetime.conf;
    if (mcf == NULL || mcf->phase4_log_file == NULL ||
        mcf->phase4_log_file->fd == NGX_INVALID_FILE) return NGX_OK;
    switch (cause) {
    case MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE:
    case MSCONNECTOR_TRANSACTION_ERROR_PROTOCOL:
        message_id = MSCONN_EVENT_PROTOCOL_ERROR;
        event_name = "protocol_error";
        break;
    case MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE:
        message_id = MSCONN_EVENT_INVALID_ENGINE_RESPONSE;
        event_name = "invalid_engine_response";
        break;
    case MSCONNECTOR_TRANSACTION_ERROR_ENGINE_TIMEOUT:
        message_id = MSCONN_EVENT_ENGINE_TIMEOUT;
        event_name = "engine_timeout";
        break;
    default:
        message_id = MSCONN_EVENT_CONNECTOR_ERROR;
        event_name = "connector_error";
        break;
    }
    if (r->pool != NULL) {
        metadata = ngx_http_modsecurity_event_request_metadata(r);
    } else {
        metadata.method = ctx->lifetime.cleanup_method;
        metadata.uri = ctx->lifetime.cleanup_uri;
        metadata.content_type = "";
    }
    msconnector_event_init(&event);
    event.meta.message_id = message_id;
    event.meta.level = msconnector_event_default_level(message_id);
    event.meta.message = msconnector_event_default_message(message_id);
    event.meta.event = event_name;
    event.meta.connector = "nginx";
    event.meta.integration_mode = "native-nginx-http-module";
    /* Invalid IDs rejected before admission deliberately remain absent. */
    event.meta.transaction_id = ctx->event_transaction_id.len > 0U
        ? (const char *)ctx->event_transaction_id.data : "";
    event.decision.phase = phase;
    event.decision.status = MSCONNECTOR_STATUS_ERROR;
    event.decision.action = "error";
    event.decision.requested_action = "error";
    event.decision.actual_action = "error";
    event.http.http_status = (int)http_status;
    event.http.original_http_status = r->header_sent ? (int)r->headers_out.status : 0;
    event.http.visible_http_status = event.http.original_http_status;
    event.http.transport_result = "not_observable";
    event.request.method = metadata.method;
    event.request.uri = metadata.uri;
    event.flags.headers_sent = r->header_sent ? 1 : 0;
    event.flags.response_committed = event.flags.headers_sent;
    return ngx_http_modsecurity_write_phase_event_jsonl(r, mcf, &event,
        "technical");
}

/* Snapshot exact length-delimited request identity while the pool is live.
 * NGINX runs cleanup callbacks before releasing pool storage, but clears the
 * request's pool pointer first. The existing writer still bounds/redacts URI. */
static ngx_int_t
ngx_http_modsecurity_snapshot_cleanup_metadata(ngx_http_modsecurity_ctx_t *ctx)
{
    ngx_http_request_t *r = ctx->r;
    ngx_str_t values[2];
    const char **outputs[2] = { &ctx->lifetime.cleanup_method, &ctx->lifetime.cleanup_uri };
    const char *value;

    if (r == NULL || r->pool == NULL) return NGX_ERROR;
    values[0] = r->method_name;
    values[1] = r->unparsed_uri;
    for (size_t index = 0U; index < 2U; ++index) {
        *outputs[index] = "";
        if (values[index].len == 0U) continue;
        if (values[index].data == NULL || values[index].len == (size_t)-1) {
            return NGX_ERROR;
        }
        value = ngx_str_to_char(values[index], r->pool);
        if (value == NULL || value == (char *)-1) return NGX_ERROR;
        *outputs[index] = value;
    }
    return NGX_OK;
}

static void
ngx_http_modsecurity_cleanup_log_event(ngx_http_modsecurity_ctx_t *ctx,
    int common_return, int native_cleanup_completed)
{
    msconnector_event event;
    char reason[256];
    ngx_http_request_t *r;
    const ngx_http_modsecurity_conf_t *mcf;

    r = ctx->r;
    if (r == NULL || r->connection == NULL) {
        return;
    }
    mcf = ctx->lifetime.conf;
    if (mcf == NULL || mcf->phase4_log_file == NULL ||
        mcf->phase4_log_file->fd == NGX_INVALID_FILE) {
        return;
    }
    if (!ngx_http_modsecurity_cleanup_observation(&event, reason,
        sizeof(reason), common_return, &ctx->contract,
        native_cleanup_completed != 0)) {
        ngx_log_error(NGX_LOG_WARN, r->connection->log, 0,
            "modsecurity cleanup observation construction failed");
        return;
    }
    event.meta.connector = "nginx";
    event.meta.integration_mode = "native-nginx-http-module";
    event.meta.transaction_id = ctx->event_transaction_id.len > 0U
        ? (const char *)ctx->event_transaction_id.data : "";
    event.request.method = ctx->lifetime.cleanup_method;
    event.request.uri = ctx->lifetime.cleanup_uri;
    if (ngx_http_modsecurity_write_phase_event_jsonl(r, mcf, &event,
        "cleanup") != NGX_OK) {
        /* Cleanup has already completed; its void host hook cannot replace
         * an earlier response or repeat freed native work. Missing evidence
         * remains a strict canonical failure, with the write error retained. */
        ngx_log_error(NGX_LOG_WARN, r->connection->log, 0,
            "modsecurity cleanup observation write failed");
    }
}

void
ngx_http_modsecurity_cleanup(void *data)
{
    ngx_http_modsecurity_ctx_t *ctx;
    int common_return = MSCONNECTOR_TRANSACTION_TRANSITION_INVALID;
    int observed_contract;
    int native_cleanup_completed = 0;

    ctx = (ngx_http_modsecurity_ctx_t *) data;

    if (ctx == NULL) {
        return;
    }

    /* Every created native transaction owns one audit attempt, even if a
     * redirect replaced its module context or the log phase was skipped. */
    if (ctx->modsec_transaction != NULL) {
        (void)ngx_http_modsecurity_log_context(ctx);
    }

    observed_contract = ctx->contract_initialized;
    if (observed_contract) {
        common_return = msconnector_transaction_contract_cleanup(&ctx->contract, 0U);
        ctx->contract_initialized = 0;
    }

    if (ctx->modsec_transaction != NULL) {
        msc_intervention_cleanup(&ctx->pending_request_intervention);
        ctx->request_intervention_pending = 0;
        msc_transaction_cleanup(ctx->modsec_transaction);
        ctx->modsec_transaction = NULL;
        native_cleanup_completed = 1;
    }
    if (observed_contract) {
        ngx_http_modsecurity_cleanup_log_event(ctx, common_return,
            native_cleanup_completed);
    }

#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
    /*
     * Purge stored context headers.  Memory allocated for individual stored header
     * name/value pair will be freed automatically when r->pool is destroyed.
     */
    if (ctx->sanity_headers_out != NULL) {
        ngx_array_destroy(ctx->sanity_headers_out);
    }
#endif
}


/* A complex transaction ID can run a regex through a map variable. Preserve
 * the numbered captures used by later location and upstream expressions. */
static ngx_int_t
ngx_http_modsecurity_transaction_id(ngx_http_request_t *r,
    ngx_http_complex_value_t *id, ngx_str_t *value)
{
#if (NGX_PCRE)
    int *captures = r->captures;
    u_char *captures_data = r->captures_data;
    ngx_uint_t ncaptures = r->ncaptures;
#if defined(nginx_version) && nginx_version >= 1015008
    ngx_uint_t realloc_captures = r->realloc_captures;
#endif
    ngx_int_t rc;

    if (captures != NULL && ncaptures > 0) {
        ngx_http_core_main_conf_t *cmcf =
            ngx_http_get_module_main_conf(r, ngx_http_core_module);

        /* Later regexes can reuse this vector at its full configured size. */
        captures = ngx_palloc(r->pool, cmcf->ncaptures * sizeof(int));
        if (captures == NULL) {
            return NGX_ERROR;
        }
        ngx_memcpy(captures, r->captures, ncaptures * sizeof(int));
    }

    rc = ngx_http_complex_value(r, id, value);
    r->captures = captures;
    r->captures_data = captures_data;
    r->ncaptures = ncaptures;
#if defined(nginx_version) && nginx_version >= 1015008
    r->realloc_captures = realloc_captures ? 1 : 0;
#endif
    return rc;
#else
    return ngx_http_complex_value(r, id, value);
#endif
}

ngx_http_modsecurity_ctx_t *
ngx_http_modsecurity_create_ctx(ngx_http_request_t *r)
{
    ngx_str_t                          s;
    u_char                            *transaction_id;
    u_char                            *transaction_id_end;
    ngx_pool_cleanup_t                *cln;
    ngx_http_modsecurity_ctx_t        *ctx;
    const ngx_http_modsecurity_conf_t       *mcf;
    ngx_http_modsecurity_main_conf_t  *mmcf;
    const msconnector_transaction_profile *profile;

    ctx = ngx_pcalloc(r->pool, sizeof(ngx_http_modsecurity_ctx_t));
    if (ctx == NULL)
    {
        dd("failed to allocate memory for the context.");
        return NULL;
    }
    ctx->r = r;
    ctx->lifetime.pool = r->pool;
    if (ngx_http_modsecurity_snapshot_cleanup_metadata(ctx) != NGX_OK) {
        return NULL;
    }

    mmcf = ngx_http_get_module_main_conf(r, ngx_http_modsecurity_module);
    mcf = ngx_http_get_module_loc_conf(r, ngx_http_modsecurity_module);
    ctx->lifetime.conf = mcf;

    dd("creating transaction with the following rules: '%p' -- ms: '%p'", mcf->rules_set, mmcf->modsec);

    if (mcf->transaction_id) {
        if (ngx_http_modsecurity_transaction_id(r, mcf->transaction_id, &s)
                != NGX_OK) {
            return NULL;
        }
    } else {
        s.len = 0;
        s.data = NULL;
    }

    if (s.len > 0U) {
        /* A complex value may be request-derived. Validate its exact NGINX
         * length before request-pool retention or native ModSecurity use so
         * the engine and event correlation can never see a value that the
         * shared transaction contract would later reject. */
        if (s.data == NULL ||
            !msconnector_transaction_contract_validate_transaction_id_bytes(
                (const char *) s.data, s.len)) {
            ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
                "ModSecurity: invalid canonical transaction identifier");
            (void)ngx_http_modsecurity_log_technical_failure(r, ctx,
                MSCONNECTOR_PHASE_REQUEST_HEADERS,
                MSCONNECTOR_TRANSACTION_ERROR_PROTOCOL,
                NGX_HTTP_INTERNAL_SERVER_ERROR);
            return NULL;
        }
        transaction_id = ngx_pnalloc(r->pool, s.len + 1U);
        if (transaction_id == NULL) {
            return NULL;
        }
        ngx_memcpy(transaction_id, s.data, s.len);
        transaction_id[s.len] = '\0';
        ctx->event_transaction_id.data = transaction_id;
        ctx->event_transaction_id.len = s.len;
    } else {
        /* The connection counter restarts with the master process, so the
         * request start time and the worker PID keep the identifier distinct
         * across restarts. */
        transaction_id = ngx_pnalloc(r->pool,
            MSCONNECTOR_MAX_TRANSACTION_ID_LENGTH);
        if (transaction_id == NULL) {
            return NULL;
        }
        transaction_id_end = ngx_snprintf(transaction_id,
            MSCONNECTOR_MAX_TRANSACTION_ID_LENGTH - 1U, "%T.%03M-%P-%uA-%ui",
            r->start_sec, r->start_msec, ngx_pid, r->connection->number,
            r->connection->requests);
        *transaction_id_end = '\0';
        ctx->event_transaction_id.data = transaction_id;
        ctx->event_transaction_id.len = (size_t) (transaction_id_end - transaction_id);
    }

    /* Establish the bounded Common owner before the native transaction is
     * created. A native allocation failure below can then deterministically
     * clean the unpublished contract instead of leaving a divergent ID path. */
    profile = msconnector_profile_registry_find("nginx");
    if (profile == NULL || msconnector_transaction_contract_init(
            &ctx->contract, profile,
            (const char *)ctx->event_transaction_id.data,
            "nginx", "nginx",
            mcf->common_config.phase4_mode == MSCONNECTOR_PHASE4_MODE_STRICT
                ? MSCONNECTOR_TRANSACTION_MODE_STRICT
                : MSCONNECTOR_TRANSACTION_MODE_SAFE,
            0U) != MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: failed to initialize canonical transaction contract");
        return NULL;
    }
    ctx->contract_initialized = 1;

    if (ctx->event_transaction_id.len > 0U) {
        ctx->modsec_transaction = msc_new_transaction_with_id(mmcf->modsec,
            mcf->rules_set, (char *) ctx->event_transaction_id.data,
            ctx);
    } else {
        ctx->modsec_transaction = msc_new_transaction(mmcf->modsec,
            mcf->rules_set, ctx);
    }

    if (ctx->modsec_transaction == NULL) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: failed to create transaction");
        (void)msconnector_transaction_contract_fail(&ctx->contract,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, 0U);
        (void)ngx_http_modsecurity_log_technical_failure(r, ctx,
            MSCONNECTOR_PHASE_REQUEST_HEADERS, ctx->contract.error_class,
            NGX_HTTP_INTERNAL_SERVER_ERROR);
        ngx_http_modsecurity_cleanup(ctx);
        return NULL;
    }

    dd("transaction created");

    ngx_http_set_ctx(r, ctx, ngx_http_modsecurity_module)

    cln = ngx_pool_cleanup_add(r->pool, 0);
    if (cln == NULL)
    {
        dd("failed to create the ModSecurity context cleanup");
        ngx_http_set_ctx(r, NULL, ngx_http_modsecurity_module)
        (void)msconnector_transaction_contract_fail(&ctx->contract,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, 0U);
        ngx_http_modsecurity_cleanup(ctx);
        return NULL;
    }
    cln->handler = ngx_http_modsecurity_cleanup;
    cln->data = ctx;

#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
    ctx->sanity_headers_out = ngx_array_create(r->pool, 12, sizeof(ngx_http_modsecurity_header_t));
    if (ctx->sanity_headers_out == NULL) {
        ngx_http_set_ctx(r, NULL, ngx_http_modsecurity_module);
        ngx_http_modsecurity_cleanup(ctx);
        cln->handler = NULL;
        cln->data = NULL;
        return NULL;
    }
#endif

    return ctx;
}

static int
ngx_http_modsecurity_same_policy(const ngx_http_modsecurity_conf_t *left,
    const ngx_http_modsecurity_conf_t *right)
{
    return left != NULL && right != NULL &&
        left->rules_identity == right->rules_identity &&
        left->enable == right->enable &&
        left->use_error_log == right->use_error_log &&
        left->early_hints == right->early_hints &&
        left->transaction_id == right->transaction_id &&
        left->phase4_mode == right->phase4_mode &&
        left->phase4_streaming_only == right->phase4_streaming_only &&
        left->phase4_log_file == right->phase4_log_file &&
        left->engine_call_budget_ms == right->engine_call_budget_ms
#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
        && left->sanity_checks_enabled == right->sanity_checks_enabled
#endif
        ;
}

static int
ngx_http_modsecurity_is_block_error_page(const ngx_http_request_t *r,
    const ngx_http_modsecurity_ctx_t *ctx)
{
    const ngx_http_core_loc_conf_t *clcf;
    ngx_str_t target;

    if (!r->internal || ctx->r != r || !ctx->intervention_triggered ||
        ctx->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE ||
        ctx->error_page.target.len == 0U ||
        ctx->error_page.response_status != (ngx_int_t)r->err_status ||
        ctx->error_page.status != ctx->last_intervention_status ||
        (ctx->contract.engine_decision != MSCONNECTOR_TRANSACTION_DECISION_BLOCK &&
         ctx->contract.engine_decision != MSCONNECTOR_TRANSACTION_DECISION_RATE_LIMIT)) {
        return 0;
    }
    target = r->uri;
    if (ctx->error_page.target.data[0] == '@') {
        clcf = ngx_http_get_module_loc_conf(r, ngx_http_core_module);
        if (clcf == NULL || !clcf->named) {
            return 0;
        }
        target = clcf->name;
    }
    return target.len == ctx->error_page.target.len &&
        ngx_strncmp(target.data, ctx->error_page.target.data, target.len) == 0;
}

/* A changed or disabled target owns no response phases of the source
 * policy. Retire that finite scope explicitly before selecting its new owner. */
ngx_int_t
ngx_http_modsecurity_prepare_location(ngx_http_request_t *r,
    const ngx_http_modsecurity_conf_t *mcf)
{
    ngx_http_modsecurity_ctx_t *ctx;

    if (r == NULL || r->pool == NULL) {
        return NGX_ERROR;
    }
    for (ngx_pool_cleanup_t *cln = r->pool->cleanup; cln; cln = cln->next) {
        if (cln->handler != &ngx_http_modsecurity_cleanup || cln->data == NULL) {
            continue;
        }
        ctx = cln->data;
        if (ctx->r != r || ctx->modsec_transaction == NULL ||
            ctx->request_policy_superseded || ctx->intervention_triggered ||
            ctx->logged || ctx->request_error_status != 0 ||
            ctx->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE ||
            ctx->contract.engine_decision != MSCONNECTOR_TRANSACTION_DECISION_ALLOW ||
            ngx_http_modsecurity_same_policy(ctx->lifetime.conf, mcf)) {
            continue;
        }
        if (msconnector_transaction_contract_supersede_response(&ctx->contract, 0U) !=
            MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
            return NGX_ERROR;
        }
        ctx->request_policy_superseded = 1;
    }
    return NGX_OK;
}

ngx_http_modsecurity_ctx_t *
ngx_http_modsecurity_get_module_ctx(ngx_http_request_t *r)
{
    ngx_http_modsecurity_ctx_t *ctx;
    const ngx_http_modsecurity_conf_t *mcf;

    if (r == NULL || r->pool == NULL) {
        return NULL;
    }
    mcf = ngx_http_get_module_loc_conf(r, ngx_http_modsecurity_module);
    if (mcf == NULL || mcf->enable != 1) {
        return NULL;
    }
    ctx = ngx_http_get_module_ctx(r, ngx_http_modsecurity_module);
    if (ctx != NULL && ctx->r == r && ctx->modsec_transaction != NULL &&
        !ctx->request_policy_superseded &&
        (ngx_http_modsecurity_same_policy(ctx->lifetime.conf, mcf) ||
         ngx_http_modsecurity_is_block_error_page(r, ctx))) {
        return ctx;
    }
    for (ngx_pool_cleanup_t *cln = r->pool->cleanup; cln; cln = cln->next) {
        if (cln->handler != &ngx_http_modsecurity_cleanup || cln->data == NULL) {
            continue;
        }
        ctx = cln->data;
        /* Subrequests may share this pool; they never inherit another
         * request's transaction or error-page exemption. */
        if (ctx->r == r && ctx->modsec_transaction != NULL &&
            ((!ctx->intervention_triggered && !ctx->logged &&
              !ctx->request_policy_superseded && ctx->request_error_status == 0 &&
              ctx->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE &&
              ctx->contract.engine_decision == MSCONNECTOR_TRANSACTION_DECISION_ALLOW &&
              ngx_http_modsecurity_same_policy(ctx->lifetime.conf, mcf)) ||
             ngx_http_modsecurity_is_block_error_page(r, ctx))) {
            ngx_http_set_ctx(r, ctx, ngx_http_modsecurity_module)
            return ctx;
        }
    }
    return NULL;
}

ngx_int_t
ngx_http_modsecurity_log_request_contexts(ngx_http_request_t *r)
{
    ngx_int_t result = NGX_OK;
    ngx_http_modsecurity_ctx_t *ctx;

    if (r == NULL || r->pool == NULL) {
        return NGX_ERROR;
    }
    for (ngx_pool_cleanup_t *cln = r->pool->cleanup; cln; cln = cln->next) {
        if (cln->handler != &ngx_http_modsecurity_cleanup || cln->data == NULL) {
            continue;
        }
        ctx = cln->data;
        if (ctx->r == r && ngx_http_modsecurity_log_context(ctx) != NGX_OK) {
            result = NGX_ERROR;
        }
    }
    return result;
}

char *
ngx_conf_set_rules(ngx_conf_t *cf, ngx_command_t *cmd, void *conf)
{
    (void)cmd;
    int                                res;
    const char                        *rules;
    const ngx_str_t                   *value;
    const char                        *error = NULL;
    ngx_http_modsecurity_pcre_pool_snapshot_t old_pool;
    ngx_http_modsecurity_conf_t       *mcf = conf;
    ngx_http_modsecurity_main_conf_t  *mmcf;

    value = cf->args->elts;
    rules = ngx_str_to_char(value[1], cf->pool);

    if (rules == (char *)-1) {
        return NGX_CONF_ERROR;
    }

    old_pool = ngx_http_modsecurity_pcre_malloc_init(cf->pool);
    res = msc_rules_add(mcf->rules_set, rules, &error);
    ngx_http_modsecurity_pcre_malloc_done(old_pool);

    if (res < 0) {
        dd("Failed to load the rules: '%s' - reason: '%s'", rules, error);
        return ngx_http_modsecurity_rules_error(cf, error);
    }
    mcf->rules_configured = 1;

    mmcf = ngx_http_conf_get_module_main_conf(cf, ngx_http_modsecurity_module);
    mmcf->rules_inline += res;

    return NGX_CONF_OK;
}


char *
ngx_conf_set_rules_file(ngx_conf_t *cf, ngx_command_t *cmd, void *conf)
{
    (void)cmd;
    int                                res;
    const char                        *rules_set;
    const ngx_str_t                   *value;
    const char                        *error = NULL;
    ngx_http_modsecurity_pcre_pool_snapshot_t old_pool;
    ngx_http_modsecurity_conf_t       *mcf = conf;
    ngx_http_modsecurity_main_conf_t  *mmcf;

    value = cf->args->elts;
    rules_set = ngx_str_to_char(value[1], cf->pool);

    if (rules_set == (char *)-1) {
        return NGX_CONF_ERROR;
    }

    old_pool = ngx_http_modsecurity_pcre_malloc_init(cf->pool);
    res = msc_rules_add_file(mcf->rules_set, rules_set, &error);
    ngx_http_modsecurity_pcre_malloc_done(old_pool);

    if (res < 0) {
        dd("Failed to load the rules from: '%s' - reason: '%s'", rules_set, error);
        return ngx_http_modsecurity_rules_error(cf, error);
    }
    mcf->rules_configured = 1;

    mmcf = ngx_http_conf_get_module_main_conf(cf, ngx_http_modsecurity_module);
    mmcf->rules_file += res;

    return NGX_CONF_OK;
}


char *
ngx_conf_set_rules_remote(ngx_conf_t *cf, ngx_command_t *cmd, void *conf)
{
    (void)cf;
    (void)cmd;
    (void)conf;
    return "remote rule loading is disabled by security policy";
}


char *ngx_conf_set_transaction_id(ngx_conf_t *cf, ngx_command_t *cmd, void *conf) {
    (void)cmd;
    ngx_str_t                         *value;
    ngx_http_complex_value_t           cv;
    ngx_http_compile_complex_value_t   ccv;
    ngx_http_modsecurity_conf_t *mcf = conf;

    value = cf->args->elts;

    ngx_memzero(&ccv, sizeof(ngx_http_compile_complex_value_t));

    ccv.cf = cf;
    ccv.value = &value[1];
    ccv.complex_value = &cv;
    /* ngx_http_complex_value() reports every generated byte in s.len. The
     * request path validates those exact bytes and adds its own C terminator
     * after copying, so do not inject a synthetic NUL into the value. */
    ccv.zero = 0;

    if (ngx_http_compile_complex_value(&ccv) != NGX_OK) {
        return NGX_CONF_ERROR;
    }

    mcf->transaction_id = ngx_palloc(cf->pool, sizeof(ngx_http_complex_value_t));
    if (mcf->transaction_id == NULL) {
        return NGX_CONF_ERROR;
    }

    *mcf->transaction_id = cv;
    mcf->common_config.transaction_id = ngx_str_to_char(value[1], cf->pool);
    if (mcf->common_config.transaction_id == (char *)-1) {
        return NGX_CONF_ERROR;
    }

    return NGX_CONF_OK;
}

static char *
ngx_conf_set_phase4_mode(ngx_conf_t *cf, ngx_command_t *cmd, void *conf)
{
    (void)cmd;
    ngx_http_modsecurity_conf_t *mcf = conf;
    if (mcf->phase4_mode != NGX_CONF_UNSET_UINT) {
        return "is duplicate";
    }
    const ngx_str_t *value = cf->args->elts;
    const char *mode = ngx_str_to_char(value[1], cf->pool);
    enum msconnector_phase4_mode parsed;
    if (mode == (char *)-1 || mode == NULL) {
        return NGX_CONF_ERROR;
    }
    if (!msconnector_parse_phase4_mode(mode, &parsed)) {
        return "invalid value for modsecurity_phase4_mode (expected off|safe|strict)";
    }
    mcf->common_config.phase4_mode = parsed;
    mcf->phase4_mode = (ngx_uint_t) parsed;
    return NGX_CONF_OK;
}

static char *
ngx_conf_set_phase4_log(ngx_conf_t *cf, ngx_command_t *cmd, void *conf)
{
    ngx_http_modsecurity_conf_t *mcf = conf;
    ngx_str_t *value = cf->args->elts;
    ngx_open_file_t *event_file;
    ngx_pool_cleanup_t *cleanup;
    const char *path;
    int fd = -1;

    (void)cmd;

    if (mcf->phase4_log_file != NGX_CONF_UNSET_PTR) {
        return "is duplicate";
    }
    if (value[1].len == 0U || value[1].data == NULL ||
        ngx_strlchr(value[1].data, value[1].data + value[1].len, '\0') != NULL) {
        return "invalid modsecurity_phase4_log path";
    }

    path = ngx_str_to_char(value[1], cf->pool);
    if (path == (char *)-1 || path == NULL) {
        return NGX_CONF_ERROR;
    }

    event_file = ngx_pcalloc(cf->pool, sizeof(*event_file));
    if (event_file == NULL) {
        return NGX_CONF_ERROR;
    }
    event_file->fd = NGX_INVALID_FILE;

    /* The cleanup is installed before ownership can transfer from Common, so
     * every successful open has exactly one owning cleanup in this cycle.
     * It is deliberately not registered in cycle->open_files: NGINX's
     * generic reopen routine would re-open the pathname without Common's
     * no-follow, regular-file, ownership, and 0600 checks. */
    cleanup = ngx_pool_cleanup_add(cf->pool, 0);
    if (cleanup == NULL) {
        return NGX_CONF_ERROR;
    }
    cleanup->handler = ngx_http_modsecurity_cleanup_phase4_log;
    cleanup->data = event_file;

    if (!msconnector_open_private_event_file(path, &fd)) {
        cleanup->handler = NULL;
        cleanup->data = NULL;
        ngx_conf_log_error(NGX_LOG_EMERG, cf, ngx_errno,
            "modsecurity_phase4_log \"%V\" is not a secure private event file",
            &value[1]);
        return NGX_CONF_ERROR;
    }

    event_file->fd = (ngx_fd_t)fd;
    event_file->name = value[1];
    mcf->phase4_log_path = value[1];
    mcf->phase4_log_file = event_file;
    mcf->common_config.phase4_log_path = path;

    return NGX_CONF_OK;
}

static char *
ngx_conf_set_common_flag_slot(ngx_conf_t *cf, ngx_command_t *cmd, void *conf)
{
    ngx_http_modsecurity_conf_t *mcf = conf;
    const ngx_str_t *value = cf->args->elts;
    const char *flag = ngx_str_to_char(value[1], cf->pool);
    enum msconnector_bool_option parsed;
    char *rc;

    if (flag == (char *)-1 || flag == NULL) {
        return NGX_CONF_ERROR;
    }
    if (!msconnector_parse_bool(flag, &parsed)) {
        return "invalid boolean value";
    }
    rc = ngx_conf_set_flag_slot(cf, cmd, conf);
    if (rc != NGX_CONF_OK) {
        return rc;
    }
    if (cmd->offset == offsetof(ngx_http_modsecurity_conf_t, enable)) {
        mcf->common_config.enable = parsed;
    } else if (cmd->offset == offsetof(ngx_http_modsecurity_conf_t, use_error_log)) {
        mcf->common_config.use_error_log = parsed;
    }
    return NGX_CONF_OK;
}

/* A unit is deliberately not accepted: this host-specific contract is an
 * integer number of milliseconds, with zero disabling the measurement. */
static char *
ngx_conf_set_engine_call_budget(ngx_conf_t *cf, ngx_command_t *cmd, void *conf)
{
    ngx_http_modsecurity_conf_t *mcf = conf;
    ngx_str_t *value = cf->args->elts;
    ngx_int_t parsed;

    (void)cmd;
    if (mcf->engine_call_budget_ms != NGX_CONF_UNSET_UINT) return "is duplicate";
    parsed = ngx_atoi(value[1].data, value[1].len);
    if (parsed == NGX_ERROR ||
        (uint64_t)parsed > UINT64_MAX / UINT64_C(1000000)) {
        return "invalid value for modsecurity_engine_call_budget_ms";
    }
    mcf->engine_call_budget_ms = (ngx_uint_t)parsed;
    return NGX_CONF_OK;
}

static ngx_conf_enum_t ngx_http_modsecurity_early_hints[] = {
    { ngx_string("drop"), NGX_HTTP_MODSECURITY_EARLY_HINTS_DROP },
    { ngx_string("pass"), NGX_HTTP_MODSECURITY_EARLY_HINTS_PASS },
    { ngx_null_string, 0 }
};

static ngx_command_t ngx_http_modsecurity_commands[] =  {
  {
    ngx_string("modsecurity_early_hints"),
    NGX_HTTP_LOC_CONF|NGX_HTTP_SRV_CONF|NGX_HTTP_MAIN_CONF|NGX_CONF_TAKE1,
    ngx_conf_set_enum_slot,
    NGX_HTTP_LOC_CONF_OFFSET,
    offsetof(ngx_http_modsecurity_conf_t, early_hints),
    &ngx_http_modsecurity_early_hints
  },
  {
    ngx_string(MSCONNECTOR_DIRECTIVE_MODSECURITY),
    NGX_HTTP_LOC_CONF|NGX_HTTP_SRV_CONF|NGX_HTTP_MAIN_CONF|NGX_CONF_FLAG,
    ngx_conf_set_common_flag_slot,
    NGX_HTTP_LOC_CONF_OFFSET,
    offsetof(ngx_http_modsecurity_conf_t, enable),
    NULL
  },
  {
    ngx_string(MSCONNECTOR_DIRECTIVE_RULES),
    NGX_HTTP_LOC_CONF|NGX_HTTP_SRV_CONF|NGX_HTTP_MAIN_CONF|NGX_CONF_TAKE1,
    ngx_conf_set_rules,
    NGX_HTTP_LOC_CONF_OFFSET,
    offsetof(ngx_http_modsecurity_conf_t, enable),
    NULL
  },
  {
    ngx_string(MSCONNECTOR_DIRECTIVE_RULES_FILE),
    NGX_HTTP_LOC_CONF|NGX_HTTP_SRV_CONF|NGX_HTTP_MAIN_CONF|NGX_CONF_TAKE1,
    ngx_conf_set_rules_file,
    NGX_HTTP_LOC_CONF_OFFSET,
    offsetof(ngx_http_modsecurity_conf_t, enable),
    NULL
  },
  {
    ngx_string(MSCONNECTOR_DIRECTIVE_RULES_REMOTE),
    NGX_HTTP_LOC_CONF|NGX_HTTP_SRV_CONF|NGX_HTTP_MAIN_CONF|NGX_CONF_TAKE2,
    ngx_conf_set_rules_remote,
    NGX_HTTP_LOC_CONF_OFFSET,
    offsetof(ngx_http_modsecurity_conf_t, enable),
    NULL
  },
  {
    ngx_string(MSCONNECTOR_DIRECTIVE_TRANSACTION_ID),
    NGX_HTTP_LOC_CONF|NGX_HTTP_SRV_CONF|NGX_HTTP_MAIN_CONF|NGX_CONF_TAKE1,
    ngx_conf_set_transaction_id,
    NGX_HTTP_LOC_CONF_OFFSET,
    0,
    NULL
  },
  {
    ngx_string(MSCONNECTOR_DIRECTIVE_PHASE4_MODE),
    NGX_HTTP_LOC_CONF|NGX_HTTP_SRV_CONF|NGX_HTTP_MAIN_CONF|NGX_CONF_TAKE1,
    ngx_conf_set_phase4_mode,
    NGX_HTTP_LOC_CONF_OFFSET,
    0,
    NULL
  },
  {
    ngx_string("modsecurity_phase4_streaming_only"),
    NGX_HTTP_LOC_CONF|NGX_HTTP_SRV_CONF|NGX_HTTP_MAIN_CONF|NGX_CONF_FLAG,
    ngx_conf_set_flag_slot,
    NGX_HTTP_LOC_CONF_OFFSET,
    offsetof(ngx_http_modsecurity_conf_t, phase4_streaming_only),
    NULL
  },
  {
    ngx_string(MSCONNECTOR_DIRECTIVE_PHASE4_LOG),
    NGX_HTTP_LOC_CONF|NGX_HTTP_SRV_CONF|NGX_HTTP_MAIN_CONF|NGX_CONF_TAKE1,
    ngx_conf_set_phase4_log,
    NGX_HTTP_LOC_CONF_OFFSET,
    0,
    NULL
  },
  {
    ngx_string("modsecurity_engine_call_budget_ms"),
    NGX_HTTP_LOC_CONF|NGX_HTTP_SRV_CONF|NGX_HTTP_MAIN_CONF|NGX_CONF_TAKE1,
    ngx_conf_set_engine_call_budget,
    NGX_HTTP_LOC_CONF_OFFSET,
    0,
    NULL
  },
  {
    ngx_string(MSCONNECTOR_DIRECTIVE_USE_ERROR_LOG),
    NGX_HTTP_LOC_CONF|NGX_HTTP_SRV_CONF|NGX_HTTP_MAIN_CONF|NGX_CONF_FLAG,
    ngx_conf_set_common_flag_slot,
    NGX_HTTP_LOC_CONF_OFFSET,
    offsetof(ngx_http_modsecurity_conf_t, use_error_log),
    NULL
  },
  ngx_null_command
};


static ngx_http_module_t ngx_http_modsecurity_ctx = {
    NULL,                                  /* preconfiguration */
    ngx_http_modsecurity_init,             /* postconfiguration */

    ngx_http_modsecurity_create_main_conf, /* create main configuration */
    ngx_http_modsecurity_init_main_conf,   /* init main configuration */

    NULL,                                  /* create server configuration */
    NULL,                                  /* merge server configuration */

    ngx_http_modsecurity_create_conf,      /* create location configuration */
    ngx_http_modsecurity_merge_conf        /* merge location configuration */
};


ngx_module_t ngx_http_modsecurity_module = {
    NGX_MODULE_V1,
    &ngx_http_modsecurity_ctx,             /* module context */
    ngx_http_modsecurity_commands,         /* module directives */
    NGX_HTTP_MODULE,                       /* module type */
    NULL,                                  /* init master */
    NULL,                                  /* init module */
    NULL,                                  /* init process */
    NULL,                                  /* init thread */
    NULL,                                  /* exit thread */
    NULL,                                  /* exit process */
    NULL,                                  /* exit master */
    NGX_MODULE_V1_PADDING
};


static ngx_int_t
ngx_http_modsecurity_init(ngx_conf_t *cf)
{
    ngx_http_handler_pt *h_access;
    ngx_http_handler_pt *h_log;
    ngx_http_core_main_conf_t *cmcf;
    ngx_int_t rc = 0;

    cmcf = ngx_http_conf_get_module_main_conf(cf, ngx_http_core_module);
    if (cmcf == NULL)
    {
        dd("We are not sure how this returns, NGINX doesn't seem to think it will ever be null");
        return NGX_ERROR;
    }
    /**
     *
     * We want to process everything in the NGX_HTTP_ACCESS_PHASE because we need to allow
     * ngx_http_limit_*_module to run
     *
     */

    h_access = ngx_array_push(&cmcf->phases[NGX_HTTP_ACCESS_PHASE].handlers);
    if (h_access == NULL)
    {
        dd("Not able to create a new NGX_HTTP_ACCESS_PHASE handle");
        return NGX_ERROR;
    }
    *h_access = ngx_http_modsecurity_access_handler;

#if defined(nginx_version) && nginx_version >= 1013004
    /* Another access module can complete satisfy-any before our handler runs. */
    ngx_http_handler_pt *h_precontent =
        ngx_array_push(&cmcf->phases[NGX_HTTP_PRECONTENT_PHASE].handlers);
    if (h_precontent == NULL) {
        return NGX_ERROR;
    }
    *h_precontent = ngx_http_modsecurity_precontent_handler;
#endif

    /* Process the final native NGINX log phase for this transaction. */
    h_log = ngx_array_push(&cmcf->phases[NGX_HTTP_LOG_PHASE].handlers);
    if (h_log == NULL)
    {
        dd("Not able to create a new NGX_HTTP_LOG_PHASE handle");
        return NGX_ERROR;
    }
    *h_log = ngx_http_modsecurity_log_handler;


    rc = ngx_http_modsecurity_request_body_filter_init();
    if (rc != NGX_OK) {
        return rc;
    }

    rc = ngx_http_modsecurity_header_filter_init();
    if (rc != NGX_OK) {
        return rc;
    }

    rc = ngx_http_modsecurity_body_filter_init();
    if (rc != NGX_OK) {
        return rc;
    }

    return NGX_OK;
}


static void *
ngx_http_modsecurity_create_main_conf(ngx_conf_t *cf)
{
    ngx_pool_cleanup_t                *cln;
    ngx_http_modsecurity_main_conf_t  *conf;

    conf = (ngx_http_modsecurity_main_conf_t *) ngx_pcalloc(cf->pool,
                                    sizeof(ngx_http_modsecurity_main_conf_t));

    if (conf == NULL)
    {
        return NGX_CONF_ERROR;
    }

    /* ngx_pcalloc() zero-initializes the remaining main configuration fields. */

    cln = ngx_pool_cleanup_add(cf->pool, 0);
    if (cln == NULL) {
        return NGX_CONF_ERROR;
    }

    cln->handler = ngx_http_modsecurity_cleanup_instance;
    cln->data = conf;

    conf->pool = cf->pool;

    /* Create our ModSecurity instance */
    conf->modsec = msc_init();
    if (conf->modsec == NULL)
    {
        dd("failed to create the ModSecurity instance");
        return NGX_CONF_ERROR;
    }

    /* Provide our connector information to LibModSecurity */
    msc_set_connector_info(conf->modsec, MODSECURITY_NGINX_WHOAMI);
    msc_set_log_cb(conf->modsec, ngx_http_modsecurity_log);

    dd ("main conf created at: '%p', instance is: '%p'", conf, conf->modsec);

    return conf;
}


static char *
ngx_http_modsecurity_init_main_conf(ngx_conf_t *cf, void *conf)
{
    const ngx_http_modsecurity_main_conf_t  *mmcf;
    msconnector_rule_load_stats        stats;

    mmcf = (ngx_http_modsecurity_main_conf_t *) conf;
    stats = ngx_http_modsecurity_rule_load_stats(mmcf);

    ngx_log_error(NGX_LOG_NOTICE, cf->log, 0,
                  "%s (rules loaded inline/local/remote: %ui/%ui/%ui)",
                  MODSECURITY_NGINX_WHOAMI, (ngx_uint_t) stats.inline_rules,
                  (ngx_uint_t) stats.file_rules,
                  (ngx_uint_t) stats.remote_rules);
    ngx_log_error(NGX_LOG_NOTICE, cf->log, 0,
                  "libmodsecurity3 version %s.%s.%s",
                  MODSECURITY_MAJOR, MODSECURITY_MINOR, MODSECURITY_PATCHLEVEL);

    return NGX_CONF_OK;
}


static void *
ngx_http_modsecurity_create_conf(ngx_conf_t *cf)
{
    ngx_pool_cleanup_t           *cln;
    ngx_http_modsecurity_conf_t  *conf;

    conf = (ngx_http_modsecurity_conf_t *) ngx_pcalloc(cf->pool,
                                         sizeof(ngx_http_modsecurity_conf_t));

    if (conf == NULL)
    {
        dd("Failed to allocate space for ModSecurity configuration");
        return NGX_CONF_ERROR;
    }

    /* ngx_pcalloc() zero-initializes fields before their explicit NGINX
     * sentinels are set below. */

    msconnector_config_init(&conf->common_config);
    conf->enable = NGX_CONF_UNSET;
    conf->rules_set = msc_create_rules_set();
    conf->rules_identity = conf;
    conf->pool = cf->pool;
    conf->transaction_id = NGX_CONF_UNSET_PTR;
    conf->use_error_log = NGX_CONF_UNSET;
    conf->early_hints = NGX_CONF_UNSET_UINT;
    conf->phase4_mode = NGX_CONF_UNSET_UINT;
    conf->phase4_streaming_only = NGX_CONF_UNSET;
    conf->engine_call_budget_ms = NGX_CONF_UNSET_UINT;
    /* These values are inherited with ngx_conf_merge_ptr_value().  They must
     * use NGINX's unset sentinel here: NULL is a valid merged value for the
     * log and causes a child location to suppress a server-level setting. */
    conf->phase4_log_file = NGX_CONF_UNSET_PTR;
    conf->phase4_log_path.len = 0;
    conf->phase4_log_path.data = NULL;
#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
    conf->sanity_checks_enabled = NGX_CONF_UNSET;
#endif

    cln = ngx_pool_cleanup_add(cf->pool, 0);
    if (cln == NULL) {
        dd("failed to create the ModSecurity configuration cleanup");
        return NGX_CONF_ERROR;
    }

    cln->handler = ngx_http_modsecurity_cleanup_rules;
    cln->data = conf;

    dd ("conf created at: '%p'", conf);

    return conf;
}


static char *
ngx_http_modsecurity_merge_conf(ngx_conf_t *cf, void *parent, void *child)
{
    ngx_http_modsecurity_conf_t *p = parent;
    ngx_http_modsecurity_conf_t *c = child;
#if defined(MODSECURITY_DDEBUG) && (MODSECURITY_DDEBUG)
    ngx_http_core_loc_conf_t *clcf = ngx_http_conf_get_module_loc_conf(cf, ngx_http_core_module);
#endif
    int rules;
    const char *error = NULL;

    /* The callback context is otherwise used only by debug diagnostics. */
    (void) cf;

    dd("merging loc config [%s] - parent: '%p' child: '%p'",
        ngx_str_to_char(clcf->name, cf->pool), parent,
        child);

    dd("                  state - parent: '%d' child: '%d'",
        (int) c->enable, (int) p->enable);

    if (!msconnector_config_merge(&c->common_config, &p->common_config, &c->common_config)) {
        return "invalid common ModSecurity configuration";
    }
    msconnector_config_apply_defaults(&c->common_config);
    if (!msconnector_config_validate(&c->common_config, NULL, 0)) {
        return "invalid common ModSecurity configuration";
    }

    ngx_conf_merge_value(c->enable, p->enable, c->common_config.enable);
    ngx_conf_merge_ptr_value(c->transaction_id, p->transaction_id, NULL);
    ngx_conf_merge_value(c->use_error_log, p->use_error_log, c->common_config.use_error_log);
    ngx_conf_merge_uint_value(c->early_hints, p->early_hints,
        NGX_HTTP_MODSECURITY_EARLY_HINTS_DROP);
    ngx_conf_merge_uint_value(c->phase4_mode, p->phase4_mode, (ngx_uint_t) c->common_config.phase4_mode);
    ngx_conf_merge_value(c->phase4_streaming_only, p->phase4_streaming_only, 0);
    ngx_conf_merge_uint_value(c->engine_call_budget_ms, p->engine_call_budget_ms, 0U);
    if (c->phase4_log_file == NGX_CONF_UNSET_PTR) {
        if (p->phase4_log_file == NGX_CONF_UNSET_PTR) {
            c->phase4_log_file = NULL;
            c->phase4_log_path.len = 0U;
            c->phase4_log_path.data = NULL;
        } else {
            /* Inherited children borrow the one descriptor owned by the
             * parent-cycle cleanup. A child directive owns a separate
             * descriptor and cleanup, so no child cleanup can close a parent
             * descriptor during overlapping reload lifetimes. */
            c->phase4_log_file = p->phase4_log_file;
            c->phase4_log_path = p->phase4_log_path;
        }
    }
#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
    ngx_conf_merge_value(c->sanity_checks_enabled, p->sanity_checks_enabled, 0);
#endif

#if defined(MODSECURITY_DDEBUG) && (MODSECURITY_DDEBUG)
    dd("PARENT RULES");
    msc_rules_dump(p->rules_set);
    dd("CHILD RULES");
    msc_rules_dump(c->rules_set);
#endif
    rules = msc_rules_merge(c->rules_set, p->rules_set, &error);

    if (rules < 0) {
        return ngx_http_modsecurity_rules_error(cf, error);
    }
    if (!c->rules_configured) {
        c->rules_identity = p->rules_identity;
    }

#if defined(MODSECURITY_DDEBUG) && (MODSECURITY_DDEBUG)
    dd("NEW CHILD RULES");
    msc_rules_dump(c->rules_set);
#endif
    return NGX_CONF_OK;
}


static void
ngx_http_modsecurity_cleanup_instance(void *data)
{
    ngx_http_modsecurity_pcre_pool_snapshot_t old_pool;
    ngx_http_modsecurity_main_conf_t  *mmcf;

    mmcf = (ngx_http_modsecurity_main_conf_t *) data;

    dd("deleting a main conf -- instance is: \"%p\"", mmcf->modsec);

    old_pool = ngx_http_modsecurity_pcre_malloc_init(mmcf->pool);
    msc_cleanup(mmcf->modsec);
    ngx_http_modsecurity_pcre_malloc_done(old_pool);
}


static void
ngx_http_modsecurity_cleanup_rules(void *data)
{
    ngx_http_modsecurity_pcre_pool_snapshot_t old_pool;
    ngx_http_modsecurity_conf_t  *mcf;

    mcf = (ngx_http_modsecurity_conf_t *) data;

    dd("deleting a loc conf -- RuleSet is: \"%p\"", mcf->rules_set);

    old_pool = ngx_http_modsecurity_pcre_malloc_init(mcf->pool);
    msc_rules_cleanup(mcf->rules_set);
    ngx_http_modsecurity_pcre_malloc_done(old_pool);
}


static void
ngx_http_modsecurity_cleanup_phase4_log(void *data)
{
    ngx_open_file_t *event_file = data;
    ngx_fd_t fd;

    if (event_file == NULL || event_file->fd == NGX_INVALID_FILE) {
        return;
    }

    /* Set the state invalid before close so repeated pool cleanup or an
     * error-path invocation cannot close a recycled descriptor. Each process
     * has its own inherited copy after fork; closing this copy cannot revoke a
     * draining worker's still-valid copy. */
    fd = event_file->fd;
    event_file->fd = NGX_INVALID_FILE;
    (void)ngx_close_file(fd);
}


/* vi:set ft=c ts=4 sw=4 et fdm=marker: */
