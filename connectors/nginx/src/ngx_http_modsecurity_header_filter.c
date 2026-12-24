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
#include <limits.h>
#include <stdint.h>

#ifndef MODSECURITY_DDEBUG
#define MODSECURITY_DDEBUG 0
#endif
#include "ddebug.h"

#include "ngx_http_modsecurity_common.h"
#include "ngx_http_modsecurity_mapper.h"
#include "msconnector/event.h"
#include "msconnector/event_jsonl.h"
#include "ngx_http_modsecurity_phase4_error.h"

static ngx_http_output_header_filter_pt ngx_http_next_header_filter;
#if (NGX_HTTP_MODSECURITY_EARLY_HINTS)
static ngx_http_output_header_filter_pt ngx_http_next_early_hints_filter;
#endif

static ngx_int_t ngx_http_modsecurity_resolv_header_server(ngx_http_request_t *r, ngx_str_t name, off_t offset);
static ngx_int_t ngx_http_modsecurity_resolv_header_date(ngx_http_request_t *r, ngx_str_t name, off_t offset);
static ngx_int_t ngx_http_modsecurity_resolv_header_content_length(ngx_http_request_t *r, ngx_str_t name, off_t offset);
static ngx_int_t ngx_http_modsecurity_resolv_header_content_type(ngx_http_request_t *r, ngx_str_t name, off_t offset);
static ngx_int_t ngx_http_modsecurity_resolv_header_last_modified(ngx_http_request_t *r, ngx_str_t name, off_t offset);
static ngx_int_t ngx_http_modsecurity_resolv_header_connection(ngx_http_request_t *r, ngx_str_t name, off_t offset);
static ngx_int_t ngx_http_modsecurity_resolv_header_transfer_encoding(ngx_http_request_t *r, ngx_str_t name, off_t offset);
static ngx_int_t ngx_http_modsecurity_resolv_header_vary(ngx_http_request_t *r, ngx_str_t name, off_t offset);
static ngx_int_t ngx_http_modsecurity_phase3_log_event(ngx_http_request_t *r,
    const ngx_http_modsecurity_conf_t *mcf, int original_status,
    const char *wanted, const char *actual);

ngx_http_modsecurity_header_out_t ngx_http_modsecurity_headers_out[] = {

    { ngx_string("Server"),
            offsetof(ngx_http_headers_out_t, server),
            ngx_http_modsecurity_resolv_header_server },

    { ngx_string("Date"),
            offsetof(ngx_http_headers_out_t, date),
            ngx_http_modsecurity_resolv_header_date },

    { ngx_string("Content-Length"),
            offsetof(ngx_http_headers_out_t, content_length_n),
            ngx_http_modsecurity_resolv_header_content_length },

    { ngx_string("Content-Type"),
            offsetof(ngx_http_headers_out_t, content_type),
            ngx_http_modsecurity_resolv_header_content_type },

    { ngx_string("Last-Modified"),
            offsetof(ngx_http_headers_out_t, last_modified),
            ngx_http_modsecurity_resolv_header_last_modified },

    { ngx_string("Connection"),
            0,
            ngx_http_modsecurity_resolv_header_connection },

    { ngx_string("Transfer-Encoding"),
            0,
            ngx_http_modsecurity_resolv_header_transfer_encoding },

    { ngx_string("Vary"),
            0,
            ngx_http_modsecurity_resolv_header_vary },

#if 0
    { ngx_string("Content-Encoding"),
            offsetof(ngx_http_headers_out_t, content_encoding),
            NGX_TABLE },

    { ngx_string("Cache-Control"),
            offsetof(ngx_http_headers_out_t, cache_control),
            NGX_ARRAY },

    { ngx_string("Location"),
            offsetof(ngx_http_headers_out_t, location),
            NGX_TABLE },

    { ngx_string("Content-Range"),
            offsetof(ngx_http_headers_out_t, content_range),
            NGX_TABLE },

    { ngx_string("Accept-Ranges"),
            offsetof(ngx_http_headers_out_t, accept_ranges),
            NGX_TABLE },

    returiders_out[i].name 1;
    { ngx_string("WWW-Authenticate"),
            offsetof(ngx_http_headers_out_t, www_authenticate),
            NGX_TABLE },

    { ngx_string("Expires"),
            offsetof(ngx_http_headers_out_t, expires),
            NGX_TABLE },
#endif
    { ngx_null_string, 0, 0 }
};


#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
int
ngx_http_modsecurity_store_ctx_header(ngx_http_request_t *r, const ngx_str_t *name, const ngx_str_t *value)
{
    ngx_http_modsecurity_ctx_t     *ctx;
    const ngx_http_modsecurity_conf_t    *mcf;
    ngx_http_modsecurity_header_t  *hdr;

    ctx = ngx_http_modsecurity_get_module_ctx(r);
    if (ctx == NULL || ctx->sanity_headers_out == NULL) {
        return NGX_ERROR;
    }

    mcf = ngx_http_get_module_loc_conf(r, ngx_http_modsecurity_module);
    if (mcf == NULL || mcf->sanity_checks_enabled == NGX_CONF_UNSET)
    {
        return NGX_OK;
    }

    hdr = ngx_array_push(ctx->sanity_headers_out);
    if (hdr == NULL) {
        return NGX_ERROR;
    }

    hdr->name.data = ngx_pnalloc(r->pool, name->len);
    hdr->value.data = ngx_pnalloc(r->pool, value->len);
    if (hdr->name.data == NULL || hdr->value.data == NULL) {
        return NGX_ERROR;
    }

    ngx_memcpy(hdr->name.data, name->data, name->len);
    hdr->name.len = name->len;
    ngx_memcpy(hdr->value.data, value->data, value->len);
    hdr->value.len = value->len;

    return NGX_OK;
}
#endif


static ngx_int_t
ngx_http_modsecurity_resolv_header_server(ngx_http_request_t *r, ngx_str_t name, off_t offset)
{
    (void)offset;
    static char ngx_http_server_full_string[] = NGINX_VER;
    static char ngx_http_server_string[] = "nginx";

    const ngx_http_core_loc_conf_t *clcf = NULL;
    ngx_http_modsecurity_ctx_t *ctx = NULL;
    ngx_str_t value;

    clcf = ngx_http_get_module_loc_conf(r, ngx_http_core_module);
    ctx = ngx_http_modsecurity_get_module_ctx(r);

    if (r->headers_out.server == NULL) {
#if defined(nginx_version) && nginx_version >= 1011010
        if (clcf->server_tokens == NGX_HTTP_SERVER_TOKENS_BUILD) {
            ngx_str_set(&value, NGINX_VER_BUILD);
        } else
#endif
        if (clcf->server_tokens) {
            value.data = (u_char *)ngx_http_server_full_string;
            value.len = sizeof(ngx_http_server_full_string) - 1U;
        } else {
            value.data = (u_char *)ngx_http_server_string;
            value.len = sizeof(ngx_http_server_string) - 1U;
        }
    } else {
        ngx_table_elt_t *h = r->headers_out.server;
        value.data = h->value.data;
        value.len =  h->value.len;
    }

#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
    ngx_http_modsecurity_store_ctx_header(r, &name, &value);
#endif

    return ngx_http_modsecurity_add_n_response_header(ctx,
        (const unsigned char *) name.data,
        name.len,
        (const unsigned char *) value.data,
        value.len);
}


static ngx_int_t
ngx_http_modsecurity_resolv_header_date(ngx_http_request_t *r, ngx_str_t name, off_t offset)
{
    (void)offset;
    ngx_http_modsecurity_ctx_t *ctx = NULL;
    ngx_str_t date;

    ctx = ngx_http_modsecurity_get_module_ctx(r);

    if (r->headers_out.date == NULL) {
        date.data = ngx_cached_http_time.data;
        date.len = ngx_cached_http_time.len;
    } else {
        ngx_table_elt_t *h = r->headers_out.date;
        date.data = h->value.data;
        date.len = h->value.len;
    }

#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
    ngx_http_modsecurity_store_ctx_header(r, &name, &date);
#endif

    return ngx_http_modsecurity_add_n_response_header(ctx,
        (const unsigned char *) name.data,
        name.len,
        (const unsigned char *) date.data,
        date.len);
}


/*
 * nginx's chunked header filter runs after this one, so r->chunked is not
 * set yet when the rules see the headers.  Mirror its decision so that the
 * rules see what goes on the wire: 1 when it will send the body chunked, -1
 * when it cannot chunk a body of unknown length and closes the connection
 * instead (r->keepalive = 0), and 0 when it leaves the response alone
 * (upstream ModSecurity-nginx #421).
 *
 * The HTTP/2 and HTTP/3 header filters end the chain before the chunked
 * filter runs, and a filter running after this one (gzip, range) can still
 * drop the length; that case is not covered here.
 */
static ngx_int_t
ngx_http_modsecurity_chunked_outcome(const ngx_http_request_t *r)
{
    const ngx_http_core_loc_conf_t *clcf;
    ngx_uint_t trailers = 0;

#if defined(nginx_version) && nginx_version >= 1009005
    if (r->http_version >= NGX_HTTP_VERSION_20) {
        return 0;
    }
#endif

    if (r->headers_out.status == NGX_HTTP_NOT_MODIFIED
        || r->headers_out.status == NGX_HTTP_NO_CONTENT
        || r->headers_out.status < NGX_HTTP_OK
        || r != r->main
        || r->method == NGX_HTTP_HEAD
#if defined(nginx_version) && nginx_version >= 1029003
        || (r->method == NGX_HTTP_CONNECT
            && r->headers_out.status < NGX_HTTP_SPECIAL_RESPONSE)
#endif
       )
    {
        return 0;
    }

#if defined(nginx_version) && nginx_version >= 1013002
    trailers = r->expect_trailers;
#endif

    if (r->headers_out.content_length_n != -1 && !trailers) {
        return 0;
    }

    clcf = ngx_http_get_module_loc_conf(r, ngx_http_core_module);

    if (r->http_version >= NGX_HTTP_VERSION_11
        && clcf->chunked_transfer_encoding)
    {
        return 1;
    }

    return r->headers_out.content_length_n == -1 ? -1 : 0;
}


/* NGINX's terminal filters strip entity headers from a core-built 204.
 * HTTP/2 and HTTP/3 always strip them; HTTP/1 preserves an upstream status
 * line and the corresponding headers. Mirror that later filter decision. */
static ngx_int_t
ngx_http_modsecurity_204_stripped(const ngx_http_request_t *r)
{
    if (r->headers_out.status != NGX_HTTP_NO_CONTENT) {
        return 0;
    }

#if (NGX_HTTP_V2)
    if (r->stream) {
        return 1;
    }
#endif
#if defined(nginx_version) && nginx_version >= 1009005
    if (r->http_version >= NGX_HTTP_VERSION_20) {
        return 1;
    }
#endif

    return r->headers_out.status_line.len == 0;
}


static ngx_int_t
ngx_http_modsecurity_resolv_header_content_length(ngx_http_request_t *r, ngx_str_t name, off_t offset)
{
    (void)offset;
    ngx_http_modsecurity_ctx_t *ctx = NULL;
    ngx_str_t value;
    char buf[NGX_INT64_LEN+2];

    ctx = ngx_http_modsecurity_get_module_ctx(r);

    if (ngx_http_modsecurity_204_stripped(r)) {
        return 1;
    }

#if defined(nginx_version) && nginx_version >= 1013002
    /* The chunked filter drops the length when it sends trailers. */
    if (r->expect_trailers && ngx_http_modsecurity_chunked_outcome(r) == 1) {
        return 1;
    }
#endif

    if (r->headers_out.content_length_n >= 0)
    {
        ngx_sprintf((u_char *)buf, "%O%Z", r->headers_out.content_length_n);
        value.data = (unsigned char *)buf;
        value.len = strlen(buf);

#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
        ngx_http_modsecurity_store_ctx_header(r, &name, &value);
#endif
        return ngx_http_modsecurity_add_n_response_header(ctx,
            (const unsigned char *) name.data,
            name.len,
            (const unsigned char *) value.data,
            value.len);
    }

    return 1;
}


static ngx_int_t
ngx_http_modsecurity_resolv_header_content_type(ngx_http_request_t *r, ngx_str_t name, off_t offset)
{
    (void)offset;
    ngx_http_modsecurity_ctx_t *ctx = NULL;

    ctx = ngx_http_modsecurity_get_module_ctx(r);

    if (ngx_http_modsecurity_204_stripped(r)) {
        return 1;
    }

    if (r->headers_out.content_type.len > 0)
    {

#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
        ngx_http_modsecurity_store_ctx_header(r, &name, &r->headers_out.content_type);
#endif

        return ngx_http_modsecurity_add_n_response_header(ctx,
            (const unsigned char *) name.data,
            name.len,
            (const unsigned char *) r->headers_out.content_type.data,
            r->headers_out.content_type.len);
    }

    return 1;
}


static ngx_int_t
ngx_http_modsecurity_resolv_header_last_modified(ngx_http_request_t *r, ngx_str_t name, off_t offset)
{
    (void)offset;
    ngx_http_modsecurity_ctx_t *ctx = NULL;
    u_char buf[1024];
    const u_char *p;
    ngx_str_t value;

    ctx = ngx_http_modsecurity_get_module_ctx(r);

    if (r->headers_out.last_modified_time == -1) {
        return 1;
    }

    p = ngx_http_time(buf, r->headers_out.last_modified_time);

    value.data = buf;
    value.len = (int)(p-buf);

#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
    ngx_http_modsecurity_store_ctx_header(r, &name, &value);
#endif

    return ngx_http_modsecurity_add_n_response_header(ctx,
        (const unsigned char *) name.data,
        name.len,
        (const unsigned char *) value.data,
        value.len);
}


static ngx_int_t
ngx_http_modsecurity_resolv_header_connection(ngx_http_request_t *r, ngx_str_t name, off_t offset)
{
    (void)offset;
    ngx_http_modsecurity_ctx_t *ctx = NULL;
    const ngx_http_core_loc_conf_t *clcf = NULL;
    char *connection = NULL;
    ngx_str_t value;

    clcf = ngx_http_get_module_loc_conf(r, ngx_http_core_module);
    ctx = ngx_http_modsecurity_get_module_ctx(r);

#if (NGX_HTTP_V2)
    /* NGINX does not emit HTTP/1.x hop-by-hop headers on an HTTP/2 stream.
     * Do not make ModSecurity inspect a fictional Connection or Keep-Alive
     * response header. */
    if (r->stream) {
        return 1;
    }
#endif
#if defined(nginx_version) && nginx_version >= 1025000
    /* HTTP/3 has the same hop-by-hop-header prohibition.  Its requests do
     * not use the HTTP/2 stream pointer, so guard the native H3 version
     * separately before constructing either synthetic header. */
    if (r->http_version == NGX_HTTP_VERSION_30) {
        return 1;
    }
#endif

    /* The HTTP/1 terminal filter sends no headers for HTTP/0.9. */
    if (r->http_version < NGX_HTTP_VERSION_10) {
        return 1;
    }

    /* The chunked filter and, while the worker shuts down, the HTTP/1 header
     * filter clear r->keepalive after this filter has run (upstream #421). */
    if (r->headers_out.status == NGX_HTTP_SWITCHING_PROTOCOLS) {
        connection = "upgrade";
    } else if (r->keepalive && !ngx_terminate && !ngx_exiting
               && ngx_http_modsecurity_chunked_outcome(r) != -1)
    {
        connection = "keep-alive";
        if (clcf->keepalive_header)
        {
            u_char buf[1024];
            ngx_sprintf(buf, "timeout=%T%Z", clcf->keepalive_header);
            ngx_str_t name2 = ngx_string("Keep-Alive");

            value.data = buf;
            value.len = strlen((char *)buf);

#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
            ngx_http_modsecurity_store_ctx_header(r, &name2, &value);
#endif

            if (ngx_http_modsecurity_add_n_response_header(ctx,
                    (const unsigned char *) name2.data,
                    name2.len,
                    (const unsigned char *) value.data,
                    value.len) != 1) {
                ngx_log_error(NGX_LOG_WARN, r->connection->log, 0,
                    "ModSecurity: failed to add synthetic response header for inspection");
                return NGX_ERROR;
            }
        }
    } else {
        connection = "close";
    }

    value.data = (u_char *) connection;
    value.len = strlen(connection);

#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
    ngx_http_modsecurity_store_ctx_header(r, &name, &value);
#endif

    return ngx_http_modsecurity_add_n_response_header(ctx,
        (const unsigned char *) name.data,
        name.len,
        (const unsigned char *) value.data,
        value.len);
}

static ngx_int_t
ngx_http_modsecurity_resolv_header_transfer_encoding(ngx_http_request_t *r, ngx_str_t name, off_t offset)
{
    (void)offset;
    ngx_http_modsecurity_ctx_t *ctx = NULL;

#if (NGX_HTTP_V2)
    /* Transfer-Encoding is a hop-by-hop HTTP/1.x header and is not valid on
     * an HTTP/2 stream.  Return before consulting r->chunked so that the
     * synthetic header cannot be exposed to ModSecurity on H2. */
    if (r->stream) {
        return 1;
    }
#endif
#if defined(nginx_version) && nginx_version >= 1025000
    /* HTTP/3 also forbids Transfer-Encoding.  Keep this under the same
     * compatible native-H3 guard used by the other header resolvers. */
    if (r->http_version == NGX_HTTP_VERSION_30) {
        return 1;
    }
#endif

    /* r->chunked is set by the chunked filter, which runs after this one. */
    if (ngx_http_modsecurity_chunked_outcome(r) == 1) {
        ngx_str_t value = ngx_string("chunked");

        ctx = ngx_http_modsecurity_get_module_ctx(r);

#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
        ngx_http_modsecurity_store_ctx_header(r, &name, &value);
#endif

        return ngx_http_modsecurity_add_n_response_header(ctx,
            (const unsigned char *) name.data,
            name.len,
            (const unsigned char *) value.data,
            value.len);
    }

    return 1;
}

static ngx_int_t
ngx_http_modsecurity_resolv_header_vary(ngx_http_request_t *r, ngx_str_t name, off_t offset)
{
    (void)offset;
#if (NGX_HTTP_GZIP)
    ngx_http_modsecurity_ctx_t *ctx = NULL;
    const ngx_http_core_loc_conf_t *clcf = NULL;

    clcf = ngx_http_get_module_loc_conf(r, ngx_http_core_module);
    if (r->gzip_vary && clcf->gzip_vary) {
        ngx_str_t value = ngx_string("Accept-Encoding");

        ctx = ngx_http_modsecurity_get_module_ctx(r);

#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
        ngx_http_modsecurity_store_ctx_header(r, &name, &value);
#endif

        return ngx_http_modsecurity_add_n_response_header(ctx,
            (const unsigned char *) name.data,
            name.len,
            (const unsigned char *) value.data,
            value.len);
    }
#endif

    return 1;
}

/*
 * Phase 3 is still before NGINX's terminal header filter.  Preserve only
 * bounded metadata about a disruptive response-header decision before the
 * request is finalized; neither response headers nor body bytes are copied
 * into the evidence stream.
 */
static ngx_int_t
ngx_http_modsecurity_phase3_log_event(ngx_http_request_t *r,
    const ngx_http_modsecurity_conf_t *mcf, int original_status,
    const char *wanted, const char *actual)
{
    msconnector_event event;
    const ngx_http_modsecurity_ctx_t *ctx = ngx_http_modsecurity_get_module_ctx(r);

    if (mcf == NULL || mcf->phase4_log_file == NULL ||
        mcf->phase4_log_file->fd == NGX_INVALID_FILE) {
        return NGX_OK;
    }

    msconnector_event_init(&event);
    event.meta.message_id = MSCONN_EVENT_RESPONSE_BLOCKED;
    event.meta.level = msconnector_event_default_level(event.meta.message_id);
    event.meta.message = msconnector_event_default_message(event.meta.message_id);
    event.meta.event = "phase3_intervention";
    event.meta.connector = "nginx";
    event.meta.integration_mode = "native-nginx-http-module";
    event.meta.transaction_id = ctx != NULL && ctx->event_transaction_id.len > 0U
        ? (const char *)ctx->event_transaction_id.data : "";
    event.decision.phase = MSCONNECTOR_PHASE_RESPONSE_HEADERS;
    event.decision.status = MSCONNECTOR_STATUS_BLOCKED;
    event.decision.action = actual;
    event.decision.requested_action = wanted;
    event.decision.actual_action = actual;
    event.decision.rule_id = ctx != NULL ? ctx->last_intervention_rule_id : "";
    event.decision.reason = "response_headers_before_commit";
    event.http.http_status = ctx != NULL && ctx->last_intervention_status > 0
        ? (int)ctx->last_intervention_status : NGX_HTTP_FORBIDDEN;
    event.http.original_http_status = original_status;
    event.http.visible_http_status = event.http.http_status;
    event.http.transport_result = "http_status";
    event.flags.late_intervention = 0;
    event.flags.response_started = 0;
    event.flags.response_committed = 0;
    event.flags.headers_sent = 0;
    event.flags.body_started = 0;
    event.flags.body_truncated = 0;
    event.flags.connection_aborted = 0;

    return ngx_http_modsecurity_write_phase_event_jsonl(r, mcf, &event,
        "phase3");
}

/*
 * nginx's terminal header filters (HTTP/1, HTTP/2 and HTTP/3), which run
 * after this one, turn a relative Location into an absolute URL when
 * absolute_redirect is on.  Build the same value so that the rules see the
 * Location that is sent; nginx's own header is not changed.  The value is
 * returned unchanged when nginx leaves it alone (upstream ModSecurity-nginx
 * #423).
 */
static ngx_int_t
ngx_http_modsecurity_location(ngx_http_request_t *r, ngx_str_t *value)
{
    const ngx_http_core_loc_conf_t *clcf;
    const ngx_http_core_srv_conf_t *cscf;
    ngx_connection_t *c;
    ngx_str_t host;
    ngx_uint_t port;
    ngx_uint_t https;
    u_char *p;
    u_char addr[NGX_SOCKADDR_STRLEN];

    *value = r->headers_out.location->value;

    if (value->len == 0 || value->data[0] != '/') {
        return NGX_OK;
    }

    clcf = ngx_http_get_module_loc_conf(r, ngx_http_core_module);

#if defined(nginx_version) && nginx_version >= 1011008
    if (!clcf->absolute_redirect) {
        return NGX_OK;
    }
#endif

    c = r->connection;

    if (clcf->server_name_in_redirect) {
        cscf = ngx_http_get_module_srv_conf(r, ngx_http_core_module);
        host = cscf->server_name;

    } else if (r->headers_in.server.len) {
        host = r->headers_in.server;

    } else {
        host.len = NGX_SOCKADDR_STRLEN;
        host.data = addr;

        if (ngx_connection_local_sockaddr(c, &host, 0) != NGX_OK) {
            return NGX_ERROR;
        }
    }

    https = 0;

#if defined(nginx_version) && nginx_version >= 1025000
    if (r->http_version >= NGX_HTTP_VERSION_30) {
        https = 1;
    }
#endif

#if (NGX_HTTP_SSL)
    if (c->ssl) {
        https = 1;
    }
#endif

    port = 0;

    if (clcf->port_in_redirect) {
        port = ngx_inet_get_port(c->local_sockaddr);
        if (port == (https ? 443U : 80U)) {
            port = 0;
        }
    }

    p = ngx_pnalloc(r->pool, sizeof("https://:65535") - 1 + host.len
                             + r->headers_out.location->value.len);
    if (p == NULL) {
        return NGX_ERROR;
    }

    value->data = p;

    p = ngx_sprintf(p, "%s://%V", https ? "https" : "http", &host);

    if (port) {
        p = ngx_sprintf(p, ":%ui", port);
    }

    p = ngx_cpymem(p, r->headers_out.location->value.data,
                   r->headers_out.location->value.len);

    value->len = (size_t) (p - value->data);

    return NGX_OK;
}

static ngx_int_t
ngx_http_modsecurity_add_response_headers(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx)
{
    const ngx_list_part_t *part = &r->headers_out.headers.part;
    ngx_table_elt_t *data = part->elts;
    const ngx_table_elt_t *header;
    ngx_str_t key;
    ngx_str_t value;
    ngx_uint_t i;

    for (i = 0; ngx_http_modsecurity_headers_out[i].name.len; i++) {
        dd(" Sending header to ModSecurity - header: `%.*s'.",
            (int) ngx_http_modsecurity_headers_out[i].name.len,
            ngx_http_modsecurity_headers_out[i].name.data);

        if (ngx_http_modsecurity_headers_out[i].resolver(r,
                ngx_http_modsecurity_headers_out[i].name,
                ngx_http_modsecurity_headers_out[i].offset) != 1) {
            ngx_log_error(NGX_LOG_WARN, r->connection->log, 0,
                "ModSecurity: failed to add synthetic response header for inspection");
            return NGX_ERROR;
        }
    }

    i = 0U;
    while ((header = ngx_http_modsecurity_next_header(&part, &data,
            &i)) != NULL) {

        /* Deleted headers are not sent; dedicated resolvers already supplied
         * these specific list entries, not all entries of the same name. */
        if (header->hash == 0 || header == r->headers_out.server ||
            header == r->headers_out.date ||
            (header == r->headers_out.last_modified &&
             r->headers_out.last_modified_time != -1)) {
            continue;
        }
        key = header->key;
        value = header->value;

        if (header == r->headers_out.location) {
            if (ngx_http_modsecurity_location(r, &value) != NGX_OK) {
                ngx_log_error(NGX_LOG_WARN, r->connection->log, 0,
                    "ModSecurity: failed to build the Location response "
                    "header for inspection");
                return NGX_ERROR;
            }

            /* nginx sends an absolute Location under this name */
            if (value.data != header->value.data) {
                ngx_str_set(&key, "Location");
            }
        }

#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
        ngx_http_modsecurity_store_ctx_header(r, &key, &value);
#endif

        /* Doing this ugly cast here, explanation on the request header. */
        if (ngx_http_modsecurity_add_n_response_header(ctx,
                (const unsigned char *)key.data,
                key.len,
                (const unsigned char *)value.data,
                value.len) != 1) {
            ngx_log_error(NGX_LOG_WARN, r->connection->log, 0,
                "ModSecurity: failed to add response header for inspection");
            return NGX_ERROR;
        }
    }

    return NGX_OK;
}

static ngx_int_t
ngx_http_modsecurity_response_header_metrics(ngx_http_request_t *r,
    size_t *count, size_t *bytes)
{
    return ngx_http_modsecurity_header_metrics(r == NULL ? NULL
        : &r->headers_out.headers, count, bytes);
}

/* Record the terminal filters' framing decision on the owning transaction;
 * a later post_action may change r->header_only or the output status. */
static ngx_int_t
ngx_http_modsecurity_forward_headers(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx)
{
    ngx_int_t rc = ngx_http_next_header_filter(r);
    if (r->header_sent && rc != NGX_ERROR && !ctx->response_headers_forwarded) {
        ctx->response_headers_forwarded = 1;
        ctx->no_response_body = r->header_only ||
            r->headers_out.status == NGX_HTTP_SWITCHING_PROTOCOLS;
    }
    return rc;
}

/* Compare only complete tokens. NGINX's case-insensitive comparison takes
 * mutable pointers even though it does not write them. */
static ngx_uint_t
ngx_http_modsecurity_is_compression_coding(u_char *start, size_t len)
{
    static const ngx_str_t codings[] = {
        ngx_string("gzip"), ngx_string("x-gzip"), ngx_string("deflate"),
        ngx_string("br"), ngx_string("zstd"), ngx_string("dcb"),
        ngx_string("dcz"), ngx_string("pack200-gzip"), ngx_string("compress"),
        ngx_string("x-compress"), ngx_null_string
    };
    for (const ngx_str_t *c = codings; c->len; ++c) {
        if (len == c->len && ngx_strncasecmp(start, c->data, c->len) == 0) {
            return 1;
        }
    }
    return 0;
}

static ngx_uint_t
ngx_http_modsecurity_contains_compression_coding(ngx_str_t value)
{
    u_char *pos = value.data;
    const u_char *last = pos + value.len;
    while (pos < last) {
        while (pos < last && (*pos == ' ' || *pos == '\t' || *pos == ',')) {
            ++pos;
        }
        u_char *start = pos;
        while (pos < last && *pos != ' ' && *pos != '\t' && *pos != ',') {
            ++pos;
        }
        if (ngx_http_modsecurity_is_compression_coding(start,
                (size_t)(pos - start))) {
            return 1;
        }
    }
    return 0;
}

/* Return a known compression coding from any active Content-Encoding
 * header, including comma-separated and repeated fields. */
static const ngx_table_elt_t *
ngx_http_modsecurity_response_encoding(const ngx_http_request_t *r)
{
    static u_char header_name[] = "Content-Encoding";
    const ngx_list_part_t *part = &r->headers_out.headers.part;
    ngx_table_elt_t *data = part->elts;
    ngx_uint_t i = 0;
    const ngx_table_elt_t *h;

    while ((h = ngx_http_modsecurity_next_header(&part, &data, &i)) != NULL) {
        if (h->hash == 0 || h->key.data == NULL || h->value.data == NULL ||
            h->key.len != sizeof(header_name) - 1U ||
            ngx_strncasecmp(h->key.data, header_name,
                sizeof(header_name) - 1U) != 0) {
            continue;
        }
        if (ngx_http_modsecurity_contains_compression_coding(h->value)) {
            return h;
        }
    }
    return NULL;
}

static void
ngx_http_modsecurity_prepare_response_encoding(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx)
{
    if (ngx_http_modsecurity_response_encoding(r) == NULL) {
        r->filter_need_in_memory = 1;
        return;
    }
    ctx->response_body_encoded = 1;
    if (!r->header_only && r->method != NGX_HTTP_HEAD &&
        r->headers_out.status != NGX_HTTP_NO_CONTENT &&
        r->headers_out.status != NGX_HTTP_NOT_MODIFIED) {
        ngx_log_error(NGX_LOG_INFO, r->connection->log, 0,
            "ModSecurity: response body not inspected due to Content-Encoding");
    }
}

/* A cached response is safe to continue after filter finalization only for
 * the current upstream, not an earlier cached X-Accel-Redirect. */
static ngx_uint_t
ngx_http_modsecurity_cache_hit(const ngx_http_request_t *r)
{
#if (NGX_HTTP_CACHE)
    if (r->upstream == NULL || !r->cached || r->cache == NULL) {
        return 0;
    }
    switch (r->upstream->cache_status) {
    case NGX_HTTP_CACHE_HIT:
    case NGX_HTTP_CACHE_STALE:
    case NGX_HTTP_CACHE_UPDATING:
    case NGX_HTTP_CACHE_REVALIDATED:
        return 1;
    default:
        return 0;
    }
#else
    (void)r;
    return 0;
#endif
}

/* Responses that are delivered piece by piece by intent are never held: the
 * protocol, the media type or the backend (X-Accel-Buffering: no) says so. */
static ngx_uint_t
ngx_http_modsecurity_response_streams(const ngx_http_request_t *r)
{
    const ngx_http_upstream_t *u = r->upstream;

    if (u != NULL &&
        (u->upgrade || (u->conf->buffering && !u->buffering))) {
        return 1;
    }
#ifdef NGX_HTTP_CONNECT
    if (r->method == NGX_HTTP_CONNECT) {
        return 1;
    }
#endif
    return msconnector_response_hold_exempt_type(
        (const char *)r->headers_out.content_type.data,
        r->headers_out.content_type.len);
}

/* Keep the headers back while the body may still be small enough to be
 * inspected completely before anything reaches the client. */
static ngx_int_t
ngx_http_modsecurity_allow_response_headers(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx)
{
    const ngx_http_modsecurity_conf_t *mcf = ctx->lifetime.conf;

    if (!ctx->response_body_encoded && r == r->main &&
        r->method != NGX_HTTP_HEAD && !r->header_only &&
        !r->header_sent && !r->error_page &&
        r->headers_out.status >= NGX_HTTP_OK &&
        r->headers_out.status != NGX_HTTP_NO_CONTENT &&
        r->headers_out.status != NGX_HTTP_NOT_MODIFIED &&
        r->headers_out.content_length_n != 0 &&
        r->headers_out.content_length_n <=
            (off_t)MSCONNECTOR_RESPONSE_HOLD_LIMIT && mcf != NULL &&
        !mcf->phase4_streaming_only &&
        !ngx_http_modsecurity_response_streams(r)) {
        ctx->response_headers_pending = 1;
        return NGX_OK;
    }
    return ngx_http_modsecurity_forward_headers(r, ctx);
}

ngx_int_t
ngx_http_modsecurity_release_response_headers(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx)
{
    if (ctx == NULL || !ctx->response_headers_pending) {
        return NGX_OK;
    }
    ctx->response_headers_pending = 0;
    return ngx_http_modsecurity_forward_headers(r, ctx);
}

/* Replace the prepared response with a redirect to the Location that the
 * connector has installed. The body filter drains the old response. */
ngx_int_t
ngx_http_modsecurity_send_redirect(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, ngx_int_t status)
{
    ctx->response_replaced = 1;
    r->headers_out.status = (ngx_uint_t)status;
    ngx_str_null(&r->headers_out.status_line);
    ngx_http_clear_content_length(r);
    r->headers_out.content_length_n = 0;
    r->header_only = 1;
    return ngx_http_next_header_filter(r);
}

static ngx_int_t
ngx_http_modsecurity_finalize_response_block(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, ngx_int_t status)
{
    ngx_int_t rc;

    ngx_http_modsecurity_keep_replacement_page(r);
    rc = ngx_http_filter_finalize_request(r, &ngx_http_modsecurity_module,
        status);
    if (rc == NGX_AGAIN) {
        /* The error page is queued but another module's context may have
         * been cleared by finalization. Stop unsafe content handlers. */
        if (r->content_handler != NULL &&
            !ngx_http_modsecurity_cache_hit(r)) {
            return NGX_ERROR;
        }
        r->header_only = 1;
        ctx->response_replaced = 1;
        ctx->replacement_page_pending = 1;
    }
    return rc;
}

static ngx_int_t
ngx_http_modsecurity_handle_response_header_intervention(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, ngx_uint_t status, int ret)
{
    const ngx_http_modsecurity_conf_t *mcf;
    const char *wanted;
    msconnector_nginx_intervention_disposition disposition;

    disposition = ngx_http_modsecurity_intervention_disposition(ret,
        r->error_page);
    if (disposition == MSCONNECTOR_NGINX_INTERVENTION_FAILURE) {
        /* A disruptive intervention can no longer be materialized safely
         * after headers have committed.  Do not pass it through as an allow
         * and do not synthesize a second response. */
        ctx->intervention_triggered = 1;
        return NGX_ERROR;
    }
    if (disposition == MSCONNECTOR_NGINX_INTERVENTION_BYPASS) {
        return ngx_http_next_header_filter(r);
    }
    if (disposition == MSCONNECTOR_NGINX_INTERVENTION_ALLOW) {
        return ngx_http_modsecurity_allow_response_headers(r, ctx);
    }

    mcf = ngx_http_get_module_loc_conf(r, ngx_http_modsecurity_module);
    if (ctx->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        ctx->intervention_triggered = 1;
        r->error_page = 1;
        (void)ngx_http_modsecurity_log_technical_failure(r, ctx,
            MSCONNECTOR_PHASE_RESPONSE_HEADERS, ctx->contract.error_class,
            NGX_HTTP_INTERNAL_SERVER_ERROR);
        return ngx_http_modsecurity_finalize_response_block(r, ctx,
            NGX_HTTP_INTERNAL_SERVER_ERROR);
    }
    wanted = ctx->last_intervention_status >= 300 &&
        ctx->last_intervention_status < 400 ? "redirect" : "deny";
    if (ngx_http_modsecurity_phase3_log_event(r, mcf, (int) status,
            wanted, wanted) != NGX_OK) {
        return NGX_ERROR;
    }
    ctx->intervention_triggered = 1;
    if (ctx->intervention_redirect_location_installed &&
        r->headers_out.location != NULL) {
        /* Only the redirect helper's connector-owned Location denotes a
         * response replacement.  A status-only intervention may retain an
         * upstream Location and must use finalization, which cleans that
         * pending response's headers. */
        return ngx_http_modsecurity_send_redirect(r, ctx, ret);
    }
    return ngx_http_modsecurity_finalize_response_block(r, ctx, ret);
}

#if (NGX_HTTP_MODSECURITY_EARLY_HINTS)
/* A 103 is not a final response inspectable by libModSecurity. Only an
 * explicit pass setting permits uninspected interim headers. */
static ngx_int_t
ngx_http_modsecurity_early_hints_filter(ngx_http_request_t *r)
{
    const ngx_http_modsecurity_conf_t *mcf =
        ngx_http_get_module_loc_conf(r, ngx_http_modsecurity_module);
    if (r != r->main || mcf == NULL || mcf->enable != 1 ||
        ngx_http_modsecurity_get_module_ctx(r) == NULL ||
        mcf->early_hints == NGX_HTTP_MODSECURITY_EARLY_HINTS_PASS) {
        return ngx_http_next_early_hints_filter(r);
    }
    return NGX_OK;
}
#endif

ngx_int_t
ngx_http_modsecurity_header_filter_init(void)
{
    ngx_http_next_header_filter = ngx_http_top_header_filter;
    ngx_http_top_header_filter = ngx_http_modsecurity_header_filter;
#if (NGX_HTTP_MODSECURITY_EARLY_HINTS)
    ngx_http_next_early_hints_filter = ngx_http_top_early_hints_filter;
    ngx_http_top_early_hints_filter = ngx_http_modsecurity_early_hints_filter;
#endif

    return NGX_OK;
}


static ngx_int_t
ngx_http_modsecurity_forward_subrequest_headers(ngx_http_request_t *r)
{
    if (ngx_http_modsecurity_get_module_ctx(r->main) != NULL) {
        r->filter_need_in_memory = 1;
    }
    return ngx_http_next_header_filter(r);
}

ngx_int_t
ngx_http_modsecurity_header_filter(ngx_http_request_t *r)
{
    ngx_http_modsecurity_ctx_t *ctx;
    int ret = 0;
    ngx_uint_t status;
    const char *http_response_ver;
    ngx_http_modsecurity_pcre_pool_snapshot_t old_pool;
    const ngx_http_modsecurity_conf_t *mcf;
    size_t response_header_count;
    size_t response_header_bytes;
    const char *response_content_type = NULL;
    ngx_http_modsecurity_engine_call_measurement measurement;


/* XXX: if NOT_MODIFIED, do we need to process it at all?  see xslt_header_filter() */

    /* SSI/slice output belongs to the main response, whose filter must
     * receive subrequest file data as well as ordinary memory buffers. */
    if (r != r->main) {
        return ngx_http_modsecurity_forward_subrequest_headers(r);
    }
    ctx = ngx_http_modsecurity_get_module_ctx(r);

    dd("header filter, recovering ctx: %p", ctx);

    if (ctx == NULL)
    {
        dd("something really bad happened or ModSecurity is disabled. going to the next filter.");
        return ngx_http_next_header_filter(r);
    }

    if (ctx->response_headers_processing_failed) {
        return NGX_ERROR;
    }

    if (ctx->intervention_triggered) {
        ctx->response_headers_pending = 0;
        return ngx_http_next_header_filter(r);
    }

    ngx_http_modsecurity_validate_response_mapper(ctx, r,
        NGX_HTTP_MODSECURITY_RESPONSE_MAPPER_DIAGNOSTIC_HEADER);
    ctx->common_response_validated = 1;

/* The context may already have been processed by an earlier header-filter
 * invocation; preserve NGINX's next-filter behavior in that case. */

    if (ctx && ctx->processed)
    {
        dd("Already processed... going to the next header...");
        return ctx->response_headers_pending ? NGX_OK
            : ngx_http_next_header_filter(r);
    }

    /* Keep the response body in memory for the native response inspection
     * path. This remains enabled independently of SecResponseBody so the
     * filter lifecycle is consistent for every processed request. */
    ngx_http_modsecurity_prepare_response_encoding(r, ctx);
    /* The range filter must not replace the inspected entity with a partial
     * representation. This also suppresses the Accept-Ranges advertisement. */
    ngx_http_clear_accept_ranges(r);

    ctx->processed = 1;
    /*
     *
     * Assuming ModSecurity module is running immediately before the
     * ngx_http_header_filter, we will be able to populate ModSecurity with
     * headers from the headers_out structure.
     *
     * As ngx_http_header_filter place a direct call to the
     * ngx_http_write_filter_module, we cannot hook between those two. In order
     * to enumerate all headers, we first look at the headers_out structure,
     * and later we look into the ngx_list_part_t. The ngx_list_part_t must be
     * checked. Other module(s) in the chain may added some content to it.
     *
    */
    if (ngx_http_modsecurity_add_response_headers(r, ctx) != NGX_OK) {
        ctx->response_headers_processing_failed = 1;
        ctx->intervention_triggered = 1;
        return NGX_ERROR;
    }

    /* prepare extra paramters for msc_process_response_headers() */
    if (r->err_status) {
        status = r->err_status;
    } else {
        status = r->headers_out.status;
    }
    mcf = ngx_http_get_module_loc_conf(r, ngx_http_modsecurity_module);
    if (r->headers_out.content_type.len > 0U) {
        response_content_type = ngx_str_to_char(r->headers_out.content_type,
            r->pool);
    }
    /* The contract tracks body bytes for overflow/lifecycle integrity only;
     * libModSecurity owns response-inspection limits in every P4 mode. Check
     * the host's wider status before converting it to the Engine/Common int. */
    if (mcf == NULL || status > INT_MAX || response_content_type == (char *)-1 ||
        ngx_http_modsecurity_response_header_metrics(r, &response_header_count,
            &response_header_bytes) != NGX_OK ||
        msconnector_transaction_contract_record_response_metadata(
            &ctx->contract, (int)status, response_content_type,
            response_header_count, response_header_bytes) !=
            MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        ctx->response_headers_processing_failed = 1;
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: failed to record canonical response metadata");
        return NGX_ERROR;
    }

    /* The WAF-visible response version must match the negotiated request
     * protocol, including the native HTTP/3 mapping where available. */
    http_response_ver = "HTTP 1.1";
#if (NGX_HTTP_V2)
    if (r->stream) {
        http_response_ver = "HTTP 2.0";
    }
#endif
#if defined(nginx_version) && nginx_version >= 1025000
    if (r->http_version == NGX_HTTP_VERSION_30) {
        http_response_ver = "HTTP 3.0";
    }
#endif

    old_pool = ngx_http_modsecurity_pcre_malloc_init(r->pool);
    if (ngx_http_modsecurity_contract_begin(ctx,
            MSCONNECTOR_PHASE_RESPONSE_HEADERS) != NGX_OK) {
        ngx_http_modsecurity_pcre_malloc_done(old_pool);
        ctx->response_headers_processing_failed = 1;
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: invalid canonical P3 transition");
        return NGX_ERROR;
    }
    ctx->native_event_phase = MSCONNECTOR_PHASE_RESPONSE_HEADERS;
    if (ngx_http_modsecurity_engine_call_begin(r,
            MSCONNECTOR_PHASE_RESPONSE_HEADERS, &measurement) != NGX_OK) {
        ngx_http_modsecurity_pcre_malloc_done(old_pool);
        ctx->response_headers_processing_failed = 1;
        (void)ngx_http_modsecurity_log_technical_failure(r, ctx,
            MSCONNECTOR_PHASE_RESPONSE_HEADERS, ctx->contract.error_class,
            NGX_HTTP_INTERNAL_SERVER_ERROR);
        return NGX_ERROR;
    }
    ret = msc_process_response_headers(ctx->modsec_transaction, (int)status, http_response_ver);
    if (ngx_http_modsecurity_engine_call_finish(r,
            MSCONNECTOR_PHASE_RESPONSE_HEADERS, &measurement, ret) != NGX_OK) {
        ngx_http_modsecurity_pcre_malloc_done(old_pool);
        ctx->response_headers_processing_failed = 1;
        /* Valid over-budget P3 calls already wrote timing plus a single
         * technical timeout. Clock failures need their own sealed cause. */
        if (ctx->contract.error_class !=
                MSCONNECTOR_TRANSACTION_ERROR_ENGINE_TIMEOUT) {
            (void)ngx_http_modsecurity_log_technical_failure(r, ctx,
                MSCONNECTOR_PHASE_RESPONSE_HEADERS, ctx->contract.error_class,
                NGX_HTTP_INTERNAL_SERVER_ERROR);
        }
        return NGX_ERROR;
    }
    if (ret != 1) {
        ngx_http_modsecurity_pcre_malloc_done(old_pool);
        ctx->response_headers_processing_failed = 1;
        ctx->intervention_triggered = 1;
        if (msconnector_transaction_contract_fail(&ctx->contract,
                MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE, 0U) !=
            MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
            ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
                "ModSecurity: invalid canonical P3 native-error transition");
        }
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: native response header processing failed");
        (void)ngx_http_modsecurity_log_technical_failure(r, ctx,
            MSCONNECTOR_PHASE_RESPONSE_HEADERS,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE,
            NGX_HTTP_INTERNAL_SERVER_ERROR);
        return NGX_ERROR;
    }
    if (ngx_http_modsecurity_contract_complete(ctx,
            MSCONNECTOR_PHASE_RESPONSE_HEADERS) != NGX_OK) {
        ngx_http_modsecurity_pcre_malloc_done(old_pool);
        ctx->response_headers_processing_failed = 1;
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: invalid canonical P3 completion");
        return NGX_ERROR;
    }
    ngx_http_modsecurity_pcre_malloc_done(old_pool);
    ctx->response_headers_seen = 1;
    ret = ngx_http_modsecurity_process_intervention(ctx->modsec_transaction, r, 0);
    return ngx_http_modsecurity_handle_response_header_intervention(r, ctx,
        status, ret);
}
