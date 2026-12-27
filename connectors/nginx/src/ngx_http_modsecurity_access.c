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
#include <stdint.h>

#ifndef MODSECURITY_DDEBUG
#define MODSECURITY_DDEBUG 0
#endif
#include "ddebug.h"

#include "ngx_http_modsecurity_common.h"
#include "ngx_http_modsecurity_mapper.h"
#include "ngx_http_modsecurity_request_completion.h"
#include "msconnector/event.h"
#include "msconnector/native_result.h"

#define NGX_HTTP_MODSECURITY_REQUEST_HEADER_FIELDS_TOO_LARGE 431

static void ngx_http_modsecurity_request_intervention_log_event(
    ngx_http_request_t *r, const ngx_http_modsecurity_conf_t *mcf,
    enum msconnector_phase phase, const char *reason);

void
ngx_http_modsecurity_request_read(ngx_http_request_t *r)
{
    ngx_http_modsecurity_ctx_t *ctx;

    ctx = ngx_http_modsecurity_get_module_ctx(r);

    /* Defensive: create_ctx() publishes the context only once it is complete,
     * so the post handler should always find it (upstream #411). */
    if (ctx == NULL) {
        ngx_log_error(NGX_LOG_ALERT, r->connection->log, 0,
                      "ModSecurity: no context in the request body "
                      "post handler");
        ngx_http_finalize_request(r, NGX_HTTP_INTERNAL_SERVER_ERROR);
        return;
    }

    if (ctx->waiting_more_body)
    {
        ctx->waiting_more_body = 0;
        r->write_event_handler = ngx_http_core_run_phases;
        ngx_http_core_run_phases(r);
    }
}


/* A positive host status is not proof of a rule intervention. In particular,
 * URI/native and allocation failures also return HTTP error statuses. */
static int
ngx_http_modsecurity_request_has_rule_decision(
    const ngx_http_modsecurity_ctx_t *ctx)
{
    if (ctx == NULL ||
        ctx->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        return 0;
    }
    return ctx->contract.engine_decision == MSCONNECTOR_TRANSACTION_DECISION_BLOCK ||
        ctx->contract.engine_decision == MSCONNECTOR_TRANSACTION_DECISION_REDIRECT ||
        ctx->contract.engine_decision == MSCONNECTOR_TRANSACTION_DECISION_RATE_LIMIT;
}

/* Request-phase interventions happen before NGINX has committed a response.
 * Keep the source event in this actual access/body path so its integration
 * mode comes from the selected native module rather than a report collector. */
static void
ngx_http_modsecurity_request_intervention_log_event(ngx_http_request_t *r,
    const ngx_http_modsecurity_conf_t *mcf, enum msconnector_phase phase,
    const char *reason)
{
    msconnector_event event;
    const ngx_http_modsecurity_ctx_t *ctx;
    const char *event_name;
    const char *rule_id;
    const char *wanted;
    int body_limit;
    ngx_http_modsecurity_event_request_metadata_t request_metadata;

    if (r == NULL || mcf == NULL || mcf->phase4_log_file == NULL ||
        mcf->phase4_log_file->fd == NGX_INVALID_FILE) {
        return;
    }

    ctx = ngx_http_modsecurity_get_module_ctx(r);
    if (!ngx_http_modsecurity_request_has_rule_decision(ctx)) {
        return;
    }
    body_limit = phase == MSCONNECTOR_PHASE_REQUEST_BODY && ctx != NULL &&
        ctx->native_request_body_limit_rejection;
    wanted = !body_limit && ctx != NULL && ctx->last_intervention_status >= 300 &&
        ctx->last_intervention_status < 400 ? "redirect" : "deny";
    request_metadata = ngx_http_modsecurity_event_request_metadata(r);

    msconnector_event_init(&event);
    event.meta.message_id = body_limit ? MSCONN_EVENT_BODY_LIMIT :
        MSCONN_EVENT_REQUEST_BLOCKED;
    event.meta.level = msconnector_event_default_level(event.meta.message_id);
    event.meta.message = msconnector_event_default_message(event.meta.message_id);
    if (body_limit) {
        event_name = "body_limit";
    } else if (phase == MSCONNECTOR_PHASE_REQUEST_BODY) {
        event_name = "phase2_intervention";
    } else {
        event_name = "phase1_intervention";
    }
    event.meta.event = event_name;
    event.meta.connector = "nginx";
    event.meta.integration_mode = "native-nginx-http-module";
    event.meta.transaction_id = ctx != NULL && ctx->event_transaction_id.len > 0U
        ? (const char *)ctx->event_transaction_id.data : "";
    event.decision.phase = phase;
    event.decision.status = MSCONNECTOR_STATUS_BLOCKED;
    event.decision.action = wanted;
    event.decision.requested_action = wanted;
    event.decision.actual_action = "";
    if (body_limit || ctx == NULL) {
        rule_id = "";
    } else {
        rule_id = ctx->last_intervention_rule_id;
    }
    event.decision.rule_id = rule_id;
    event.decision.reason = body_limit ? "request_body_limit_exceeded" : reason;
    event.http.http_status = ctx != NULL && ctx->last_intervention_status > 0
        ? (int)ctx->last_intervention_status : NGX_HTTP_FORBIDDEN;
    /* The access return requests a status; core has not sent it yet. */
    event.http.visible_http_status = 0;
    event.http.transport_result = "not_observable";
    event.request.method = request_metadata.method;
    event.request.uri = request_metadata.uri;
    event.body.content_type = request_metadata.content_type;
    event.body.limit_outcome = body_limit ? "reject" : NULL;

    if (!ngx_http_modsecurity_write_event_jsonl(
            r, mcf, &event,
            "modsecurity request intervention event serialization failed",
            "modsecurity request intervention log write failed")) {
        return;
    }
}


/* Keep native, host/protocol, and independent body-budget failures distinct.
 * A later failed event write must never replace the original cause. */
static msconnector_transaction_error_class
ngx_http_modsecurity_request_error_cause(
    const ngx_http_modsecurity_ctx_t *ctx, ngx_int_t result)
{
    if (ctx->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        return ctx->contract.error_class;
    }
    if (result == NGX_HTTP_REQUEST_ENTITY_TOO_LARGE) {
        return MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT;
    }
    if (result == NGX_HTTP_BAD_REQUEST ||
        result == NGX_HTTP_REQUEST_URI_TOO_LARGE ||
        result == NGX_HTTP_MODSECURITY_REQUEST_HEADER_FIELDS_TOO_LARGE) {
        return MSCONNECTOR_TRANSACTION_ERROR_PROTOCOL;
    }
    return MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR;
}

static const char *
ngx_http_modsecurity_request_error_message_id(
    msconnector_transaction_error_class cause)
{
    switch (cause) {
    case MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT:
        return MSCONN_EVENT_BODY_LIMIT;
    case MSCONNECTOR_TRANSACTION_ERROR_ENGINE_TIMEOUT:
        return MSCONN_EVENT_ENGINE_TIMEOUT;
    case MSCONNECTOR_TRANSACTION_ERROR_ENGINE_UNAVAILABLE:
        return MSCONN_EVENT_ENGINE_UNAVAILABLE;
    case MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE:
        return MSCONN_EVENT_INVALID_ENGINE_RESPONSE;
    case MSCONNECTOR_TRANSACTION_ERROR_PROTOCOL:
        return MSCONN_EVENT_PROTOCOL_ERROR;
    case MSCONNECTOR_TRANSACTION_ERROR_CLIENT_CANCEL:
        return MSCONN_EVENT_CLIENT_CANCEL;
    case MSCONNECTOR_TRANSACTION_ERROR_UPSTREAM_DISCONNECT:
        return MSCONN_EVENT_UPSTREAM_DISCONNECT;
    default:
        return MSCONN_EVENT_CONNECTOR_ERROR;
    }
}

/* Claim one attempt before reaching the serializer or sink. Error events use
 * already-bounded canonical metadata, not another allocation/copy of the
 * request that may have failed validation. No client observation is invented. */
static void
ngx_http_modsecurity_request_error_log_event(ngx_http_request_t *r,
    const ngx_http_modsecurity_conf_t *mcf, ngx_http_modsecurity_ctx_t *ctx,
    enum msconnector_phase phase, msconnector_transaction_error_class cause)
{
    msconnector_event event;

    if (ctx->request_error_event_attempted) {
        return;
    }
    ctx->request_error_event_attempted = 1;
    if (mcf == NULL || mcf->phase4_log_file == NULL ||
        mcf->phase4_log_file->fd == NGX_INVALID_FILE) {
        return;
    }

    msconnector_event_init(&event);
    event.meta.message_id = ngx_http_modsecurity_request_error_message_id(cause);
    event.meta.level = msconnector_event_default_level(event.meta.message_id);
    event.meta.message = msconnector_event_default_message(event.meta.message_id);
    event.meta.event = phase == MSCONNECTOR_PHASE_REQUEST_BODY
        ? "phase2_error" : "phase1_error";
    event.meta.connector = "nginx";
    event.meta.integration_mode = "native-nginx-http-module";
    event.meta.transaction_id = ctx->contract.transaction_id;
    event.decision.phase = phase;
    event.decision.status = MSCONNECTOR_STATUS_ERROR;
    event.decision.action = "error";
    event.decision.requested_action = "error";
    event.decision.actual_action = "";
    event.decision.rule_id = "";
    event.decision.reason = msconnector_transaction_error_class_name(cause);
    event.http.http_status = ctx->request_error_status >= NGX_HTTP_BAD_REQUEST &&
        ctx->request_error_status <= 599 ? (int) ctx->request_error_status : 0;
    event.http.transport_result = "not_observable";
    event.request.method = ctx->contract.request_method;
    event.request.uri = ctx->contract.request_uri;
    event.body.content_type = ctx->contract.request_content_type;
    event.body.bytes_seen = ctx->request_body_bytes_seen;
    event.body.limit_outcome = cause == MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT
        ? "reject" : NULL;
    if (phase == MSCONNECTOR_PHASE_REQUEST_BODY &&
        cause == MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT &&
        ctx->native_request_body_limit_rejection) {
        event.body.bytes_inspected = ctx->request_body_bytes_seen;
        event.flags.body_truncated = ctx->request_body_evidence.bytes_retained <
            ctx->request_body_bytes_seen;
    }
    event.flags.eos_seen = phase == MSCONNECTOR_PHASE_REQUEST_BODY &&
        ctx->request_body_processed;
    if (cause == MSCONNECTOR_TRANSACTION_ERROR_ENGINE_TIMEOUT) {
        event.http.http_status = NGX_HTTP_GATEWAY_TIME_OUT;
        event.flags.timeout_stage = msconnector_phase_name(phase);
    }

    /* The request is already terminal. The strict writer diagnoses failure;
     * neither retrying this sink nor changing the original cause is safe. */
    (void)ngx_http_modsecurity_write_phase_event_jsonl(r, mcf, &event, "request");
}

static ngx_int_t
ngx_http_modsecurity_request_terminal_status(ngx_http_request_t *r,
    ngx_int_t status)
{
    if (r->header_sent) {
        r->connection->error = 1;
        return NGX_ERROR;
    }
    /* A technical failure is not an inspected request. Do not send it to
     * an upstream merely because nginx has a configured error_page. */
    r->error_page = 1;
    return status;
}

/* One boundary owns conversion of failed access/body results into terminal
 * request state and typed evidence. NGX_DONE/AGAIN/DECLINED are host control
 * values, not libModSecurity append results. Mode never changes this rule. */
static ngx_int_t
ngx_http_modsecurity_request_result(ngx_http_request_t *r,
    const ngx_http_modsecurity_conf_t *mcf, enum msconnector_phase phase,
    ngx_int_t result)
{
    ngx_http_modsecurity_ctx_t *ctx = ngx_http_modsecurity_get_module_ctx(r);
    msconnector_transaction_error_class cause;

    if (ctx == NULL) {
        return ngx_http_modsecurity_request_terminal_status(r,
            NGX_HTTP_INTERNAL_SERVER_ERROR);
    }
    if (ctx->request_error_status != 0) {
        return ngx_http_modsecurity_request_terminal_status(r, ctx->request_error_status);
    }
    if (ctx->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE &&
        (result == NGX_OK || result == NGX_DECLINED ||
         result == NGX_DONE || result == NGX_AGAIN)) {
        return result;
    }
    if (ngx_http_modsecurity_request_has_rule_decision(ctx) &&
        result == ctx->last_intervention_status) {
        return result;
    }

    cause = ngx_http_modsecurity_request_error_cause(ctx, result);
    if (ctx->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        (void)msconnector_transaction_contract_fail(&ctx->contract, cause, 0U);
    }
    ctx->intervention_triggered = 1;
    if (cause == MSCONNECTOR_TRANSACTION_ERROR_ENGINE_TIMEOUT) {
        ctx->request_error_status = NGX_HTTP_GATEWAY_TIME_OUT;
    } else if (result >= NGX_HTTP_BAD_REQUEST && result <= 599) {
        ctx->request_error_status = result;
    } else {
        ctx->request_error_status = NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    ctx->request_error_status = ngx_http_modsecurity_request_terminal_status(
        r, ctx->request_error_status);
    ngx_http_modsecurity_request_error_log_event(r, mcf, ctx, phase, cause);
    return ctx->request_error_status;
}

static ngx_int_t
ngx_http_modsecurity_validate_common_request_mapper(ngx_http_request_t *r)
{
    msconnector_request_mapper_contract contract;
    msconnector_request mapped_request;
    char mapper_error[128];
    ngx_int_t mapper_status = NGX_HTTP_INTERNAL_SERVER_ERROR;

    msconnector_request_mapper_contract_init(&contract);
    if (!ngx_http_modsecurity_map_request(r, &contract, &mapped_request,
            &mapper_status, mapper_error, sizeof(mapper_error))) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "modsecurity common request mapper validation failed: %s",
            mapper_error);
        return mapper_status;
    }

    return NGX_OK;
}

static ngx_int_t
ngx_http_modsecurity_set_request_hostname(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx)
{
#if defined(MODSECURITY_CHECK_VERSION) && MODSECURITY_VERSION_NUM >= 30130100
    const char *host_name;
    ngx_str_t hostname;

    hostname = ngx_http_modsecurity_http3_authority(r);
    if (r->headers_in.host != NULL && r->headers_in.host->value.len > 0U) {
        hostname = r->headers_in.host->value;
    } else if (hostname.len == 0U) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: request Host header is required");
        ctx->intervention_triggered = 1;
        return NGX_HTTP_BAD_REQUEST;
    }

    if (hostname.len > 0U) {
        host_name = ngx_str_to_char(hostname, r->pool);
        if (host_name == (char *)-1 || host_name == NULL) {
            return NGX_HTTP_INTERNAL_SERVER_ERROR;
        }
        if (msc_set_request_hostname(ctx->modsec_transaction,
                (const unsigned char *)host_name) != 1) {
            ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
                "ModSecurity: request hostname mapping failed");
            (void)msconnector_transaction_contract_fail(&ctx->contract,
                MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE, 0U);
            ctx->intervention_triggered = 1;
            return NGX_HTTP_INTERNAL_SERVER_ERROR;
        }
    }
#else
    (void)r;
    (void)ctx;
#endif

    return NGX_OK;
}

/* Connection and URI evaluation share this result boundary, not their native
 * calls or phase brackets. Only one is native phase success; the subsequent
 * dispatcher returns host statuses, which must not use append semantics. */
static ngx_int_t
ngx_http_modsecurity_request_native_result(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, int native_result, const char *phase_name)
{
    int result;

    if (!msconnector_native_phase_succeeded(native_result)) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: %s phase processing failed", phase_name);
        (void)msconnector_transaction_contract_fail(&ctx->contract,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE, 0U);
        ctx->intervention_triggered = 1;
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }

    dd("Processing intervention after %s", phase_name);
    result = ngx_http_modsecurity_process_intervention(ctx->modsec_transaction,
        r, 1);
    if (result != 0) {
        ctx->intervention_triggered = 1;
        return result > 0 ? result : NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    return NGX_OK;
}

static ngx_int_t
ngx_http_modsecurity_process_connection(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx)
{
    const char *client_addr;
    const char *server_addr;
    ngx_connection_t *connection;
    ngx_http_modsecurity_pcre_pool_snapshot_t old_pool;
    ngx_str_t addr_text;
    ngx_str_t server_address;
    u_char address[NGX_SOCKADDR_STRLEN];
    int client_port;
    int ret;
    int server_port;

    connection = r->connection;
    addr_text = connection->addr_text;
    client_port = ngx_inet_get_port(connection->sockaddr);
    server_port = ngx_inet_get_port(connection->local_sockaddr);
    client_addr = ngx_str_to_char(addr_text, r->pool);
    if (client_addr == (char *)-1 || client_addr == NULL) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: client address conversion failed");
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }

    server_address.len = NGX_SOCKADDR_STRLEN;
    server_address.data = address;
    if (ngx_connection_local_sockaddr(connection, &server_address, 0) != NGX_OK) {
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    server_addr = ngx_str_to_char(server_address, r->pool);
    if (server_addr == (char *)-1 || server_addr == NULL) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: server address conversion failed");
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }

    old_pool = ngx_http_modsecurity_pcre_malloc_init(r->pool);
    ret = msc_process_connection(ctx->modsec_transaction, client_addr,
        client_port, server_addr, server_port);
    ngx_http_modsecurity_pcre_malloc_done(old_pool);
    return ngx_http_modsecurity_request_native_result(r, ctx, ret, "connection");
}

static const char *
ngx_http_modsecurity_request_http_version(ngx_http_request_t *r)
{
    const char *http_version;

    switch (r->http_version) {
    case NGX_HTTP_VERSION_9:
        return "0.9";
    case NGX_HTTP_VERSION_10:
        return "1.0";
    case NGX_HTTP_VERSION_11:
        return "1.1";
#if defined(nginx_version) && nginx_version >= 1009005
    case NGX_HTTP_VERSION_20:
        return "2.0";
#endif
#if defined(NGX_HTTP_VERSION_30)
    case NGX_HTTP_VERSION_30:
        return "3.0";
#endif
    default:
        http_version = ngx_str_to_char(r->http_protocol, r->pool);
        if (http_version == (char *)-1) {
            return (const char *)-1;
        }
        if (http_version != NULL && strlen(http_version) > 5U &&
            strncmp("HTTP/", http_version, 5U) == 0) {
            return http_version + 5;
        }
        return "1.0";
    }
}

static ngx_int_t
ngx_http_modsecurity_process_request_uri(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx)
{
    const char *http_version;
    const char *method;
    const char *uri;
    ngx_http_modsecurity_pcre_pool_snapshot_t old_pool;
    int ret;

    http_version = ngx_http_modsecurity_request_http_version(r);
    uri = ngx_str_to_char(r->unparsed_uri, r->pool);
    method = ngx_str_to_char(ngx_http_modsecurity_original_method(r), r->pool);
    if (http_version == (const char *)-1 || uri == (char *)-1 ||
        method == (char *)-1 || uri == NULL || method == NULL) {
        dd("request URI or protocol conversion failed");
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }

    if (uri[0] == '?') {
        /* "http://host?query" has an empty path, which stands for "/". */
        char *target = ngx_pnalloc(r->pool, r->unparsed_uri.len + 2U);

        if (target == NULL) {
            return NGX_HTTP_INTERNAL_SERVER_ERROR;
        }
        target[0] = '/';
        ngx_memcpy(target + 1, uri, r->unparsed_uri.len + 1U);
        uri = target;
    }

    old_pool = ngx_http_modsecurity_pcre_malloc_init(r->pool);
    ctx->native_event_phase = MSCONNECTOR_PHASE_REQUEST_HEADERS;
    ctx->native_event_phase_active = 1;
    ret = msc_process_uri(ctx->modsec_transaction, uri, method, http_version);
    ctx->native_event_phase_active = 0;
    ngx_http_modsecurity_pcre_malloc_done(old_pool);
    return ngx_http_modsecurity_request_native_result(r, ctx, ret, "URI");
}

static ngx_int_t
ngx_http_modsecurity_add_request_headers(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx)
{
    ngx_str_t authority;
    const ngx_list_part_t *part;
    ngx_table_elt_t *data;
    const ngx_table_elt_t *header;
    ngx_uint_t index;

    part = &r->headers_in.headers.part;
    data = part->elts;
    index = 0U;
    while ((header = ngx_http_modsecurity_next_header(&part, &data,
            &index)) != NULL) {

        dd("Adding request header: %.*s with value %.*s",
            (int)header->key.len, header->key.data,
            (int)header->value.len, header->value.data);
        if (ngx_http_modsecurity_add_n_request_header(ctx,
                (const unsigned char *)header->key.data,
                header->key.len,
                (const unsigned char *)header->value.data,
                header->value.len) != 1) {
            ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
                "ModSecurity: failed to add request header for inspection");
            return NGX_ERROR;
        }
    }

    authority = ngx_http_modsecurity_http3_authority(r);
    if (authority.len > 0U &&
        ngx_http_modsecurity_add_n_request_header(ctx,
            (const unsigned char *)"Host", sizeof("Host") - 1U,
            authority.data, authority.len) != 1) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: failed to add HTTP/3 authority for inspection");
        return NGX_ERROR;
    }

    return NGX_OK;
}

static ngx_int_t
ngx_http_modsecurity_request_header_metrics(ngx_http_request_t *r,
    size_t *count, size_t *bytes)
{
    ngx_str_t authority;

    if (ngx_http_modsecurity_header_metrics(r == NULL ? NULL
            : &r->headers_in.headers, count, bytes) != NGX_OK) {
        return NGX_ERROR;
    }
    authority = ngx_http_modsecurity_http3_authority(r);
    if (authority.len == 0U) {
        return NGX_OK;
    }
    if (*count >= MSCONNECTOR_MAX_HEADER_COUNT ||
        authority.len > MSCONNECTOR_MAX_HEADER_VALUE_LENGTH ||
        sizeof("Host") - 1U > MSCONNECTOR_MAX_TOTAL_HEADER_BYTES - *bytes ||
        authority.len > MSCONNECTOR_MAX_TOTAL_HEADER_BYTES - *bytes -
            (sizeof("Host") - 1U)) {
        return NGX_ERROR;
    }
    ++*count;
    *bytes += sizeof("Host") - 1U + authority.len;
    return NGX_OK;
}

/* A native P1 completion is distinct from rule callbacks and host delivery.
 * Emit only from the actual no-intervention continuation below, before P2.
 * Request-event sink failure remains warning-only, as with existing metadata. */
static void
ngx_http_modsecurity_request_completion_log_event(ngx_http_request_t *r,
    const ngx_http_modsecurity_ctx_t *ctx, const ngx_http_modsecurity_conf_t *mcf,
    int native_result)
{
    msconnector_event event;
    ngx_http_modsecurity_event_request_metadata_t metadata;

    if (r == NULL || ctx == NULL || !ctx->contract_initialized ||
        ctx->modsec_transaction == NULL || mcf == NULL ||
        mcf->phase4_log_file == NULL ||
        mcf->phase4_log_file->fd == NGX_INVALID_FILE ||
        !ngx_http_modsecurity_request_completion(&event, &ctx->contract,
            native_result)) {
        return;
    }
    metadata = ngx_http_modsecurity_event_request_metadata(r);
    event.request.method = metadata.method;
    event.request.uri = metadata.uri;
    event.body.content_type = metadata.content_type;
    (void)ngx_http_modsecurity_write_event_jsonl(r, mcf, &event,
        "modsecurity request completion event serialization failed",
        "modsecurity request completion log write failed");
}

static ngx_int_t
ngx_http_modsecurity_process_request_headers(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, const ngx_http_modsecurity_conf_t *mcf)
{
    ngx_http_modsecurity_pcre_pool_snapshot_t old_pool;
    const char *method;
    const char *uri;
    size_t header_count;
    size_t header_bytes;
    int ret;
    int native_result;
    ngx_http_modsecurity_engine_call_measurement measurement;
    ngx_int_t budget_result;
    msconnector_nginx_intervention_disposition disposition;

    if (r->unparsed_uri.len >= MSCONNECTOR_TRANSACTION_CONTRACT_URI_SIZE) {
        ngx_log_error(NGX_LOG_INFO, r->connection->log, 0,
            "ModSecurity: request URI exceeds the canonical metadata limit");
        return NGX_HTTP_REQUEST_URI_TOO_LARGE;
    }
    method = ngx_str_to_char(ngx_http_modsecurity_original_method(r), r->pool);
    uri = ngx_str_to_char(r->unparsed_uri, r->pool);
    if (method == (char *)-1 || method == NULL || uri == (char *)-1 || uri == NULL ||
        ngx_http_modsecurity_request_header_metrics(r, &header_count,
            &header_bytes) != NGX_OK ||
        msconnector_transaction_contract_record_request_metadata(&ctx->contract,
            method, uri, NULL, header_count, header_bytes) !=
            MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: failed to record canonical request metadata");
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    if (ngx_http_modsecurity_add_request_headers(r, ctx) != NGX_OK) {
        ctx->intervention_triggered = 1;
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    old_pool = ngx_http_modsecurity_pcre_malloc_init(r->pool);
    if (ngx_http_modsecurity_contract_begin(ctx,
            MSCONNECTOR_PHASE_REQUEST_HEADERS) != NGX_OK) {
        ngx_http_modsecurity_pcre_malloc_done(old_pool);
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: invalid canonical P1 transition");
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    ctx->native_event_phase = MSCONNECTOR_PHASE_REQUEST_HEADERS;
    if (ngx_http_modsecurity_engine_call_begin(r,
            MSCONNECTOR_PHASE_REQUEST_HEADERS, &measurement) != NGX_OK) {
        ngx_http_modsecurity_pcre_malloc_done(old_pool);
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    ctx->native_event_phase_active = 1;
    ret = msc_process_request_headers(ctx->modsec_transaction);
    native_result = ret;
    ctx->native_event_phase_active = 0;
    /* Keep Range visible to P1, but prevent nginx range/slice/cache filters
     * from selecting only a fragment of the response to inspect. */
    r->headers_in.range = NULL;
    r->headers_in.if_range = NULL;
    budget_result = ngx_http_modsecurity_engine_call_finish(r,
        MSCONNECTOR_PHASE_REQUEST_HEADERS, &measurement, ret);
    ngx_http_modsecurity_pcre_malloc_done(old_pool);

    if (budget_result != NGX_OK) {
        return ctx->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_ENGINE_TIMEOUT
            ? NGX_HTTP_GATEWAY_TIME_OUT : NGX_HTTP_INTERNAL_SERVER_ERROR;
    }

    if (!msconnector_native_phase_succeeded(ret)) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: request headers phase processing failed");
        (void)msconnector_transaction_contract_fail(&ctx->contract,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE, 0U);
        ctx->intervention_triggered = 1;
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    if (ngx_http_modsecurity_contract_complete(ctx,
            MSCONNECTOR_PHASE_REQUEST_HEADERS) != NGX_OK) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: invalid canonical P1 completion");
        ctx->intervention_triggered = 1;
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }

    dd("Processing intervention with the request headers information filled in");
    ret = ngx_http_modsecurity_process_intervention(ctx->modsec_transaction,
        r, 1);
    disposition = ngx_http_modsecurity_intervention_disposition(ret,
        r->error_page);
    if (disposition == MSCONNECTOR_NGINX_INTERVENTION_FAILURE) {
        ctx->intervention_triggered = 1;
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    if (disposition == MSCONNECTOR_NGINX_INTERVENTION_BYPASS) {
        return NGX_DECLINED;
    }
    if (disposition == MSCONNECTOR_NGINX_INTERVENTION_ACTIVE) {
        ngx_http_modsecurity_request_intervention_log_event(r, mcf,
            MSCONNECTOR_PHASE_REQUEST_HEADERS,
            "request_headers_before_handler");
        ctx->intervention_triggered = 1;
        return ret;
    }

    ngx_http_modsecurity_request_completion_log_event(r, ctx, mcf,
        native_result);
    return NGX_OK;
}

static ngx_int_t
ngx_http_modsecurity_initialize_request(ngx_http_request_t *r,
    const ngx_http_modsecurity_conf_t *mcf)
{
    ngx_http_modsecurity_ctx_t *ctx;
    ngx_int_t rc;
    size_t header_count;
    size_t header_bytes;

    ctx = ngx_http_modsecurity_create_ctx(r);
    dd("ctx was NULL, creating new context: %p", ctx);
    if (ctx == NULL) {
        dd("ctx still null; Nothing we can do, returning an error.");
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }

    /* Classify only the aggregate H1 limits before the Common mapper copies
     * the header list. Individual invalid entries retain their failure path. */
    if ((r->http_version == NGX_HTTP_VERSION_10 ||
         r->http_version == NGX_HTTP_VERSION_11) &&
        ngx_http_modsecurity_header_metrics_checked(&r->headers_in.headers,
            &header_count, &header_bytes) == NGX_MODSECURITY_HEADER_METRICS_LIMIT) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: aggregate request header limit exceeded");
        ctx->intervention_triggered = 1;
        return NGX_HTTP_MODSECURITY_REQUEST_HEADER_FIELDS_TOO_LARGE;
    }

    /* The Common mapper requires complete original request metadata. A
     * rejected request-line or missing pseudo-header must not be forwarded
     * through an error_page with invented URI/method values. */
    if (r->method_name.len == 0U || r->unparsed_uri.len == 0U ||
        r->method_name.data == NULL || r->unparsed_uri.data == NULL) {
        return NGX_HTTP_BAD_REQUEST;
    }

    rc = ngx_http_modsecurity_validate_common_request_mapper(r);
    if (rc != NGX_OK) {
        ctx->intervention_triggered = 1;
        return rc;
    }

    rc = ngx_http_modsecurity_set_request_hostname(r, ctx);
    if (rc != NGX_OK) {
        return rc;
    }

    rc = ngx_http_modsecurity_process_connection(r, ctx);
    if (rc != NGX_OK) {
        if (rc > 0) {
            ctx->intervention_triggered = 1;
        }
        return rc;
    }

    rc = ngx_http_modsecurity_process_request_uri(r, ctx);
    if (rc != NGX_OK) {
        if (rc > 0) {
            ngx_http_modsecurity_request_intervention_log_event(r, mcf,
                MSCONNECTOR_PHASE_REQUEST_HEADERS,
                "request_uri_before_request_headers");
            ctx->intervention_triggered = 1;
        }
        return rc;
    }

    return ngx_http_modsecurity_process_request_headers(r, ctx, mcf);
}

/* nginx refused this H1 framing/method before reading a body. An internal
 * error_page must not wait for or forward a body the core rejected. */
static ngx_uint_t
ngx_http_modsecurity_body_refused(ngx_http_request_t *r)
{
    ngx_str_t method;
    const ngx_table_elt_t *te;

    if (!r->internal || r->http_version > NGX_HTTP_VERSION_11) {
        return 0;
    }
    te = r->headers_in.transfer_encoding;
    if (te != NULL && !r->headers_in.chunked
#if defined(nginx_version) && nginx_version < 1017009
        && !(te->value.len == 8U &&
             ngx_strncasecmp(te->value.data, (u_char *)"identity", 8U) == 0)
#endif
       ) {
        return 1;
    }
    if (r->headers_in.content_length_n <= 0 && !r->headers_in.chunked) {
        return 0;
    }
    method = ngx_http_modsecurity_original_method(r);
    if (method.len == 5U && ngx_strncmp(method.data, "TRACE", 5U) == 0) {
        return 1;
    }
#if defined(nginx_version) && nginx_version >= 1021001
    if (method.len == 7U && ngx_strncmp(method.data, "CONNECT", 7U) == 0) {
        return 1;
    }
#endif
    return 0;
}

static ngx_int_t
ngx_http_modsecurity_request_body_start(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, const ngx_http_modsecurity_conf_t *mcf)
{
    ngx_int_t rc;

    (void)mcf;
    if (r->request_body == NULL && !r->discard_body &&
        ngx_http_modsecurity_body_refused(r)) {
        r->expect_tested = 1;
        r->keepalive = 0;
        r->lingering_close = 1;
        return NGX_HTTP_BAD_REQUEST;
    }
    /* A body collected by another native owner is inspected through the
     * existing retained-body path. A fresh read owns decoded ingress. */
    if (r == r->main && r->request_body == NULL) {
        if (ngx_http_modsecurity_contract_begin(ctx,
                MSCONNECTOR_PHASE_REQUEST_BODY) != NGX_OK) {
            return NGX_HTTP_INTERNAL_SERVER_ERROR;
        }
        ctx->request_body_ingress = 1;
    }
    ctx->body_requested = 1;
    dd("asking for the request body, if any. Count: %d", r->main->count);
    r->request_body_in_single_buf = 1;
    r->request_body_in_persistent_file = 1;
    if (!r->request_body_in_file_only) {
        r->request_body_in_clean_file = 1;
    }

    rc = ngx_http_read_client_request_body(r,
        ngx_http_modsecurity_request_read);
    if (rc == NGX_ERROR || rc >= NGX_HTTP_SPECIAL_RESPONSE) {
#if (nginx_version < 1002006) ||                                             \
    (nginx_version >= 1003000 && nginx_version < 1003009)
        r->main->count--;
#endif
        return rc;
    }
    /* The core does not call the post handler if an asynchronous body
     * read fails. The access/precontent phase therefore releases its read
     * reference here, on both synchronous and asynchronous success. */
#if defined(nginx_version) && nginx_version >= 8011
    r->main->count--;
#endif
    if (rc == NGX_AGAIN) {
        dd("nginx is asking us to wait for more data.");
        ctx->waiting_more_body = 1;
        return NGX_DONE;
    }

    return NGX_OK;
}

/* This optional record proves only the successful native/Common P2 boundary
 * and its collected decision. It does not prove a client-visible response or
 * infer the configured Engine limit from a supplied byte count. */
static void
ngx_http_modsecurity_request_body_completion_log_event(ngx_http_request_t *r,
    const ngx_http_modsecurity_ctx_t *ctx, const ngx_http_modsecurity_conf_t *mcf,
    int native_result, ngx_int_t intervention_result)
{
    msconnector_event event;
    ngx_http_modsecurity_event_request_metadata_t metadata;
    char reason[256];
    int length;
    int body_limit = ctx->native_request_body_limit_rejection &&
        intervention_result > 0 &&
        ctx->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT;

    if (mcf == NULL || mcf->phase4_log_file == NULL ||
        mcf->phase4_log_file->fd == NGX_INVALID_FILE) {
        return;
    }
    if (!ctx->request_body_processed ||
        !msconnector_native_phase_succeeded(native_result) ||
        intervention_result < 0 ||
        (!body_limit &&
            ctx->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE) ||
        ctx->contract.active_phase != -1 ||
        ctx->contract.last_completed_phase != MSCONNECTOR_PHASE_REQUEST_BODY ||
        !(ctx->contract.completed_phase_mask & MSCONNECTOR_TRANSACTION_PHASE_MASK_P2) ||
        ctx->contract.cleanup_started || ctx->contract.cleanup_complete ||
        ctx->request_body_evidence.bytes_retained >
            ctx->request_body_bytes_seen) {
        ngx_log_error(NGX_LOG_WARN, r->connection->log, 0,
            "modsecurity optional phase2 completion counters are invalid");
        return;
    }
    length = snprintf(reason, sizeof(reason),
        "native_return=%d;common_completed=1;engine_retained_bytes=%zu;"
        "append_calls=%llu;append_return_zero=%d",
        native_result, ctx->request_body_evidence.bytes_retained,
        (unsigned long long)ctx->request_body_evidence.append_calls,
        ctx->request_body_evidence.zero_append ? 1 : 0);
    if (length < 0 || (size_t)length >= sizeof(reason)) {
        return;
    }
    metadata = ngx_http_modsecurity_event_request_metadata(r);
    msconnector_event_init(&event);
    event.meta.message_id = "MSCONN_PHASE2_COMPLETE";
    event.meta.message = "Native request body processing completed.";
    event.meta.event = "request_body_complete";
    event.meta.connector = "nginx";
    event.meta.integration_mode = "native-nginx-http-module";
    event.meta.transaction_id = ctx->event_transaction_id.len > 0U
        ? (const char *)ctx->event_transaction_id.data : "";
    event.decision.phase = MSCONNECTOR_PHASE_REQUEST_BODY;
    event.decision.status = intervention_result > 0
        ? MSCONNECTOR_STATUS_BLOCKED : MSCONNECTOR_STATUS_OK;
    /* Intervention events retain their existing deny/redirect classification.
     * Completion records do not claim that core applied the requested action. */
    event.decision.action = "";
    event.decision.requested_action = "";
    event.decision.actual_action = "";
    event.decision.rule_id = "";
    event.decision.reason = reason;
    event.http.transport_result = "not_observable";
    event.request.method = metadata.method;
    event.request.uri = metadata.uri;
    event.body.content_type = metadata.content_type;
    event.body.bytes_seen = ctx->request_body_bytes_seen;
    event.body.bytes_inspected = ctx->request_body_bytes_seen;
    event.flags.body_truncated = ctx->request_body_evidence.bytes_retained <
        ctx->request_body_bytes_seen;
    if (body_limit) {
        event.body.limit_outcome = "reject";
    } else if (ctx->request_body_evidence.zero_append &&
               event.flags.body_truncated) {
        event.body.limit_outcome = "process_partial";
    } else {
        event.body.limit_outcome = NULL;
    }
    (void)ngx_http_modsecurity_write_event_jsonl(r, mcf, &event,
        "modsecurity phase2 completion event serialization failed",
        "modsecurity phase2 completion log write failed");
}

static ngx_int_t
ngx_http_modsecurity_append_request_chunk(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, const u_char *data, size_t chunk_size)
{
    int ret;

    if ((chunk_size > 0U && data == NULL) ||
        ctx->request_body_bytes_seen > SIZE_MAX - chunk_size) {
        (void)msconnector_transaction_contract_fail(&ctx->contract,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, 0U);
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    if (msconnector_transaction_contract_record_body(&ctx->contract, 0,
            chunk_size) != MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: canonical request body accounting failed");
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    ctx->request_body_bytes_seen += chunk_size;
    ctx->native_event_phase = MSCONNECTOR_PHASE_REQUEST_BODY;
    ctx->native_event_phase_active = 1;
    ret = msc_append_request_body(ctx->modsec_transaction, data, chunk_size);
    ctx->native_event_phase_active = 0;
    ctx->request_body_evidence.append_calls =
        msconnector_transaction_counter_add(
            ctx->request_body_evidence.append_calls, 1U);
    if (ret == 0) {
        ctx->request_body_evidence.zero_append = 1;
    }
    if (!msconnector_native_body_append_can_continue(ret)) {
        (void)msconnector_transaction_contract_fail(&ctx->contract,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE, 0U);
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    if (ngx_http_modsecurity_capture_request_body_intervention(r) != NGX_OK) {
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    return NGX_OK;
}

/* Observe the decoded native buffers before NGINX saves or recycles them.
 * The next filter retains exclusive ownership of all buffer positions. */
static ngx_http_request_body_filter_pt ngx_http_modsecurity_next_request_body_filter;

static void
ngx_http_modsecurity_request_body_append_log_event(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx)
{
    const ngx_http_modsecurity_conf_t *mcf = ctx->lifetime.conf;
    ngx_http_modsecurity_event_request_metadata_t metadata;
    msconnector_event event;
    char reason[192];
    int length;

    if (mcf == NULL || mcf->phase4_log_file == NULL ||
        mcf->phase4_log_file->fd == NGX_INVALID_FILE) {
        return;
    }
    ctx->request_body_evidence.bytes_retained =
        msc_get_request_body_length(ctx->modsec_transaction);
    length = snprintf(reason, sizeof(reason),
        "engine_retained_bytes=%zu;append_calls=%llu;host_body_complete=%d",
        ctx->request_body_evidence.bytes_retained,
        (unsigned long long)ctx->request_body_evidence.append_calls,
        r->request_body != NULL && r->request_body->rest == 0 ? 1 : 0);
    if (length < 0 || (size_t)length >= sizeof(reason)) {
        return;
    }
    metadata = ngx_http_modsecurity_event_request_metadata(r);
    msconnector_event_init(&event);
    event.meta.event = "request_body_append";
    event.meta.message_id = "MSCONN_PHASE2_APPEND";
    event.meta.message = "Native decoded request body bytes appended to ModSecurity.";
    event.meta.connector = "nginx";
    event.meta.integration_mode = "native-nginx-http-module";
    event.meta.transaction_id = (const char *)ctx->event_transaction_id.data;
    event.decision.phase = MSCONNECTOR_PHASE_REQUEST_BODY;
    event.decision.status = MSCONNECTOR_STATUS_OK;
    event.decision.reason = reason;
    event.http.transport_result = "not_observable";
    event.request.method = metadata.method;
    event.request.uri = metadata.uri;
    event.body.content_type = metadata.content_type;
    event.body.bytes_seen = ctx->request_body_bytes_seen;
    event.body.bytes_inspected = ctx->request_body_bytes_seen;
    event.flags.body_started = ctx->request_body_bytes_seen > 0U;
    (void)ngx_http_modsecurity_write_event_jsonl(r, mcf, &event,
        "modsecurity request append event serialization failed",
        "modsecurity request append log write failed");
}

static ngx_int_t
ngx_http_modsecurity_request_body_filter(ngx_http_request_t *r, ngx_chain_t *in)
{
    ngx_http_modsecurity_ctx_t *ctx;
    ngx_int_t rc;

    ctx = r == r->main ? ngx_http_modsecurity_get_module_ctx(r) : NULL;
    if (ctx != NULL && ctx->r == r && ctx->request_body_ingress &&
        ctx->body_requested && !ctx->request_body_processed &&
        !ctx->logged && !ctx->contract.cleanup_started) {
        if (ctx->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE) {
            return NGX_HTTP_INTERNAL_SERVER_ERROR;
        }
        for (ngx_chain_t *cl = in; cl != NULL; cl = cl->next) {
            if (cl->buf == NULL) {
                return NGX_HTTP_INTERNAL_SERVER_ERROR;
            }
            if (ngx_buf_special(cl->buf)) {
                continue;
            }
            if (!ngx_buf_in_memory(cl->buf) || cl->buf->pos == NULL ||
                cl->buf->last == NULL || cl->buf->last < cl->buf->pos) {
                (void)msconnector_transaction_contract_fail(&ctx->contract,
                    MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, 0U);
                return NGX_HTTP_INTERNAL_SERVER_ERROR;
            }
            if (cl->buf->last == cl->buf->pos) {
                continue;
            }
            rc = ngx_http_modsecurity_append_request_chunk(r, ctx,
                cl->buf->pos, (size_t)(cl->buf->last - cl->buf->pos));
            if (rc != NGX_OK) {
                return rc;
            }
            ngx_http_modsecurity_request_body_append_log_event(r, ctx);
        }
    }
    return ngx_http_modsecurity_next_request_body_filter(r, in);
}

ngx_int_t
ngx_http_modsecurity_request_body_filter_init(void)
{
    ngx_http_modsecurity_next_request_body_filter = ngx_http_top_request_body_filter;
    ngx_http_top_request_body_filter = ngx_http_modsecurity_request_body_filter;
    return NGX_OK;
}

static ngx_int_t
ngx_http_modsecurity_append_request_body(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, const ngx_http_modsecurity_conf_t *mcf)
{
    ngx_chain_t *chain = r->request_body != NULL ? r->request_body->bufs : NULL;
    ngx_int_t rc;

    (void)mcf;
    while (chain != NULL) {
        if (chain->buf == NULL) {
            ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
                "ModSecurity: invalid request body buffer range");
            return NGX_HTTP_INTERNAL_SERVER_ERROR;
        }
        if (!ngx_buf_special(chain->buf)) {
            if (chain->buf->pos == NULL ||
                chain->buf->last == NULL || chain->buf->last < chain->buf->pos) {
                ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
                    "ModSecurity: invalid request body buffer range");
                return NGX_HTTP_INTERNAL_SERVER_ERROR;
            }
            rc = ngx_http_modsecurity_append_request_chunk(r, ctx, chain->buf->pos,
                (size_t)(chain->buf->last - chain->buf->pos));
            if (rc != NGX_OK) {
                return rc;
            }
        }
        if (chain->buf->last_buf) {
            break;
        }
        chain = chain->next;
    }
    return NGX_OK;
}

static ngx_int_t
ngx_http_modsecurity_inspect_request_body_file(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, const ngx_http_modsecurity_conf_t *mcf)
{
    ngx_file_t *file = &r->request_body->temp_file->file;
    ngx_file_info_t file_info;
    off_t file_size = r->request_body->temp_file->offset;
    off_t offset = 0;
    ngx_int_t rc;

    (void)mcf;
    if (file->fd == NGX_INVALID_FILE || file_size < 0 ||
        (uintmax_t)file_size > (uintmax_t)SIZE_MAX ||
        ngx_fd_info(file->fd, &file_info) == NGX_FILE_ERROR ||
        !ngx_is_file(&file_info) || ngx_file_size(&file_info) != file_size) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: invalid request body file descriptor or size");
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    if (ctx->scratch_buffers.request_file_scratch == NULL) {
        ctx->scratch_buffers.request_file_scratch = ngx_pnalloc(r->pool, 32768U);
        if (ctx->scratch_buffers.request_file_scratch == NULL) {
            return NGX_HTTP_INTERNAL_SERVER_ERROR;
        }
    }
    while (offset < file_size) {
        size_t amount = (uintmax_t)(file_size - offset) > 32768U ?
            32768U : (size_t)(file_size - offset);
        ssize_t read_size = ngx_read_file(file, ctx->scratch_buffers.request_file_scratch,
            amount, offset);
        if (read_size < 0 || (size_t)read_size != amount) {
            ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
                "ModSecurity: request body file read is short or failed");
            return NGX_HTTP_INTERNAL_SERVER_ERROR;
        }
        rc = ngx_http_modsecurity_append_request_chunk(r, ctx,
            ctx->scratch_buffers.request_file_scratch, amount);
        if (rc != NGX_OK) {
            return rc;
        }
        offset += (off_t)amount;
    }
    if (ngx_fd_info(file->fd, &file_info) == NGX_FILE_ERROR ||
        !ngx_is_file(&file_info) || ngx_file_size(&file_info) != file_size) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: request body temp file size changed unexpectedly");
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    return NGX_OK;
}

static ngx_int_t
ngx_http_modsecurity_inspect_request_body(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, const ngx_http_modsecurity_conf_t *mcf)
{
    ngx_http_modsecurity_pcre_pool_snapshot_t old_pool;
    ngx_int_t rc;
    int ret;
    ngx_http_modsecurity_engine_call_measurement measurement;
    ngx_int_t budget_result;
    int native_result;

    dd("request body is ready to be processed");
    r->write_event_handler = ngx_http_core_run_phases;
    if (ctx->contract.active_phase != MSCONNECTOR_PHASE_REQUEST_BODY &&
        ngx_http_modsecurity_contract_begin(ctx,
            MSCONNECTOR_PHASE_REQUEST_BODY) != NGX_OK) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: invalid canonical P2 transition");
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    if (ctx->request_body_ingress) {
        /* Every core-decoded ingress buffer has already reached the engine.
         * Retained host memory or temp-file copies must not be appended again. */
    } else if (r->request_body != NULL && r->request_body->temp_file != NULL) {
        /* Feed the validated host descriptor incrementally through the same
         * append and intervention path used for in-memory request chunks. */
        rc = ngx_http_modsecurity_inspect_request_body_file(r, ctx, mcf);
        if (rc != NGX_OK) {
            ctx->intervention_triggered = 1;
            return rc;
        }
    } else {
        dd("inspection request body in memory.");
        rc = ngx_http_modsecurity_append_request_body(r, ctx, mcf);
        if (rc != NGX_OK) {
            ctx->intervention_triggered = 1;
            return rc;
        }
    }

    old_pool = ngx_http_modsecurity_pcre_malloc_init(r->pool);
    ctx->native_event_phase = MSCONNECTOR_PHASE_REQUEST_BODY;
    if (ngx_http_modsecurity_engine_call_begin(r,
            MSCONNECTOR_PHASE_REQUEST_BODY, &measurement) != NGX_OK) {
        ngx_http_modsecurity_pcre_malloc_done(old_pool);
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    ctx->native_event_phase_active = 1;
    ret = msc_process_request_body(ctx->modsec_transaction);
    ctx->native_event_phase_active = 0;
    budget_result = ngx_http_modsecurity_engine_call_finish(r,
        MSCONNECTOR_PHASE_REQUEST_BODY, &measurement, ret);
    ngx_http_modsecurity_pcre_malloc_done(old_pool);

    if (budget_result != NGX_OK) {
        return ctx->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_ENGINE_TIMEOUT
            ? NGX_HTTP_GATEWAY_TIME_OUT : NGX_HTTP_INTERNAL_SERVER_ERROR;
    }

    if (!msconnector_native_phase_succeeded(ret)) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: request body phase processing failed");
        (void)msconnector_transaction_contract_fail(&ctx->contract,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE, 0U);
        ctx->intervention_triggered = 1;
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    ctx->request_body_evidence.bytes_retained = msc_get_request_body_length(
        ctx->modsec_transaction);
    if (ngx_http_modsecurity_contract_complete(ctx,
            MSCONNECTOR_PHASE_REQUEST_BODY) != NGX_OK) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: invalid canonical P2 completion");
        ctx->intervention_triggered = 1;
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    ctx->request_body_processed = 1;
    native_result = ret;

    ret = ngx_http_modsecurity_process_intervention(ctx->modsec_transaction,
        r, 0);
    if (ret < 0) {
        (void)msconnector_transaction_contract_fail(&ctx->contract,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE, 0U);
        ctx->intervention_triggered = 1;
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    ngx_http_modsecurity_request_body_completion_log_event(r, ctx, mcf,
        native_result, ret);
    if (ret > 0) {
        ngx_http_modsecurity_request_intervention_log_event(r, mcf,
            MSCONNECTOR_PHASE_REQUEST_BODY, "request_body_before_handler");
        ctx->intervention_triggered = 1;
        return ret;
    }

    return NGX_DECLINED;
}

static ngx_int_t
ngx_http_modsecurity_process_request_body(ngx_http_request_t *r,
    const ngx_http_modsecurity_conf_t *mcf)
{
    ngx_http_modsecurity_ctx_t *ctx;
    ngx_int_t rc;

    ctx = ngx_http_modsecurity_get_module_ctx(r);
    dd("recovering ctx: %p", ctx);
    if (ctx == NULL) {
        dd("ctx is null; Nothing we can do, returning an error.");
        return NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    /* A failed native operation is terminal, not the successful intervention
     * bypass below. Re-entry must never resume request processing. */
    if (ctx->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        return ctx->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT
            ? NGX_HTTP_REQUEST_ENTITY_TOO_LARGE : NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    if (ctx->request_body_processed || ctx->intervention_triggered) {
        return NGX_DECLINED;
    }
    if (ctx->waiting_more_body == 1) {
        /* Only the post handler resumes the normal read and clears this
         * flag. Re-entry here is a failed read followed by a redirect.
         * Finish the already observed ingress bytes but never forward a
         * partial body to a backend if the rule engine allows it. */
        ctx->waiting_more_body = 0;
        ctx->request_body_read_failed = 1;
    }
    if (!ctx->body_requested && r->request_body != NULL &&
        r->request_body->rest != 0) {
        /* Another owner has an unfinished body; the retained buffers do not
         * necessarily contain all its bytes. Do not inspect a false EOS. */
        return NGX_HTTP_BAD_REQUEST;
    }
    if (ctx->body_requested == 0) {
        rc = ngx_http_modsecurity_request_body_start(r, ctx, mcf);
        if (rc != NGX_OK) {
            return rc;
        }
    }
    if (ctx->waiting_more_body == 0) {
        rc = ngx_http_modsecurity_inspect_request_body(r, ctx, mcf);
        if (ctx->request_body_read_failed &&
            (rc == NGX_DECLINED || rc == NGX_OK)) {
            return r->err_status >= NGX_HTTP_BAD_REQUEST &&
                r->err_status <= 599 ? (ngx_int_t)r->err_status
                : NGX_HTTP_BAD_REQUEST;
        }
        return rc;
    }

    dd("Nothing to add on the body inspection, reclaiming a NGX_DECLINED");
    return NGX_DECLINED;
}

/*
 * The connector runs in NGX_HTTP_ACCESS_PHASE.  With "satisfy any" the access
 * phase checker takes a 401 or 403 (and, since nginx 1.31.0, a 407) returned
 * by a handler as one vote only, and serves the request if another access
 * module (allow, auth_basic, auth_request) admits the client.  A ModSecurity
 * decision is final, so under "satisfy any" finalize the request here and
 * return NGX_DONE instead of handing the status to the checker.  Under
 * "satisfy all" return the status: the checker finalizes the request with it,
 * after auth_delay for a 401 or 407 (upstream ModSecurity-nginx #410).
 *
 * NGX_OK would grant access under "satisfy any" and skip the location's
 * other access modules.  The connector never authorizes a request, so it is
 * reported as NGX_DECLINED, which continues the phase under either mode.
 */
static ngx_int_t
ngx_http_modsecurity_access_result(ngx_http_request_t *r, ngx_int_t rc)
{
    const ngx_http_core_loc_conf_t *clcf;

    if (rc == NGX_OK) {
        return NGX_DECLINED;
    }
    if (rc < NGX_HTTP_SPECIAL_RESPONSE) {
        return rc;
    }

    clcf = ngx_http_get_module_loc_conf(r, ngx_http_core_module);
    if (clcf->satisfy == NGX_HTTP_SATISFY_ALL) {
        return rc;
    }

    ngx_http_finalize_request(r, rc);
    return NGX_DONE;
}

ngx_int_t
ngx_http_modsecurity_access_handler(ngx_http_request_t *r)
{
    const ngx_http_modsecurity_conf_t *mcf;
    const ngx_http_modsecurity_ctx_t *ctx;
    ngx_int_t rc;

    if (r != r->main) {
        return NGX_DECLINED;
    }
    mcf = ngx_http_get_module_loc_conf(r, ngx_http_modsecurity_module);
    if (ngx_http_modsecurity_prepare_location(r, mcf) != NGX_OK) {
        return ngx_http_modsecurity_access_result(r,
            ngx_http_modsecurity_request_terminal_status(r,
                NGX_HTTP_INTERNAL_SERVER_ERROR));
    }
    if (mcf == NULL || mcf->enable != 1) {
        dd("ModSecurity not enabled... returning");
        return NGX_DECLINED;
    }

    dd("catching a new _access_ phase handler");
    /* Recover only this request's equivalent inherited policy, or the
     * configured local error page of its own prior native WAF block. A
     * different target policy creates its own independently audited owner. */
    ctx = ngx_http_modsecurity_get_module_ctx(r);
    dd("current location ctx: %p", ctx);
    if (ctx != NULL && ctx->request_error_status != 0) {
        return ngx_http_modsecurity_access_result(r,
            ngx_http_modsecurity_request_terminal_status(r,
                ctx->request_error_status));
    }
    if (ctx == NULL) {
        rc = ngx_http_modsecurity_initialize_request(r, mcf);
        if (rc != NGX_OK) {
            return ngx_http_modsecurity_access_result(r,
                ngx_http_modsecurity_request_result(r, mcf,
                    MSCONNECTOR_PHASE_REQUEST_HEADERS, rc));
        }
    }

    rc = ngx_http_modsecurity_process_request_body(r, mcf);
    return ngx_http_modsecurity_access_result(r,
        ngx_http_modsecurity_request_result(r, mcf,
            MSCONNECTOR_PHASE_REQUEST_BODY, rc));
}

#if defined(nginx_version) && nginx_version >= 1013004
/* Keep main-request inspection after the access decision when another module
 * completes satisfy-any. Generic precontent processing owns terminal statuses
 * and must continue to handlers such as try_files on success. */
ngx_int_t
ngx_http_modsecurity_precontent_handler(ngx_http_request_t *r)
{
    const ngx_http_core_loc_conf_t *clcf;
    const ngx_http_modsecurity_conf_t *mcf;
    ngx_http_modsecurity_ctx_t *ctx;
    ngx_int_t rc;

    if (r != r->main) {
        return NGX_DECLINED;
    }
    clcf = ngx_http_get_module_loc_conf(r, ngx_http_core_module);
    if (clcf->satisfy != NGX_HTTP_SATISFY_ANY) {
        return NGX_DECLINED;
    }
    ctx = ngx_http_modsecurity_get_module_ctx(r);
    if (ctx != NULL && !ctx->access_fallback) {
        return NGX_DECLINED;
    }
    mcf = ngx_http_get_module_loc_conf(r, ngx_http_modsecurity_module);
    if (ngx_http_modsecurity_prepare_location(r, mcf) != NGX_OK) {
        return ngx_http_modsecurity_request_terminal_status(r,
            NGX_HTTP_INTERNAL_SERVER_ERROR);
    }
    if (mcf == NULL || mcf->enable != 1) {
        return NGX_DECLINED;
    }

    if (ctx != NULL && ctx->request_error_status != 0) {
        return ngx_http_modsecurity_request_terminal_status(r,
            ctx->request_error_status);
    }
    if (ctx == NULL) {
        rc = ngx_http_modsecurity_initialize_request(r, mcf);
        if (rc != NGX_OK) {
            return ngx_http_modsecurity_request_result(r, mcf,
                MSCONNECTOR_PHASE_REQUEST_HEADERS, rc);
        }
        ctx = ngx_http_modsecurity_get_module_ctx(r);
        if (ctx == NULL) {
            return NGX_HTTP_INTERNAL_SERVER_ERROR;
        }
        ctx->access_fallback = 1;
    }

    rc = ngx_http_modsecurity_process_request_body(r, mcf);
    rc = ngx_http_modsecurity_request_result(r, mcf,
        MSCONNECTOR_PHASE_REQUEST_BODY, rc);
    return rc == NGX_OK ? NGX_DECLINED : rc;
}
#endif
