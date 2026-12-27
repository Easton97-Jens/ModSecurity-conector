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


#ifndef _NGX_HTTP_MODSECURITY_COMMON_H_INCLUDED_
#define _NGX_HTTP_MODSECURITY_COMMON_H_INCLUDED_

#include <nginx.h>
#include <ngx_config.h>
#include <ngx_core.h>
#include <ngx_http.h>

#include <modsecurity/modsecurity.h>
#include <modsecurity/transaction.h>

#include "msconnector/config.h"
#include "msconnector/event_jsonl.h"
#include "msconnector/limits.h"
#include "msconnector/phase.h"
#include "msconnector/response_hold.h"
#include "msconnector/rule_load_stats.h"
#include "msconnector/transaction_contract.h"
#include "msconnector/transaction_state.h"
#include "ngx_http_modsecurity_event_uri.h"
#include "ngx_http_modsecurity_engine_call_budget.h"


/* #define MSC_USE_RULES_SET 1 */

#if defined(MODSECURITY_CHECK_VERSION)
#if MODSECURITY_VERSION_NUM >= 304010
#define MSC_USE_RULES_SET 1
#endif
#endif

#if defined(MSC_USE_RULES_SET)
#include <modsecurity/rules_set.h>
#else
#include <modsecurity/rules.h>
#endif


/**
 * TAG_NUM:
 *
 * Alpha  - 001
 * Beta   - 002
 * Dev    - 010
 * Rc1    - 051
 * Rc2    - 052
 * ...
 * Release- 100
 *
 */

#define MODSECURITY_NGINX_MAJOR "1"
#define MODSECURITY_NGINX_MINOR "0"
#define MODSECURITY_NGINX_PATCHLEVEL "4"
#define MODSECURITY_NGINX_TAG ""
#define MODSECURITY_NGINX_TAG_NUM "100"

#define MODSECURITY_NGINX_VERSION MODSECURITY_NGINX_MAJOR "." \
    MODSECURITY_NGINX_MINOR "." MODSECURITY_NGINX_PATCHLEVEL \
    MODSECURITY_NGINX_TAG

#define MODSECURITY_NGINX_VERSION_NUM MODSECURITY_NGINX_MAJOR \
    MODSECURITY_NGINX_MINOR MODSECURITY_NGINX_PATCHLEVEL \
    MODSECURITY_NGINX_TAG_NUM

#define MODSECURITY_NGINX_WHOAMI "ModSecurity-nginx v" \
    MODSECURITY_NGINX_VERSION

typedef struct {
    ngx_str_t name;
    ngx_str_t value;
} ngx_http_modsecurity_header_t;


/* Iterate one NGINX list header at a time, including headers in chained
 * parts. Keeping this traversal in one helper prevents request and response
 * paths from drifting while leaving their phase-specific inspection actions
 * in their respective callers. */
static ngx_inline ngx_table_elt_t *
ngx_http_modsecurity_next_header(const ngx_list_part_t **part,
    ngx_table_elt_t **data, ngx_uint_t *index)
{
    for (;;) {
        if (*index < (*part)->nelts) {
            return &(*data)[(*index)++];
        }

        if ((*part)->next == NULL) {
            return NULL;
        }

        *part = (*part)->next;
        *data = (*part)->elts;
        *index = 0U;
    }
}


/* HTTP/3 retains the received :authority outside the ordinary header list.
 * Expose it only to the inspection adapter, without changing NGINX's headers
 * or substituting a configured routing name. Preserve the original port just
 * as NGINX's HTTP/2 Host shim does. An explicit Host always takes precedence. */
static ngx_inline ngx_str_t
ngx_http_modsecurity_http3_authority(const ngx_http_request_t *r)
{
    ngx_str_t authority = ngx_null_string;
#if (NGX_HTTP_V3) && defined(NGX_HTTP_VERSION_30)
    u_char host_name[] = "Host";
    const ngx_list_part_t *part;
    ngx_table_elt_t *data;
    ngx_table_elt_t *header;
    ngx_uint_t index;

    if (r == NULL || r->http_version != NGX_HTTP_VERSION_30 ||
        r->headers_in.host != NULL || r->host_start == NULL ||
        r->host_end == NULL || r->host_end <= r->host_start) {
        return authority;
    }

    part = &r->headers_in.headers.part;
    data = part->elts;
    index = 0U;
    while ((header = ngx_http_modsecurity_next_header(&part, &data,
            &index)) != NULL) {
        if (header->key.len == sizeof("Host") - 1U &&
            ngx_strncasecmp(header->key.data, host_name,
                sizeof("Host") - 1U) == 0) {
            return authority;
        }
    }

    authority.data = r->host_start;
    authority.len = (size_t)(r->host_end - r->host_start);
#else
    (void)r;
#endif
    return authority;
}


typedef enum {
    NGX_MODSECURITY_HEADER_METRICS_INVALID = -1,
    NGX_MODSECURITY_HEADER_METRICS_OK = 0,
    NGX_MODSECURITY_HEADER_METRICS_LIMIT = 1
} ngx_http_modsecurity_header_metrics_result_t;

/* Keep malformed entries distinct from the aggregate resource limits. */
static ngx_inline ngx_http_modsecurity_header_metrics_result_t
ngx_http_modsecurity_header_metrics_checked(ngx_list_t *headers,
    size_t *count, size_t *bytes)
{
    ngx_list_part_t *part;
    const ngx_table_elt_t *data;
    ngx_uint_t index;

    if (headers == NULL || count == NULL || bytes == NULL) {
        return NGX_MODSECURITY_HEADER_METRICS_INVALID;
    }
    *count = 0U;
    *bytes = 0U;
    part = &headers->part;
    data = part->elts;
    index = 0U;
    for (;;) {
        if (part->nelts > 0U && data == NULL) {
            return NGX_MODSECURITY_HEADER_METRICS_INVALID;
        }
        if (index >= part->nelts) {
            if (part->next == NULL) {
                return NGX_MODSECURITY_HEADER_METRICS_OK;
            }
            part = part->next;
            data = part->elts;
            index = 0U;
            continue;
        }
        if (data[index].key.data == NULL ||
            (data[index].value.len > 0U && data[index].value.data == NULL) ||
            data[index].key.len == 0U ||
            data[index].key.len > MSCONNECTOR_MAX_HEADER_NAME_LENGTH ||
            data[index].value.len > MSCONNECTOR_MAX_HEADER_VALUE_LENGTH) {
            return NGX_MODSECURITY_HEADER_METRICS_INVALID;
        }
        if (*count >= MSCONNECTOR_MAX_HEADER_COUNT ||
            data[index].key.len > MSCONNECTOR_MAX_TOTAL_HEADER_BYTES - *bytes ||
            data[index].value.len > MSCONNECTOR_MAX_TOTAL_HEADER_BYTES - *bytes -
                data[index].key.len) {
            return NGX_MODSECURITY_HEADER_METRICS_LIMIT;
        }
        ++*count;
        *bytes += data[index].key.len + data[index].value.len;
        ++index;
    }
}


/* Existing request/response callers retain their binary validation result. */
static ngx_inline ngx_int_t
ngx_http_modsecurity_header_metrics(ngx_list_t *headers,
    size_t *count, size_t *bytes)
{
    return ngx_http_modsecurity_header_metrics_checked(headers, count, bytes) ==
        NGX_MODSECURITY_HEADER_METRICS_OK ? NGX_OK : NGX_ERROR;
}


/* On a parsed internal redirect the original request line still contains
 * the client's method, while nginx may have rewritten method_name to GET. */
static ngx_inline ngx_str_t
ngx_http_modsecurity_original_method(ngx_http_request_t *r)
{
    ngx_str_t method = r->method_name;
    if (r->internal && r->request_line.data != NULL &&
        r->request_line.len > 0U &&
        (r->request_start == NULL || r->http_protocol.len > 0U)) {
        const u_char *end = ngx_strlchr(r->request_line.data,
            r->request_line.data + r->request_line.len, ' ');
        if (end != NULL && end > r->request_line.data) {
            method.data = r->request_line.data;
            method.len = (size_t)(end - method.data);
        }
    }
    return method;
}

/* nginx >= 1.29 has a separate Early Hints output chain. freenginx does
 * not currently expose that chain despite sharing version numbering. */
#if defined(nginx_version) && nginx_version >= 1029000 && !defined(freenginx)
#define NGX_HTTP_MODSECURITY_EARLY_HINTS 1
#else
#define NGX_HTTP_MODSECURITY_EARLY_HINTS 0
#endif
#define NGX_HTTP_MODSECURITY_EARLY_HINTS_DROP 0
#define NGX_HTTP_MODSECURITY_EARLY_HINTS_PASS 1

typedef struct ngx_http_modsecurity_conf_s ngx_http_modsecurity_conf_t;

typedef struct {
    ngx_http_request_t *r;
    /* Retain the allocation/policy owner and its pool-valid cleanup metadata
     * across location changes, even after NGINX clears r->pool. */
    struct {
        ngx_pool_t *pool;
        const ngx_http_modsecurity_conf_t *conf;
        const char *cleanup_method;
        const char *cleanup_uri;
    } lifetime;
    /* Captured destination and status pair jointly identify the one original
     * block response that may traverse a configured internal error page. */
    struct {
        ngx_str_t target;
        ngx_int_t status;
        ngx_int_t response_status;
    } error_page;
    Transaction *modsec_transaction;
    msconnector_transaction_contract contract;
    unsigned contract_initialized:1;
    ModSecurityIntervention *delayed_intervention;

#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
    /*
     * Should be filled with the headers that were sent to ModSecurity.
     *
     * The idea is to compare this set of headers with the headers that were
     * sent to the client. This check was placed because we don't have control
     * over other modules, thus, we may partially inspect the headers.
     *
     */
    ngx_array_t *sanity_headers_out;
#endif

    unsigned waiting_more_body:1;
    unsigned request_body_read_failed:1;
    unsigned body_requested:1;
    /* Native core body-filter buffers are borrowed only during each callback.
     * When this owner starts the read, feed each core-decoded buffer once. */
    unsigned request_body_ingress:1;
    unsigned processed:1;
    unsigned logged:1;
    /* Native audit-log completion is distinct from the one-attempt marker.
     * Re-entry must preserve a failed result without invoking the engine twice. */
    unsigned native_logging_failed:1;
    unsigned request_policy_superseded:1;
    unsigned intervention_triggered:1;
    /* Set only after the redirect helper installs a connector-owned Location.
     * A pre-existing upstream Location must not be mistaken for a ModSecurity
     * response replacement when a status-only intervention is finalized. */
    unsigned intervention_redirect_location_installed:1;
    /* A pre-commit Phase-3 redirect replaced the prepared upstream response.
     * The body filter must drain, rather than forward or inspect, its old
     * response chain.  This is deliberately separate from Phase-4 state. */
    unsigned response_replaced:1;
    unsigned request_body_processed:1;
    /* Resume an asynchronously read body in the phase that started it. */
    unsigned access_fallback:1;
    /* Request failures retain their first host result and one event attempt.
     * These are separate from successful P2 and the native audit-log state. */
    unsigned request_error_event_attempted:1;
    ngx_int_t request_error_status;
    unsigned phase4_headers_checked:1;
    /* A terminal P3 processing error must remain terminal if NGINX invokes
     * the header filter again; intervention_triggered alone intentionally
     * passes through on reinvocation. */
    unsigned response_headers_processing_failed:1;
    unsigned response_headers_seen:1;
    unsigned response_headers_forwarded:1;
    unsigned no_response_body:1;
    unsigned response_body_encoded:1;
    unsigned replacement_page_pending:1;
    /* Headers are delayed while at most
     * MSCONNECTOR_RESPONSE_HOLD_LIMIT body bytes are held back, so that a
     * Phase-4 decision can still change the status. */
    unsigned response_headers_pending:1;
    unsigned phase4_precommit_active:1;
    unsigned response_body_seen:1;
    unsigned response_body_truncated:1;
    unsigned response_committed:1;
    unsigned phase4_processed:1;
    /* Permit only the synchronous core-generated terminal error response,
     * never a later retry of the failed upstream chain. "Started" records
     * an emission attempt, not proof of bytes received by a client. */
    unsigned phase4_terminal_error_started:1;
    unsigned phase4_terminal_error_emitting:1;
    unsigned phase4_intervention:1;
    unsigned phase4_strict_abort:1;
    unsigned common_response_validated:1;
    /* Set only around synchronous libmodsecurity request processing calls so
     * its native log callback can emit bounded non-disruptive rule metadata
     * with the actual host phase. */
    unsigned native_event_phase_active:1;
    /* Exact P2 SecRequestBodyLimitAction Reject marker.  It is distinct from
     * ordinary rule-ID-bearing denies and permits the canonical rule-ID-free
     * native BODY_LIMIT status reporting only at this native boundary. */
    unsigned native_request_body_limit_rejection:1;
    unsigned request_intervention_pending:1;
    ModSecurityIntervention pending_request_intervention;
    unsigned native_response_body_limit_rejection:1;
    unsigned native_response_body_eos:1;
    unsigned native_response_body_append_active:1;
    unsigned replacement_body_terminal_sent:1;
    /* Response body delivery: the calls into the engine, and the private copy
     * of the body bytes held back before the headers. */
    struct {
        uint64_t response_body_append_calls;
        ngx_chain_t *held_response;
        ngx_chain_t *held_response_tail;
        size_t held_response_bytes;
    };
    /* Native P2 evidence for the optional completion event. bytes_retained
     * is the actual Engine prefix length, not an inferred configured body
     * limit. This Engine's ProcessPartial overflow branch returns zero from
     * append; Reject returns one and is identified by its separately
     * collected intervention. */
    struct {
        uint64_t append_calls;
        size_t bytes_retained;
        unsigned zero_append:1;
    } request_body_evidence;
    /* Bounded inspection accounting has one lifetime and no payload ownership.
     * Keep the established member names and order for the native helpers. */
    struct {
        size_t request_body_bytes_seen;
        uint64_t response_body_bytes_seen;
        uint64_t response_body_bytes_inspected;
        size_t request_header_count;
        size_t request_header_bytes;
        size_t response_header_count;
        size_t response_header_bytes;
    };
    /* A file-only response buffer cannot be passed directly to
     * libModSecurity. The body filter allocates this fixed-size scratch
     * buffer once per request and reuses it for bounded file reads; it never
     * retains a response payload in the Common transaction or event path.
     * Both reusable file-read buffers belong to this request. */
    struct {
        u_char *phase4_file_scratch;
        u_char *request_file_scratch;
    } scratch_buffers;
    ngx_str_t event_transaction_id;
    enum msconnector_phase native_event_phase;
    /* Keep only the bounded rule identifier needed for a metadata-only
     * Phase-4 event.  Do not retain the full libmodsecurity intervention
     * message in the request pool. */
    char last_intervention_rule_id[MSCONNECTOR_MAX_RULE_ID_LENGTH + 1U];
    ngx_int_t last_intervention_status;
} ngx_http_modsecurity_ctx_t;

/* Keep the native NGINX-to-libmodsecurity header boundary bounded by the
 * same Common limits even when NGINX's list contains attacker-controlled or
 * module-generated entries. */
static ngx_inline ngx_int_t
ngx_http_modsecurity_validate_header(ngx_http_modsecurity_ctx_t *ctx,
    const u_char *name, size_t name_len, const u_char *value, size_t value_len,
    ngx_flag_t response)
{
    size_t current_bytes;

    if (ctx == NULL || ctx->modsec_transaction == NULL ||
        name == NULL || value == NULL || name_len == 0U ||
        name_len > MSCONNECTOR_MAX_HEADER_NAME_LENGTH ||
        value_len > MSCONNECTOR_MAX_HEADER_VALUE_LENGTH ||
        name_len > MSCONNECTOR_MAX_TOTAL_HEADER_BYTES - value_len) {
        return NGX_ERROR;
    }

    current_bytes = name_len + value_len;
    if ((response ? ctx->response_header_count : ctx->request_header_count) >=
            MSCONNECTOR_MAX_HEADER_COUNT ||
        (response ? ctx->response_header_bytes : ctx->request_header_bytes) >
            MSCONNECTOR_MAX_TOTAL_HEADER_BYTES - current_bytes) {
        return NGX_ERROR;
    }

    if (response) {
        ctx->response_header_count++;
        ctx->response_header_bytes += current_bytes;
    } else {
        ctx->request_header_count++;
        ctx->request_header_bytes += current_bytes;
    }

    return NGX_OK;
}

static ngx_inline ngx_int_t
ngx_http_modsecurity_add_n_request_header(ngx_http_modsecurity_ctx_t *ctx,
    const u_char *name, size_t name_len, const u_char *value, size_t value_len)
{
    if (ngx_http_modsecurity_validate_header(ctx, name, name_len, value,
            value_len, 0) != NGX_OK) {
        return NGX_ERROR;
    }

    return msc_add_n_request_header(ctx->modsec_transaction, name, name_len,
        value, value_len) == 1 ? 1 : NGX_ERROR;
}

static ngx_inline ngx_int_t
ngx_http_modsecurity_add_n_response_header(ngx_http_modsecurity_ctx_t *ctx,
    const u_char *name, size_t name_len, const u_char *value, size_t value_len)
{
    if (ngx_http_modsecurity_validate_header(ctx, name, name_len, value,
            value_len, 1) != NGX_OK) {
        return NGX_ERROR;
    }

    return msc_add_n_response_header(ctx->modsec_transaction, name, name_len,
        value, value_len) == 1 ? 1 : NGX_ERROR;
}

typedef enum {
    MSCONNECTOR_NGINX_INTERVENTION_FAILURE,
    MSCONNECTOR_NGINX_INTERVENTION_BYPASS,
    MSCONNECTOR_NGINX_INTERVENTION_ALLOW,
    MSCONNECTOR_NGINX_INTERVENTION_ACTIVE
} msconnector_nginx_intervention_disposition;

/* Classify libmodsecurity's common intervention result.  Callers retain
 * their phase-specific status and filter-chain actions. */
static ngx_inline msconnector_nginx_intervention_disposition
ngx_http_modsecurity_intervention_disposition(int ret, ngx_flag_t error_page)
{
    if (ret < 0) {
        return MSCONNECTOR_NGINX_INTERVENTION_FAILURE;
    }
    /* Error-page routing does not change the engine decision.  In
     * particular, a P1 allow must continue to P2 rather than bypass it.
     * Keep the parameter for the existing phase-specific callers. */
    (void)error_page;
    if (ret > 0) {
        return MSCONNECTOR_NGINX_INTERVENTION_ACTIVE;
    }
    return MSCONNECTOR_NGINX_INTERVENTION_ALLOW;
}


typedef struct {
    void                      *pool;
    ModSecurity               *modsec;
    ngx_uint_t                 rules_inline;
    ngx_uint_t                 rules_file;
    ngx_uint_t                 rules_remote;
} ngx_http_modsecurity_main_conf_t;


static ngx_inline msconnector_rule_load_stats
ngx_http_modsecurity_rule_load_stats(const ngx_http_modsecurity_main_conf_t *mmcf)
{
    msconnector_rule_load_stats stats;

    msconnector_rule_load_stats_init(&stats);
    msconnector_rule_load_stats_add_inline(&stats,
                                           (unsigned) mmcf->rules_inline);
    msconnector_rule_load_stats_add_file(&stats,
                                         (unsigned) mmcf->rules_file);
    msconnector_rule_load_stats_add_remote(&stats,
                                           (unsigned) mmcf->rules_remote);

    return stats;
}


struct ngx_http_modsecurity_conf_s {
    void                      *pool;
    /* RulesSet or Rules */
    void                      *rules_set;
    /* Equal inherited policies share this identity even though native
     * RulesSet instances are separately merged for each location. */
    const void                *rules_identity;
    unsigned                   rules_configured:1;

    ngx_flag_t                 enable;
    ngx_flag_t                 use_error_log;
    ngx_uint_t                 early_hints;
#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
    ngx_flag_t                 sanity_checks_enabled;
#endif

    msconnector_config        common_config;

    /* NGINX-owned transitional fields: retained for ngx_conf merge/runtime glue and
     * synchronized into common_config for connector-neutral semantics. */
    ngx_http_complex_value_t  *transaction_id;
    ngx_uint_t                 phase4_mode;
    ngx_flag_t                 phase4_streaming_only;
    /* NGX-specific post-return budget, in milliseconds; zero disables it. */
    ngx_uint_t                 engine_call_budget_ms;
    ngx_open_file_t           *phase4_log_file;
    ngx_str_t                  phase4_log_path;
};


typedef ngx_int_t (*ngx_http_modsecurity_resolv_header_pt)(ngx_http_request_t *r, ngx_str_t name, off_t offset);

typedef struct {
    ngx_str_t name;
    ngx_uint_t offset;
    ngx_http_modsecurity_resolv_header_pt resolver;
} ngx_http_modsecurity_header_out_t;


extern ngx_module_t ngx_http_modsecurity_module;

/* ngx_http_modsecurity_module.c */
int ngx_http_modsecurity_process_intervention (Transaction *transaction, ngx_http_request_t *r, ngx_int_t early_log);
ngx_int_t ngx_http_modsecurity_capture_request_body_intervention(ngx_http_request_t *r);
ngx_http_modsecurity_ctx_t *ngx_http_modsecurity_create_ctx(ngx_http_request_t *r);
ngx_http_modsecurity_ctx_t *ngx_http_modsecurity_get_module_ctx(ngx_http_request_t *r);
ngx_int_t ngx_http_modsecurity_prepare_location(ngx_http_request_t *r,
    const ngx_http_modsecurity_conf_t *mcf);
char *ngx_str_to_char(ngx_str_t a, ngx_pool_t *p);
int ngx_http_modsecurity_contract_begin(ngx_http_modsecurity_ctx_t *ctx,
    enum msconnector_phase phase);
int ngx_http_modsecurity_contract_complete(ngx_http_modsecurity_ctx_t *ctx,
    enum msconnector_phase phase);
ngx_int_t ngx_http_modsecurity_log_technical_failure(ngx_http_request_t *r,
    const ngx_http_modsecurity_ctx_t *ctx, enum msconnector_phase phase,
    msconnector_transaction_error_class cause, ngx_int_t http_status);

typedef ngx_http_modsecurity_engine_call_budget
    ngx_http_modsecurity_engine_call_measurement;
ngx_int_t ngx_http_modsecurity_engine_call_begin(ngx_http_request_t *r,
    enum msconnector_phase phase,
    ngx_http_modsecurity_engine_call_measurement *measurement);
ngx_int_t ngx_http_modsecurity_engine_call_finish(ngx_http_request_t *r,
    enum msconnector_phase phase,
    ngx_http_modsecurity_engine_call_measurement *measurement,
    int native_result);

typedef struct {
    const char *method;
    const char *uri;
    const char *content_type;
} ngx_http_modsecurity_event_request_metadata_t;

/* Event records retain bounded request metadata only.  Keep the established
 * empty-string fallback for absent, empty, NULL, or allocation-failure NGINX
 * values. */
static ngx_inline ngx_http_modsecurity_event_request_metadata_t
ngx_http_modsecurity_event_request_metadata(ngx_http_request_t *r)
{
    ngx_http_modsecurity_event_request_metadata_t metadata = {
        "", "", ""
    };
    const char *value;

    if (r == NULL) {
        return metadata;
    }

    if (r->method_name.len > 0U) {
        value = ngx_str_to_char(r->method_name, r->pool);
        if (value != (char *)-1 && value != NULL) {
            metadata.method = value;
        } else if (r->connection != NULL) {
            ngx_log_error(NGX_LOG_WARN, r->connection->log, 0,
                "modsecurity optional event method metadata allocation failed");
        }
    }
    if (r->unparsed_uri.len > 0U) {
        value = ngx_str_to_char(r->unparsed_uri, r->pool);
        if (value != (char *)-1 && value != NULL) {
            metadata.uri = value;
        } else if (r->connection != NULL) {
            ngx_log_error(NGX_LOG_WARN, r->connection->log, 0,
                "modsecurity optional event uri metadata allocation failed");
        }
    }
    if (r->headers_in.content_type != NULL &&
        r->headers_in.content_type->value.len > 0U) {
        value = ngx_str_to_char(r->headers_in.content_type->value, r->pool);
        if (value != (char *)-1 && value != NULL) {
            metadata.content_type = value;
        } else if (r->connection != NULL) {
            ngx_log_error(NGX_LOG_WARN, r->connection->log, 0,
                "modsecurity optional event content_type metadata allocation failed");
        }
    }

    return metadata;
}

/* Trusted process configuration only; these tokens never come from headers.
 * Administrators must explicitly preserve both variables for NGINX workers. */
static ngx_inline int
ngx_http_modsecurity_event_token_valid(const char *value)
{
    unsigned char c;

    if (value == NULL) {
        return 0;
    }
    for (size_t length = 0; length <= 128U; ++length) {
        c = (unsigned char)value[length];
        if (c == 0) {
            return length > 0U;
        }
        if (!((c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') ||
              (c >= '0' && c <= '9') || c == '_' || c == '.' ||
              c == ':' || c == '-')) {
            return 0;
        }
    }
    return 0;
}

static ngx_inline int
ngx_http_modsecurity_apply_event_provenance(const ngx_http_request_t *r,
    msconnector_event *event, char *connection_id, size_t capacity)
{
    const char *run_id = getenv("MSCONNECTOR_NGINX_EVENT_RUN_ID");
    const char *case_id = getenv("MSCONNECTOR_NGINX_EVENT_TRANSPORT_CASE_ID");
    int length;

    if (run_id == NULL && case_id == NULL) {
        return 1;
    }
    if (!ngx_http_modsecurity_event_token_valid(run_id) ||
        !ngx_http_modsecurity_event_token_valid(case_id) ||
        r == NULL || r->connection == NULL) {
        return 0;
    }
    length = snprintf(connection_id, capacity, "nginx-%llu",
        (unsigned long long)r->connection->number);
    if (length < 0 || (size_t)length >= capacity) {
        return 0;
    }
    event->meta.run_id = run_id;
    event->meta.transport_case_id = case_id;
    event->protocol.connection_id = connection_id;
    event->protocol.connection_reused = r->connection->requests > 1;
    return 1;
}

/* Callers retain their source-specific guards and event construction.  This
 * helper only owns the common bounded JSONL serialization and warning-only
 * write tail used by request metadata events. */
static ngx_inline int
ngx_http_modsecurity_write_event_jsonl(
    ngx_http_request_t *r, const ngx_http_modsecurity_conf_t *mcf,
    const msconnector_event *event,
    const char *serialization_failure_message,
    const char *write_failure_message)
{
    char line[4096];
    char uri[MSCONNECTOR_EVENT_URI_SAFE_BUFFER_SIZE];
    char connection_id[32];
    msconnector_event projected;
    int json_truncated = 0;
    size_t line_length;
    ssize_t written;

    if (!ngx_http_modsecurity_bounded_event_uri(event, &projected, uri, sizeof(uri)) ||
        !ngx_http_modsecurity_apply_event_provenance(r, &projected,
            connection_id, sizeof(connection_id)) ||
        !msconnector_event_write_jsonl_line(&projected, line, sizeof(line),
        &json_truncated)) {
        ngx_log_error(NGX_LOG_WARN, r->connection->log, 0,
            "%s%s", serialization_failure_message,
            json_truncated ? " (truncated)" : "");
        return 0;
    }

    line_length = ngx_strlen(line);
    written = ngx_write_fd(mcf->phase4_log_file->fd, (u_char *)line,
        line_length);
    if (written < 0 || (size_t)written != line_length) {
        ngx_log_error(NGX_LOG_WARN, r->connection->log,
            written < 0 ? ngx_errno : 0, "%s", write_failure_message);
        return 0;
    }

    return 1;
}

/* Diagnose Phase 3/4 serialization and write failures without mutating the
 * transaction. Each caller owns whether its event is enforcement-relevant or
 * optional; late Safe rule events and native-call observations are optional. */
static ngx_inline ngx_int_t
ngx_http_modsecurity_write_phase_event_jsonl(
    ngx_http_request_t *r, const ngx_http_modsecurity_conf_t *mcf,
    const msconnector_event *event, const char *phase)
{
    char line[4096];
    char uri[MSCONNECTOR_EVENT_URI_SAFE_BUFFER_SIZE];
    char connection_id[32];
    msconnector_event projected;
    int json_truncated = 0;
    size_t line_length;
    ssize_t written;

    if (!ngx_http_modsecurity_bounded_event_uri(event, &projected, uri, sizeof(uri)) ||
        !ngx_http_modsecurity_apply_event_provenance(r, &projected,
            connection_id, sizeof(connection_id)) ||
        !msconnector_event_write_jsonl_line(&projected, line, sizeof(line),
        &json_truncated)) {
        ngx_log_error(NGX_LOG_WARN, r->connection->log, 0,
            "modsecurity %s common event serialization failed%s", phase,
            json_truncated ? " (truncated)" : "");
        return NGX_ERROR;
    }

    line_length = ngx_strlen(line);
    written = ngx_write_fd(mcf->phase4_log_file->fd, (u_char *)line,
        line_length);
    if (written < 0) {
        ngx_log_error(NGX_LOG_WARN, r->connection->log, ngx_errno,
            "modsecurity %s log write failed", phase);
        return NGX_ERROR;
    }
    if ((size_t)written != line_length) {
        ngx_log_error(NGX_LOG_WARN, r->connection->log, 0,
            "modsecurity %s log short write: %z of %uz bytes", phase,
            written, line_length);
        return NGX_ERROR;
    }

    return NGX_OK;
}

#if !(NGX_PCRE) || (NGX_PCRE2)
/* With no legacy PCRE allocator override the saved pool is never restored or
 * mutated. PCRE1 below retains the mutable pool required by ngx_palloc(). */
typedef const ngx_pool_t *ngx_http_modsecurity_pcre_pool_snapshot_t;
#define ngx_http_modsecurity_pcre_malloc_init(x) NULL
#define ngx_http_modsecurity_pcre_malloc_done(x) (void)x
#else
typedef ngx_pool_t *ngx_http_modsecurity_pcre_pool_snapshot_t;
ngx_pool_t *ngx_http_modsecurity_pcre_malloc_init(ngx_pool_t *pool);
void ngx_http_modsecurity_pcre_malloc_done(ngx_pool_t *old_pool);
#endif

/* ngx_http_modsecurity_body_filter.c */
ngx_int_t ngx_http_modsecurity_body_filter_init(void);
ngx_int_t ngx_http_modsecurity_body_filter(ngx_http_request_t *r, ngx_chain_t *in);

/* ngx_http_modsecurity_header_filter.c */
ngx_int_t ngx_http_modsecurity_header_filter_init(void);
ngx_int_t ngx_http_modsecurity_header_filter(ngx_http_request_t *r);
ngx_int_t ngx_http_modsecurity_send_redirect(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, ngx_int_t status);
ngx_int_t ngx_http_modsecurity_release_response_headers(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx);
#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
int ngx_http_modsecurity_store_ctx_header(ngx_http_request_t *r, const ngx_str_t *name, const ngx_str_t *value);
#endif

/* ngx_http_modsecurity_log.c */
void ngx_http_modsecurity_log(void *log, const void* data);
void ngx_http_modsecurity_log_rule_match_event(ngx_http_request_t *r,
    enum msconnector_phase phase, const char *rule_id);
ngx_int_t ngx_http_modsecurity_log_handler(ngx_http_request_t *r);
ngx_int_t ngx_http_modsecurity_log_context(ngx_http_modsecurity_ctx_t *ctx);
ngx_int_t ngx_http_modsecurity_log_request_contexts(ngx_http_request_t *r);

/* ngx_http_modsecurity_access.c */
ngx_int_t ngx_http_modsecurity_access_handler(ngx_http_request_t *r);
#if defined(nginx_version) && nginx_version >= 1013004
ngx_int_t ngx_http_modsecurity_precontent_handler(ngx_http_request_t *r);
#endif
ngx_int_t ngx_http_modsecurity_request_body_filter_init(void);

#endif /* _NGX_HTTP_MODSECURITY_COMMON_H_INCLUDED_ */
