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
#include <inttypes.h>
#include <stdio.h>
#include <string.h>

#ifndef MODSECURITY_DDEBUG
#define MODSECURITY_DDEBUG 0
#endif
#include "ddebug.h"

#include "ngx_http_modsecurity_common.h"
#include "ngx_http_modsecurity_mapper.h"
#include "msconnector/event.h"
#include "msconnector/event_jsonl.h"
#include "msconnector/late_intervention.h"
#include "msconnector/limits.h"
#include "msconnector/native_result.h"
#include "ngx_http_modsecurity_phase4_error.h"
#include "ngx_http_modsecurity_phase4_observation.h"

static ngx_http_output_body_filter_pt ngx_http_next_body_filter;

/* File-only nginx buffers need bounded materialization before the native
 * libModSecurity append API can inspect them. The fixed-size scratch buffer
 * is reused per request; it is not a cumulative response-inspection limit. */
#define NGX_HTTP_MODSECURITY_PHASE4_FILE_READ_CHUNK 32768U

/* Allocation step for held bytes of a response of unknown length. */
#define NGX_HTTP_MODSECURITY_HOLD_BLOCK 8192U

static ngx_int_t
ngx_http_modsecurity_contract_record_response_commit(
    ngx_http_modsecurity_ctx_t *ctx, const ngx_http_request_t *r)
{
    if (ctx == NULL || r == NULL || !ctx->contract_initialized || !r->header_sent) {
        return NGX_OK;
    }
    return msconnector_transaction_contract_set_response_committed(&ctx->contract, 1) ==
        MSCONNECTOR_TRANSACTION_TRANSITION_OK ? NGX_OK : NGX_ERROR;
}
static ngx_int_t ngx_http_modsecurity_phase4_log_event(ngx_http_request_t *r, const ngx_http_modsecurity_conf_t *mcf, const char *wanted, const char *actual, const char *reason);
static ngx_int_t ngx_http_modsecurity_phase4_log_failure(ngx_http_request_t *r, const ngx_http_modsecurity_conf_t *mcf, ngx_http_modsecurity_ctx_t *ctx);
static ngx_int_t ngx_http_modsecurity_phase4_handle_intervention(ngx_http_request_t *r, const ngx_http_modsecurity_conf_t *mcf);
static ngx_int_t ngx_http_modsecurity_phase4_fail_control(
    ngx_http_request_t *r, const ngx_http_modsecurity_conf_t *mcf,
    ngx_http_modsecurity_ctx_t *ctx, msconnector_transaction_error_class cause);
static ngx_int_t ngx_http_modsecurity_validate_response_mapper_once(ngx_http_request_t *r, ngx_http_modsecurity_ctx_t *ctx);
static ngx_int_t ngx_http_modsecurity_account_response_body(
    ngx_http_modsecurity_ctx_t *ctx, const ngx_http_modsecurity_conf_t *mcf,
    size_t len, size_t *allowed);
static ngx_int_t ngx_http_modsecurity_append_response_body_chunk(
    ngx_http_modsecurity_ctx_t *ctx, const u_char *data, size_t bytes);
static ngx_int_t ngx_http_modsecurity_phase4_log_native_completion(
    ngx_http_request_t *r, const ngx_http_modsecurity_conf_t *mcf,
    ngx_http_modsecurity_ctx_t *ctx, int native_result);
static ngx_int_t ngx_http_modsecurity_append_accounted_response_body(ngx_http_modsecurity_ctx_t *ctx, const ngx_http_modsecurity_conf_t *mcf, const u_char *data, size_t len);
static ngx_int_t ngx_http_modsecurity_append_file_response_body(
    ngx_http_request_t *r, ngx_http_modsecurity_ctx_t *ctx,
    const ngx_http_modsecurity_conf_t *mcf, const ngx_buf_t *buffer);
static ngx_int_t ngx_http_modsecurity_append_response_body_buffer(
    ngx_http_request_t *r, ngx_http_modsecurity_ctx_t *ctx,
    const ngx_http_modsecurity_conf_t *mcf, const ngx_buf_t *buffer);
static ngx_int_t ngx_http_modsecurity_prepare_response_body_filter(
    ngx_http_request_t *r, const ngx_chain_t *in,
    ngx_http_modsecurity_ctx_t **context);
static ngx_int_t ngx_http_modsecurity_append_response_chain_buffer(
    ngx_http_request_t *r, ngx_http_modsecurity_ctx_t *ctx,
    const ngx_http_modsecurity_conf_t *mcf, const ngx_chain_t *chain);
static ngx_int_t ngx_http_modsecurity_forward_response_body_prefix(
    ngx_http_request_t *r, ngx_chain_t *segment_start,
    ngx_chain_t *segment_previous, ngx_chain_t *chain,
    ngx_chain_t **terminal_input);
static ngx_int_t ngx_http_modsecurity_finalize_terminal_response_body(
    ngx_http_request_t *r, ngx_http_modsecurity_ctx_t *ctx,
    const ngx_http_modsecurity_conf_t *mcf, ngx_chain_t *in,
    ngx_uint_t *forwarded, ngx_uint_t *processed);
static ngx_int_t ngx_http_modsecurity_process_response_body_chain(
    ngx_http_request_t *r, ngx_chain_t *in,
    ngx_http_modsecurity_ctx_t *ctx);
static ngx_int_t ngx_http_modsecurity_discard_replaced_response_body(
    ngx_http_request_t *r, ngx_http_modsecurity_ctx_t *ctx, ngx_chain_t *in);
static ngx_int_t ngx_http_modsecurity_process_final_response_body(
    ngx_http_request_t *r, ngx_http_modsecurity_ctx_t *ctx,
    const ngx_http_modsecurity_conf_t *mcf, ngx_chain_t *in,
    ngx_uint_t *forwarded);
static const char *ngx_http_modsecurity_phase4_actual_action(msconnector_late_intervention_action action, const char *requested_action);
static int ngx_http_modsecurity_phase4_original_status(const ngx_http_request_t *r);
static const char *ngx_http_modsecurity_phase4_message_id(const char *actual);
static int ngx_http_modsecurity_phase4_visible_status(const char *actual,
    int intervention_status, int original_status);
static const char *ngx_http_modsecurity_phase4_transport_result(const char *actual);
static int ngx_http_modsecurity_phase4_response_started(const ngx_http_request_t *r,
    const ngx_http_modsecurity_ctx_t *ctx);
static void ngx_http_modsecurity_phase4_copy_content_type(const ngx_http_request_t *r,
    char *content_type, size_t content_type_size);
static void ngx_http_modsecurity_phase4_copy_intervention_identifier(
    const ngx_http_modsecurity_ctx_t *ctx, char *rule_id, size_t rule_id_size);
#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
static ngx_int_t ngx_http_modsecurity_run_response_header_sanity_checks(
    ngx_http_request_t *r, ngx_http_modsecurity_ctx_t *ctx);
static ngx_int_t ngx_http_modsecurity_response_sanity_next_header(
    ngx_list_part_t **part, ngx_table_elt_t **data, ngx_uint_t *index,
    ngx_table_elt_t **header);
static ngx_int_t ngx_http_modsecurity_response_sanity_header_is_inspected(
    ngx_http_modsecurity_ctx_t *ctx, const ngx_table_elt_t *header);
#endif

/* XXX: check behaviour on few body filters installed */
ngx_int_t
ngx_http_modsecurity_body_filter_init(void)
{
    ngx_http_next_body_filter = ngx_http_top_body_filter;
    ngx_http_top_body_filter = ngx_http_modsecurity_body_filter;

    return NGX_OK;
}

static ngx_int_t
ngx_http_modsecurity_validate_response_mapper_once(ngx_http_request_t *r, ngx_http_modsecurity_ctx_t *ctx)
{
    if (ctx->common_response_validated) {
        return NGX_OK;
    }

    ngx_http_modsecurity_validate_response_mapper(ctx, r,
        NGX_HTTP_MODSECURITY_RESPONSE_MAPPER_DIAGNOSTIC_BODY);
    ctx->common_response_validated = 1;

    return NGX_OK;
}

static ngx_int_t
ngx_http_modsecurity_account_response_body(
    ngx_http_modsecurity_ctx_t *ctx, const ngx_http_modsecurity_conf_t *mcf,
    size_t len, size_t *allowed)
{
    if (allowed == NULL) {
        return NGX_ERROR;
    }
    *allowed = 0U;
    if (ctx == NULL || mcf == NULL) {
        return NGX_ERROR;
    }
    if (ctx->response_body_bytes_inspected > ctx->response_body_bytes_seen) {
        (void)msconnector_transaction_contract_fail(&ctx->contract,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, 0U);
        return NGX_ERROR;
    }
    if (len > 0U) {
        ctx->response_body_seen = 1;
    }
    ctx->response_body_bytes_seen = msconnector_transaction_counter_add(
        ctx->response_body_bytes_seen, len);
    *allowed = len;
    return NGX_OK;
}

static ngx_int_t
ngx_http_modsecurity_phase4_observation_event(ngx_http_request_t *r,
    const ngx_http_modsecurity_ctx_t *ctx, msconnector_event *event,
    char *content_type, size_t content_type_size)
{
    ngx_http_modsecurity_event_request_metadata_t metadata;

    if (r == NULL || ctx == NULL || event == NULL) {
        return NGX_ERROR;
    }
    metadata = ngx_http_modsecurity_event_request_metadata(r);
    ngx_http_modsecurity_phase4_copy_content_type(r, content_type,
        content_type_size);
    msconnector_event_init(event);
    event->meta.connector = "nginx";
    event->meta.integration_mode = "native-nginx-http-module";
    event->meta.transaction_id = ctx->event_transaction_id.len > 0U
        ? (const char *)ctx->event_transaction_id.data : "";
    event->decision.phase = MSCONNECTOR_PHASE_RESPONSE_BODY;
    event->decision.status = MSCONNECTOR_STATUS_OK;
    event->decision.action = "allow";
    event->decision.requested_action = "allow";
    event->decision.actual_action = "allow";
    event->request.method = metadata.method;
    event->request.uri = metadata.uri;
    event->body.content_type = content_type;
    event->body.bytes_seen = ctx->response_body_bytes_seen;
    event->body.bytes_inspected = ctx->response_body_bytes_inspected;
    event->flags.body_truncated = ctx->response_body_truncated;
    event->flags.headers_sent = r->header_sent ? 1 : 0;
    event->flags.response_committed = event->flags.headers_sent;
    event->flags.response_started = event->flags.headers_sent;
    event->flags.body_started = ctx->response_body_seen;
    return NGX_OK;
}

static ngx_int_t
ngx_http_modsecurity_phase4_log_native_append(ngx_http_request_t *r,
    const ngx_http_modsecurity_ctx_t *ctx, int native_result, size_t bytes,
    size_t retained)
{
    const ngx_http_modsecurity_conf_t *mcf;
    msconnector_event event;
    char reason[256];
    char content_type[256];
    int length;

    mcf = ngx_http_get_module_loc_conf(r, ngx_http_modsecurity_module);
    if (mcf == NULL) return NGX_ERROR;
    if (mcf->phase4_log_file == NULL ||
        mcf->phase4_log_file->fd == NGX_INVALID_FILE) return NGX_OK;
    if (ngx_http_modsecurity_phase4_observation_event(r, ctx, &event,
            content_type, sizeof(content_type)) != NGX_OK) return NGX_ERROR;
    length = snprintf(reason, sizeof(reason),
        "native_return=%d;append_size=%zu;append_index=%" PRIu64
        ";engine_retained_bytes=%zu",
        native_result, bytes, ctx->response_body_append_calls, retained);
    if (length < 0 || (size_t)length >= sizeof(reason)) return NGX_ERROR;
    event.meta.event = "phase4_append";
    event.meta.message_id = "MSCONN_PHASE4_APPEND";
    event.meta.message = "Native response body append returned.";
    event.decision.reason = reason;
    /* Native-call observations are optional. The writer diagnoses failures;
     * their result must not poison the transaction before its intervention
     * is collected, nor impose an extra response-delivery requirement. */
    return ngx_http_modsecurity_write_phase_event_jsonl(r, mcf, &event, "phase4");
}

static ngx_int_t
ngx_http_modsecurity_phase4_log_native_completion(ngx_http_request_t *r,
    const ngx_http_modsecurity_conf_t *mcf, ngx_http_modsecurity_ctx_t *ctx,
    int native_result)
{
    msconnector_event event;
    char reason[128];
    char content_type[256];
    size_t retained = msc_get_response_body_length(ctx->modsec_transaction);
    const ngx_http_modsecurity_phase4_counters counters = {
        retained, ctx->response_body_bytes_seen,
        ctx->response_body_bytes_inspected, ctx->response_body_append_calls
    };

    if (ctx->response_body_encoded) {
        /* Encoded bodies are deliberately not passed to the Engine. Do not
         * emit a normal phase4_completion event claiming body inspection. */
        if (retained != 0U || ctx->response_body_bytes_inspected != 0U ||
            ctx->response_body_append_calls != 0U ||
            native_result != 1 || ctx->contract.last_completed_phase !=
                MSCONNECTOR_PHASE_RESPONSE_BODY) {
            (void)msconnector_transaction_contract_fail(&ctx->contract,
                MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE, 0U);
            return NGX_ERROR;
        }
        return NGX_OK;
    }

    /* The native getter and completed contract are processing evidence,
     * independent of optional JSONL observability. Never swallow an invalid
     * retained length or impossible supplied/seen/phase relation. */
    if (!ngx_http_modsecurity_phase4_counters_valid(native_result,
            &ctx->contract, &counters)) {
        (void)msconnector_transaction_contract_fail(&ctx->contract,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE, 0U);
        return NGX_ERROR;
    }
    ctx->response_body_truncated = ctx->response_body_truncated ||
        retained < ctx->response_body_bytes_inspected;
    if (mcf == NULL) return NGX_ERROR;
    if (mcf->phase4_log_file == NULL ||
        mcf->phase4_log_file->fd == NGX_INVALID_FILE) return NGX_OK;
    if (ngx_http_modsecurity_phase4_observation_event(r, ctx, &event,
            content_type, sizeof(content_type)) != NGX_OK) {
        ngx_log_error(NGX_LOG_WARN, r->connection->log, 0,
            "modsecurity optional phase4 completion metadata failed");
        return NGX_OK;
    }
    event.meta.message_id = "MSCONN_PHASE4_COMPLETE";
    if (!ngx_http_modsecurity_phase4_observation(&event, reason, sizeof(reason),
            native_result, &ctx->contract, &counters, content_type)) {
        ngx_log_error(NGX_LOG_WARN, r->connection->log, 0,
            "modsecurity optional phase4 completion formatting failed");
        return NGX_OK;
    }
    event.flags.body_truncated = ctx->response_body_truncated;
    /* Only this optional event sink result is ignored; all native/state
     * validation above has already succeeded. The writer diagnoses errors. */
    (void)ngx_http_modsecurity_write_phase_event_jsonl(r, mcf, &event, "phase4");
    return NGX_OK;
}

static ngx_int_t
ngx_http_modsecurity_append_response_body_chunk(
    ngx_http_modsecurity_ctx_t *ctx, const u_char *data, size_t bytes)
{
    int native_result;
    int intervention_result;
    size_t retained;

    if (ctx == NULL || ctx->modsec_transaction == NULL || ctx->r == NULL) {
        return NGX_ERROR;
    }
    if (bytes == 0U) {
        return NGX_OK;
    }
    if (data == NULL) {
        (void)msconnector_transaction_contract_fail(&ctx->contract,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, 0U);
        return NGX_ERROR;
    }
    if (ctx->contract.active_phase != MSCONNECTOR_PHASE_RESPONSE_BODY &&
        ngx_http_modsecurity_contract_begin(ctx,
            MSCONNECTOR_PHASE_RESPONSE_BODY) != NGX_OK) {
        return NGX_ERROR;
    }
    if (msconnector_transaction_contract_record_body(&ctx->contract, 1,
            bytes) != MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        return NGX_ERROR;
    }
    ctx->native_event_phase = MSCONNECTOR_PHASE_RESPONSE_BODY;
    ctx->native_event_phase_active = 1;
    native_result = msc_append_response_body(ctx->modsec_transaction, data, bytes);
    ctx->native_event_phase_active = 0;
    if (!msconnector_native_body_append_can_continue(native_result)) {
        (void)msconnector_transaction_contract_fail(&ctx->contract,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE, 0U);
        return NGX_ERROR;
    }
    ctx->response_body_bytes_inspected = msconnector_transaction_counter_add(
        ctx->response_body_bytes_inspected, bytes);
    ctx->response_body_append_calls = msconnector_transaction_counter_add(
        ctx->response_body_append_calls, 1U);
    retained = msc_get_response_body_length(ctx->modsec_transaction);
    if (retained > ctx->response_body_bytes_inspected) {
        (void)msconnector_transaction_contract_fail(&ctx->contract,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE, 0U);
        return NGX_ERROR;
    }
    ctx->response_body_truncated = ctx->response_body_truncated ||
        retained < ctx->response_body_bytes_inspected;
    if (ngx_http_modsecurity_phase4_log_native_append(ctx->r, ctx,
            native_result, bytes, retained) != NGX_OK) {
        ngx_log_error(NGX_LOG_WARN, ctx->r->connection->log, 0,
            "modsecurity optional phase4 append event could not be written");
    }
    /* Reject can return native success with a pending, rule-free limit
     * intervention. Collect it before any next body filter sees this chunk. */
    ctx->native_response_body_append_active = 1;
    intervention_result = ngx_http_modsecurity_process_intervention(
        ctx->modsec_transaction, ctx->r, 0);
    ctx->native_response_body_append_active = 0;
    if (intervention_result != 0) return NGX_ERROR;
    return NGX_OK;
}

static ngx_int_t
ngx_http_modsecurity_append_accounted_response_body(ngx_http_modsecurity_ctx_t *ctx,
    const ngx_http_modsecurity_conf_t *mcf, const u_char *data, size_t len)
{
    size_t allowed;

    if (ngx_http_modsecurity_account_response_body(ctx, mcf, len,
            &allowed) != NGX_OK) {
        return NGX_ERROR;
    }
    return ngx_http_modsecurity_append_response_body_chunk(ctx, data, allowed);
}

static ngx_int_t
ngx_http_modsecurity_append_file_response_body(
    ngx_http_request_t *r, ngx_http_modsecurity_ctx_t *ctx,
    const ngx_http_modsecurity_conf_t *mcf, const ngx_buf_t *buffer)
{
    uintmax_t file_length;
    uintmax_t remaining;
    size_t chunk;
    off_t file_offset;
    ssize_t read_count;

    if (buffer == NULL || buffer->file_pos < 0 ||
        buffer->file_last < buffer->file_pos) {
        (void)msconnector_transaction_contract_fail(&ctx->contract,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, 0U);
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: invalid file-backed response body metadata");
        return NGX_ERROR;
    }
    file_length = (uintmax_t)buffer->file_last -
        (uintmax_t)buffer->file_pos;
    /* A file range is off_t-sized and need not fit one size_t. Only each
     * bounded scratch read is converted; never impose a whole-file host-size
     * boundary on a streamed response. */
    if (file_length == 0U) {
        return NGX_OK;
    }
    if (buffer->file == NULL) {
        (void)msconnector_transaction_contract_fail(&ctx->contract,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, 0U);
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: missing file-backed response body source");
        return NGX_ERROR;
    }
    if (ctx->scratch_buffers.phase4_file_scratch == NULL) {
        ctx->scratch_buffers.phase4_file_scratch = ngx_pnalloc(r->pool,
            NGX_HTTP_MODSECURITY_PHASE4_FILE_READ_CHUNK);
        if (ctx->scratch_buffers.phase4_file_scratch == NULL) {
            (void)msconnector_transaction_contract_fail(&ctx->contract,
                MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, 0U);
            ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
                "ModSecurity: cannot allocate file-backed response body scratch");
            return NGX_ERROR;
        }
    }

    file_offset = buffer->file_pos;
    remaining = file_length;
    while (remaining > 0U) {
        chunk = remaining > NGX_HTTP_MODSECURITY_PHASE4_FILE_READ_CHUNK
            ? NGX_HTTP_MODSECURITY_PHASE4_FILE_READ_CHUNK : (size_t)remaining;
        read_count = ngx_read_file(buffer->file, ctx->scratch_buffers.phase4_file_scratch,
            chunk, file_offset);
        if (read_count < 0 || (size_t)read_count != chunk) {
            (void)msconnector_transaction_contract_fail(&ctx->contract,
                MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, 0U);
            ngx_log_error(NGX_LOG_ERR, r->connection->log,
                read_count < 0 ? ngx_errno : 0,
                "ModSecurity: file-backed response body read is short or failed");
            return NGX_ERROR;
        }
        if (ngx_http_modsecurity_append_accounted_response_body(ctx, mcf,
                ctx->scratch_buffers.phase4_file_scratch, chunk) != NGX_OK) {
            return NGX_ERROR;
        }
        file_offset += (off_t)chunk;
        remaining -= chunk;
    }
    return NGX_OK;
}

static ngx_int_t
ngx_http_modsecurity_append_response_body_buffer(
    ngx_http_request_t *r, ngx_http_modsecurity_ctx_t *ctx,
    const ngx_http_modsecurity_conf_t *mcf, const ngx_buf_t *buffer)
{
    if (buffer == NULL) {
        return NGX_ERROR;
    }
    if (ctx->response_body_encoded) {
        uintmax_t bytes = 0;
        if (ngx_buf_in_memory(buffer)) {
            if (buffer->pos == NULL || buffer->last == NULL ||
                (uintptr_t)buffer->last < (uintptr_t)buffer->pos) {
                return NGX_ERROR;
            }
            bytes = (uintmax_t)((uintptr_t)buffer->last - (uintptr_t)buffer->pos);
        } else if (buffer->in_file) {
            if (buffer->file_pos < 0 || buffer->file_last < buffer->file_pos ||
                (buffer->file_last > buffer->file_pos && buffer->file == NULL)) {
                return NGX_ERROR;
            }
            bytes = (uintmax_t)buffer->file_last - (uintmax_t)buffer->file_pos;
        }
        if (bytes > SIZE_MAX) {
            return NGX_ERROR;
        }
        ctx->response_body_bytes_seen = msconnector_transaction_counter_add(
            ctx->response_body_bytes_seen, (size_t)bytes);
        if (bytes > 0) {
            ctx->response_body_seen = 1;
            ctx->response_body_truncated = 1;
        }
        return NGX_OK;
    }
    if (ngx_buf_in_memory(buffer)) {
        uintmax_t span;

        if (buffer->pos == NULL || buffer->last == NULL ||
            (uintptr_t)buffer->last < (uintptr_t)buffer->pos) {
            (void)msconnector_transaction_contract_fail(&ctx->contract,
                MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, 0U);
            return NGX_ERROR;
        }
        span = (uintmax_t)((uintptr_t)buffer->last - (uintptr_t)buffer->pos);
        if (span > SIZE_MAX) {
            (void)msconnector_transaction_contract_fail(&ctx->contract,
                MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, 0U);
            return NGX_ERROR;
        }
        return ngx_http_modsecurity_append_accounted_response_body(ctx, mcf,
            buffer->pos, (size_t)span);
    }
    if (buffer->in_file) {
        return ngx_http_modsecurity_append_file_response_body(r, ctx, mcf,
            buffer);
    }
    return NGX_OK;
}

static ngx_int_t
ngx_http_modsecurity_discard_replaced_response_body(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, ngx_chain_t *in)
{
    ngx_chain_t *out = NULL;
    ngx_chain_t **tail = &out;

    for (ngx_chain_t *chain = in; chain != NULL; chain = chain->next) {
        ngx_buf_t *source = chain->buf;
        ngx_chain_t *control;

        if (source == NULL) {
            return NGX_ERROR;
        }
        /* Consume the producer-owned data, including file-backed and shadow
         * buffers, so its normal recycling/ownership path can make progress.
         * Never turn its original data link into a downstream empty buffer. */
        if (ngx_buf_in_memory(source)) {
            source->pos = source->last;
        }
        if (source->in_file) {
            source->file_pos = source->file_last;
        }
        if (ctx->replacement_page_pending ||
            ctx->replacement_body_terminal_sent ||
            !(source->flush || source->sync || source->last_buf ||
              source->last_in_chain)) {
            continue;
        }
        control = ngx_alloc_chain_link(r->pool);
        if (control == NULL) {
            return NGX_ERROR;
        }
        control->buf = ngx_calloc_buf(r->pool);
        if (control->buf == NULL) {
            return NGX_ERROR;
        }
        control->next = NULL;
        control->buf->flush = source->flush;
        control->buf->sync = source->sync || source->last_in_chain;
        control->buf->last_buf = source->last_buf && r == r->main;
        control->buf->last_in_chain = source->last_in_chain;
        *tail = control;
        tail = &control->next;
        if (control->buf->last_buf ||
            (r != r->main && control->buf->last_in_chain)) {
            /* Downstream may retain the control chain on NGX_AGAIN. Claim
             * delivery before calling it so re-entry cannot duplicate EOS. */
            ctx->replacement_body_terminal_sent = 1;
        }
    }
    /* Consuming a data-only callback creates no downstream output. NGINX's
     * writer rejects a manufactured empty callback when nothing is pending.
     * Existing filter/connection buffering still needs a NULL drain. The
     * same no-pending rule applies to NULL callbacks in this replacement-only
     * path; ordinary body-filter callbacks keep their original dispatch. */
    if (out == NULL && !r->buffered && !r->connection->buffered) {
        return NGX_OK;
    }
    return ngx_http_next_body_filter(r, out);
}

/* Technical control failures are terminal in every mode. The error state is
 * sealed before logging or calling NGINX, so re-entry cannot become a bypass.
 * Preserve an earlier specific cause rather than replacing it with a default. */
static ngx_int_t
ngx_http_modsecurity_phase4_fail_control(ngx_http_request_t *r,
    const ngx_http_modsecurity_conf_t *mcf, ngx_http_modsecurity_ctx_t *ctx,
    msconnector_transaction_error_class cause)
{
    int status;

    if (ctx->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        (void)msconnector_transaction_contract_fail(&ctx->contract, cause, 0U);
    }
    ctx->phase4_processed = 1;
    ctx->intervention_triggered = 1;
    if (ctx->native_response_body_limit_rejection) {
        status = NGX_HTTP_FORBIDDEN;
    } else if (ctx->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_ENGINE_TIMEOUT) {
        status = NGX_HTTP_GATEWAY_TIME_OUT;
    } else {
        status = ctx->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT
            ? NGX_HTTP_REQUEST_ENTITY_TOO_LARGE : NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    if (r->header_sent) {
        r->connection->error = 1;
    }
    (void)ngx_http_modsecurity_phase4_log_failure(r, mcf, ctx);
    if (r->header_sent) {
        return NGX_ERROR;
    }
    return ngx_http_modsecurity_phase4_send_terminal_error(r, ctx, status);
}

static ngx_int_t
ngx_http_modsecurity_process_final_response_body(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, const ngx_http_modsecurity_conf_t *mcf,
    ngx_chain_t *in, ngx_uint_t *forwarded)
{
    ngx_http_modsecurity_pcre_pool_snapshot_t old_pool;
    ngx_http_modsecurity_engine_call_measurement measurement;
    int ret;

    *forwarded = 0;
    old_pool = ngx_http_modsecurity_pcre_malloc_init(r->pool);
    if (ctx->contract.active_phase != MSCONNECTOR_PHASE_RESPONSE_BODY &&
        ngx_http_modsecurity_contract_begin(ctx,
            MSCONNECTOR_PHASE_RESPONSE_BODY) != NGX_OK) {
        ngx_http_modsecurity_pcre_malloc_done(old_pool);
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: invalid canonical P4 transition");
        return ngx_http_modsecurity_phase4_fail_control(r, mcf, ctx,
            MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE);
    }
    if (ngx_http_modsecurity_engine_call_begin(r,
            MSCONNECTOR_PHASE_RESPONSE_BODY, &measurement) != NGX_OK) {
        ngx_http_modsecurity_pcre_malloc_done(old_pool);
        return ngx_http_modsecurity_phase4_fail_control(r, mcf, ctx,
            MSCONNECTOR_TRANSACTION_ERROR_ENGINE_TIMEOUT);
    }
    ctx->native_event_phase = MSCONNECTOR_PHASE_RESPONSE_BODY;
    ctx->native_event_phase_active = 1;
    ret = msc_process_response_body(ctx->modsec_transaction);
    ctx->native_event_phase_active = 0;
    ctx->native_response_body_eos = msconnector_native_phase_succeeded(ret);
    if (ngx_http_modsecurity_engine_call_finish(r,
            MSCONNECTOR_PHASE_RESPONSE_BODY, &measurement, ret) != NGX_OK) {
        ngx_http_modsecurity_pcre_malloc_done(old_pool);
        return ngx_http_modsecurity_phase4_fail_control(r, mcf, ctx,
            MSCONNECTOR_TRANSACTION_ERROR_ENGINE_TIMEOUT);
    }
    if (!msconnector_native_phase_succeeded(ret)) {
        ngx_http_modsecurity_pcre_malloc_done(old_pool);
        (void)msconnector_transaction_contract_fail(&ctx->contract,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE, 0U);
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: response body phase processing failed");
        ctx->phase4_processed = 1;
        ctx->intervention_triggered = 1;
        if (r->header_sent) {
            r->connection->error = 1;
        }
        (void)ngx_http_modsecurity_phase4_log_failure(r, mcf, ctx);
        if (r->header_sent) {
            return NGX_ERROR;
        }
        return ngx_http_modsecurity_phase4_send_terminal_error(r, ctx,
            NGX_HTTP_INTERNAL_SERVER_ERROR);
    }
    if (ngx_http_modsecurity_contract_complete(ctx,
            MSCONNECTOR_PHASE_RESPONSE_BODY) != NGX_OK) {
        ngx_http_modsecurity_pcre_malloc_done(old_pool);
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: invalid canonical P4 completion");
        return ngx_http_modsecurity_phase4_fail_control(r, mcf, ctx,
            MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE);
    }
    ngx_http_modsecurity_pcre_malloc_done(old_pool);

    if (ngx_http_modsecurity_phase4_log_native_completion(r, mcf, ctx, ret)
            != NGX_OK) {
        return ngx_http_modsecurity_phase4_fail_control(r, mcf, ctx,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR);
    }

    ret = ngx_http_modsecurity_process_intervention(ctx->modsec_transaction, r,
        0);
    if (ret < 0) {
        /* Off cannot change a committed response; the native path cuts it
         * off as a technical failure. The own Phase-4 log still names the
         * rule that caused it before the failure is recorded. */
        if (mcf != NULL && mcf->phase4_mode == MSCONNECTOR_PHASE4_MODE_OFF &&
                r->header_sent && ctx->last_intervention_rule_id[0] != '\0' &&
                !ctx->phase4_intervention) {
            ctx->phase4_intervention = 1;
            (void) ngx_http_modsecurity_phase4_log_event(r, mcf,
                ctx->last_intervention_status >= 300 &&
                    ctx->last_intervention_status < 400 ? "redirect" : "deny",
                msconnector_late_intervention_action_name(
                    MSCONNECTOR_LATE_INTERVENTION_ABORT_CONNECTION),
                "response_committed_off");
        }
        return ngx_http_modsecurity_phase4_fail_control(r, mcf, ctx,
            MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE);
    }
    if (ret == 0) {
        return NGX_OK;
    }
    if (mcf != NULL && mcf->phase4_mode == MSCONNECTOR_PHASE4_MODE_OFF) {
        /* Off keeps the native dispatch of a response that is not
         * committed yet. The own Phase-4 log still records the decision
         * once, like Safe and Strict do. */
        if (!ctx->phase4_intervention) {
            const char *wanted = ret >= 300 && ret < 400 ? "redirect" : "deny";

            ctx->phase4_intervention = 1;
            if (ngx_http_modsecurity_phase4_log_event(r, mcf, wanted, wanted,
                    "response_not_committed") != NGX_OK) {
                return ngx_http_modsecurity_phase4_fail_control(r, mcf, ctx,
                    MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR);
            }
        }
        return ret;
    }

    /* Only a successfully collected rule intervention may enter Safe/Strict
     * handling. Technical failures above cannot become successful log-only. */
    ctx->phase4_intervention = 1;
    ctx->response_committed = r->header_sent ? 1 : 0;
    ngx_int_t host_result = ngx_http_modsecurity_phase4_handle_intervention(r, mcf);
    if (host_result == NGX_ERROR && !ctx->phase4_strict_abort) {
        return ngx_http_modsecurity_phase4_fail_control(r, mcf, ctx,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR);
    }
    if (host_result != NGX_OK) {
        return host_result;
    }

    *forwarded = 1;
    return ngx_http_next_body_filter(r, in);
}

#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
static ngx_int_t
ngx_http_modsecurity_response_sanity_next_header(ngx_list_part_t **part,
    ngx_table_elt_t **data, ngx_uint_t *index, ngx_table_elt_t **header)
{
    while (*index >= (*part)->nelts) {
        if ((*part)->next == NULL) {
            return NGX_DECLINED;
        }
        *part = (*part)->next;
        *data = (*part)->elts;
        *index = 0;
    }
    *header = &(*data)[*index];
    (*index)++;
    return NGX_OK;
}

static ngx_int_t
ngx_http_modsecurity_response_sanity_header_is_inspected(
    ngx_http_modsecurity_ctx_t *ctx, const ngx_table_elt_t *header)
{
    ngx_http_modsecurity_header_t *headers;
    ngx_uint_t index;

    headers = ctx->sanity_headers_out->elts;
    for (index = 0; index < ctx->sanity_headers_out->nelts; index++) {
        ngx_str_t *name = &headers[index].name;
        ngx_str_t *value = &headers[index].value;

        if (header->key.len == name->len &&
            ngx_strncmp(header->key.data, name->data, header->key.len) == 0 &&
            header->value.len == value->len &&
            ngx_strncmp(header->value.data, value->data,
                header->value.len) == 0) {
            return NGX_OK;
        }
    }
    return NGX_DECLINED;
}

static ngx_int_t
ngx_http_modsecurity_run_response_header_sanity_checks(
    ngx_http_request_t *r, ngx_http_modsecurity_ctx_t *ctx)
{
    const ngx_http_modsecurity_conf_t *mcf;
    ngx_list_part_t *part = &r->headers_out.headers.part;
    ngx_table_elt_t *data = part->elts;
    ngx_table_elt_t *header;
    ngx_uint_t i = 0;
    int worth_to_fail = 0;

    mcf = ngx_http_get_module_loc_conf(r, ngx_http_modsecurity_module);
    if (mcf == NULL || mcf->sanity_checks_enabled == NGX_CONF_UNSET) {
        return NGX_OK;
    }
#if 0
    dd("dumping stored ctx headers");
    for (i = 0; i < ctx->sanity_headers_out->nelts; i++)
    {
        ngx_http_modsecurity_header_t *vals = ctx->sanity_headers_out->elts;
        ngx_str_t *s2 = &vals[i].name, *s3 = &vals[i].value;
        dd(" dump[%d]: name = '%.*s', value = '%.*s'", (int)i,
            (int)s2->len, (char*)s2->data,
            (int)s3->len, (char*)s3->data);
    }
#endif
    while (ngx_http_modsecurity_response_sanity_next_header(&part, &data,
            &i, &header) == NGX_OK) {
        if (ngx_http_modsecurity_response_sanity_header_is_inspected(ctx,
                header) != NGX_OK) {
            dd("header: `%.*s' with value: `%.*s' was not inspected by ModSecurity",
                (int) header->key.len,
                (const char *) header->key.data,
                (int) header->value.len,
                (const char *) header->value.data);
            worth_to_fail++;
        }
    }
    if (worth_to_fail == 0) {
        return NGX_OK;
    }
    dd("%d header(s) were not inspected by ModSecurity, so exiting", worth_to_fail);
    return ngx_http_filter_finalize_request(r,
        &ngx_http_modsecurity_module, NGX_HTTP_INTERNAL_SERVER_ERROR);
}
#endif

static ngx_int_t
ngx_http_modsecurity_prepare_response_body_filter(ngx_http_request_t *r,
    const ngx_chain_t *in, ngx_http_modsecurity_ctx_t **context)
{
    ngx_http_modsecurity_ctx_t *ctx;
    ngx_int_t error_status;

    if (context == NULL) {
        return NGX_ERROR;
    }
    *context = NULL;
    ctx = ngx_http_modsecurity_get_module_ctx(r);
    dd("body filter, recovering ctx: %p", ctx);
    if (ctx == NULL) {
        return NGX_DECLINED;
    }
    error_status = ngx_http_modsecurity_phase4_error_gate(r, ctx);
    if (error_status != NGX_OK) {
        return error_status;
    }
    if (ctx->response_replaced) {
        /* Include NULL callbacks: the replacement path decides whether any
         * downstream filter/connection buffering actually needs draining. */
        *context = ctx;
        return NGX_DONE;
    }
    if (in == NULL) {
        return NGX_DECLINED;
    }
    if (ctx->intervention_triggered || ctx->phase4_processed) {
        return NGX_DECLINED;
    }
    if (ngx_http_modsecurity_validate_response_mapper_once(r, ctx) != NGX_OK) {
        return NGX_ERROR;
    }
#if defined(MODSECURITY_SANITY_CHECKS) && (MODSECURITY_SANITY_CHECKS)
    if (ngx_http_modsecurity_run_response_header_sanity_checks(r, ctx) != NGX_OK) {
        return NGX_ERROR;
    }
#endif
    *context = ctx;
    return NGX_OK;
}

static ngx_int_t
ngx_http_modsecurity_append_response_chain_buffer(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, const ngx_http_modsecurity_conf_t *mcf,
    const ngx_chain_t *chain)
{
    return ngx_http_modsecurity_append_response_body_buffer(r, ctx, mcf,
        chain->buf);
}

static ngx_int_t
ngx_http_modsecurity_forward_response_body_prefix(ngx_http_request_t *r,
    ngx_chain_t *segment_start, ngx_chain_t *segment_previous,
    ngx_chain_t *chain, ngx_chain_t **terminal_input)
{
    ngx_int_t prefix_ret;

    if (segment_start == chain) {
        return NGX_OK;
    }
    if (segment_previous == NULL) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: invalid response chain prefix state");
        return NGX_ERROR;
    }
    segment_previous->next = NULL;
    prefix_ret = ngx_http_next_body_filter(r, segment_start);
    segment_previous->next = chain;
    /* NGX_AGAIN only says that a slow client has not taken everything yet.
     * NGINX keeps those bytes; the terminal part must still follow them. */
    if (prefix_ret != NGX_OK && prefix_ret != NGX_AGAIN) {
        return prefix_ret;
    }
    *terminal_input = chain;
    return NGX_OK;
}

static ngx_int_t
ngx_http_modsecurity_finalize_terminal_response_body(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, const ngx_http_modsecurity_conf_t *mcf,
    ngx_chain_t *in, ngx_uint_t *forwarded, ngx_uint_t *processed)
{
    *forwarded = 0;
    *processed = 0;
    if (ctx->phase4_processed) {
        return ctx->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE
            ? NGX_OK : NGX_ERROR;
    }
    ctx->phase4_processed = 1;
    ctx->response_committed = r->header_sent ? 1 : 0;
    if (ngx_http_modsecurity_contract_record_response_commit(ctx, r) != NGX_OK) {
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "ModSecurity: canonical response commitment is invalid");
        return ngx_http_modsecurity_phase4_fail_control(r, mcf, ctx,
            MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE);
    }
    *processed = 1;
    return ngx_http_modsecurity_process_final_response_body(r, ctx, mcf, in,
        forwarded);
}

/* A backend response of known length is complete with its last byte. NGINX
 * marks the end only in a later call, after that byte was forwarded. */
static ngx_uint_t
ngx_http_modsecurity_response_length_reached(const ngx_http_request_t *r,
    const ngx_http_modsecurity_ctx_t *ctx)
{
    return r == r->main && r->upstream != NULL &&
        !ctx->response_body_encoded &&
        r->headers_out.content_length_n > 0 &&
        ctx->response_body_bytes_seen ==
            (uint64_t)r->headers_out.content_length_n;
}

static ngx_int_t
ngx_http_modsecurity_process_response_body_chain(ngx_http_request_t *r,
    ngx_chain_t *in, ngx_http_modsecurity_ctx_t *ctx)
{
    ngx_chain_t *segment_start = in;
    ngx_chain_t *segment_previous = NULL;
    const ngx_http_modsecurity_conf_t *mcf;
    int is_request_processed = 0;

    mcf = ngx_http_get_module_loc_conf(r, ngx_http_modsecurity_module);
    for (ngx_chain_t *chain = in; chain != NULL; chain = chain->next)
    {
        ngx_int_t ret;
        ngx_uint_t final_body_forwarded;
        ngx_uint_t terminal_processed;

        ret = ngx_http_modsecurity_append_response_chain_buffer(r, ctx, mcf,
            chain);
        if (ret != NGX_OK) {
            return ngx_http_modsecurity_phase4_fail_control(r, mcf, ctx,
                MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR);
        }
        /* A subrequest's last_in_chain is not the main response EOS. */
        is_request_processed = chain->buf->last_buf ||
            (r != r->main && chain->buf->last_in_chain) ||
            ngx_http_modsecurity_response_length_reached(r, ctx);
        if (!is_request_processed) {
            segment_previous = chain;
            continue;
        }
        if (!ctx->phase4_precommit_active) {
            ret = ngx_http_modsecurity_forward_response_body_prefix(r,
                segment_start, segment_previous, chain, &in);
            if (ret != NGX_OK) {
                return ret;
            }
        }
        ret = ngx_http_modsecurity_finalize_terminal_response_body(r, ctx, mcf,
            in, &final_body_forwarded, &terminal_processed);
        if (ret != NGX_OK || final_body_forwarded) {
            return ret;
        }
        if (!terminal_processed) {
            continue;
        }
        /* msc_process_response_body() finalizes the transaction. A later
         * link in this same chain may carry a flush or transformed buffer;
         * preserve it for NGINX, but never append it again. */
        break;
    }
    if (!is_request_processed)
    {
        dd("buffer was not fully loaded! ctx: %p", ctx);
    }
    if (ctx->response_headers_pending) {
        ngx_int_t header_result = ngx_http_modsecurity_release_response_headers(r,
            ctx);
        if (header_result == NGX_ERROR || header_result > NGX_OK) {
            return header_result;
        }
    }
    return ngx_http_next_body_filter(r, in);
}

/* Return room for up to *length held bytes, behind the bytes held before. */
static ngx_buf_t *
ngx_http_modsecurity_held_response_room(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, size_t *length)
{
    ngx_chain_t *tail = ctx->held_response_tail;
    size_t capacity = NGX_HTTP_MODSECURITY_HOLD_BLOCK;

    if (tail == NULL || tail->buf->last == tail->buf->end) {
        ngx_chain_t *link = ngx_alloc_chain_link(r->pool);

        /* A producer can deliver single bytes; do not allocate for each. */
        if (r->headers_out.content_length_n > 0 && tail == NULL) {
            capacity = (size_t)r->headers_out.content_length_n;
        }
        if (link == NULL) {
            return NULL;
        }
        link->buf = ngx_create_temp_buf(r->pool, capacity);
        if (link->buf == NULL) {
            return NULL;
        }
        link->next = NULL;
        if (tail == NULL) {
            ctx->held_response = link;
        } else {
            tail->next = link;
        }
        ctx->held_response_tail = link;
        tail = link;
    }
    *length = ngx_min(*length, (size_t)(tail->buf->end - tail->buf->last));
    return tail->buf;
}

/* Copy one buffer and consume the original, so that its producer can reuse
 * it while the bytes are held. */
static ngx_int_t
ngx_http_modsecurity_hold_response_buffer(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, ngx_buf_t *source)
{
    size_t remaining = (size_t)ngx_buf_size(source);
    const ngx_uint_t in_memory = ngx_buf_in_memory(source);

    while (remaining > 0U) {
        size_t length = remaining;
        ngx_buf_t *held = ngx_http_modsecurity_held_response_room(r, ctx,
            &length);

        if (held == NULL) {
            return NGX_ERROR;
        }
        if (in_memory) {
            ngx_memcpy(held->last, source->pos, length);
            source->pos += length;
        } else if (source->file == NULL ||
                   ngx_read_file(source->file, held->last, length,
                       source->file_pos) != (ssize_t)length) {
            return NGX_ERROR;
        } else {
            source->file_pos += (off_t)length;
        }
        held->last += length;
        ctx->held_response_bytes += length;
        remaining -= length;
    }
    if (source->in_file) {
        source->file_pos = source->file_last;
    }
    return NGX_OK;
}

/* Collect the response while its headers are pending.
 *
 * NGX_AGAIN: the bytes are held, wait for more.
 * NGX_OK: the response is complete and not larger than the limit.
 * NGX_DECLINED: the response is larger than the limit.
 * NGX_ERROR: a buffer could not be held.
 *
 * After NGX_OK and NGX_DECLINED, *in is the chain to continue with. */
static ngx_int_t
ngx_http_modsecurity_hold_response(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, ngx_chain_t **in)
{
    size_t total = ctx->held_response_bytes;
    ngx_chain_t *chain = NULL;
    ngx_int_t result = NGX_AGAIN;

    for (chain = *in; chain != NULL && result == NGX_AGAIN;
         chain = chain->next) {
        off_t length;

        if (chain->buf == NULL) {
            return NGX_ERROR;
        }
        length = ngx_buf_size(chain->buf);
        if (length < 0) {
            return NGX_ERROR;
        }
        if ((uintmax_t)length > MSCONNECTOR_RESPONSE_HOLD_LIMIT - total) {
            result = NGX_DECLINED;
        } else if (chain->buf->last_buf) {
            result = NGX_OK;
        }
        total += result == NGX_DECLINED ? 0U : (size_t)length;
    }
    if (result != NGX_AGAIN && ctx->held_response_tail == NULL) {
        return result;
    }
    if (result != NGX_DECLINED) {
        ngx_uint_t last = 0;

        for (chain = *in; chain != NULL && !last; chain = chain->next) {
            last = chain->buf->last_buf;
            if (ngx_http_modsecurity_hold_response_buffer(r, ctx,
                    chain->buf) != NGX_OK) {
                return NGX_ERROR;
            }
        }
        if (result == NGX_AGAIN) {
            return NGX_AGAIN;
        }
        ctx->held_response_tail->buf->last_buf = 1;
        ctx->held_response_tail->buf->last_in_chain = 1;
        *in = chain;
    }
    ctx->held_response_tail->next = *in;
    *in = ctx->held_response;
    ctx->held_response = NULL;
    ctx->held_response_tail = NULL;
    return result;
}

/* NGINX reports a backend that failed in the middle of its response with a
 * flush after it has closed the backend connection. */
static ngx_uint_t
ngx_http_modsecurity_upstream_aborted(const ngx_http_request_t *r,
    const ngx_chain_t *in)
{
    return r->upstream != NULL && r->upstream->header_sent &&
        r->upstream->peer.connection == NULL && in->next == NULL &&
        in->buf != NULL && in->buf->flush && !in->buf->last_buf &&
        ngx_buf_special(in->buf);
}

/* Decide what happens to a body call while the headers are pending. NGX_DONE
 * means that the call is finished with *status. */
static ngx_int_t
ngx_http_modsecurity_pending_response(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, ngx_chain_t **in, ngx_int_t *status)
{
    *status = NGX_OK;
    if (*in == NULL) {
        return NGX_DONE;
    }
    if (ngx_http_modsecurity_upstream_aborted(r, *in)) {
        /* The client has seen nothing yet: answer with a complete error
         * instead of a part of the response that Phase 4 never decided. */
        ctx->response_headers_pending = 0;
        ctx->phase4_processed = 1;
        ctx->intervention_triggered = 1;
        *status = ngx_http_modsecurity_phase4_send_terminal_error(r, ctx,
            NGX_HTTP_BAD_GATEWAY);
        return NGX_DONE;
    }
    switch (ngx_http_modsecurity_hold_response(r, ctx, in)) {
    case NGX_AGAIN:
        return NGX_DONE;
    case NGX_OK:
        ctx->phase4_precommit_active = 1;
        return NGX_OK;
    case NGX_DECLINED:
        *status = ngx_http_modsecurity_release_response_headers(r, ctx);
        return *status == NGX_ERROR || *status > NGX_OK ? NGX_DONE : NGX_OK;
    default:
        ctx->response_headers_pending = 0;
        *status = ngx_http_modsecurity_phase4_fail_control(r,
            ngx_http_get_module_loc_conf(r, ngx_http_modsecurity_module),
            ctx, MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR);
        return NGX_DONE;
    }
}

/* Output of a subrequest follows in the middle of the main response, which
 * therefore can no longer be held. */
static ngx_int_t
ngx_http_modsecurity_release_main_response(ngx_http_request_t *r)
{
    ngx_http_modsecurity_ctx_t *ctx;
    ngx_chain_t *held;
    ngx_int_t status;

    ctx = ngx_http_modsecurity_get_module_ctx(r);
    if (ctx == NULL || !ctx->response_headers_pending) {
        return NGX_OK;
    }
    held = ctx->held_response;
    ctx->held_response = NULL;
    ctx->held_response_tail = NULL;
    status = ngx_http_modsecurity_release_response_headers(r, ctx);
    if (status == NGX_ERROR || status > NGX_OK) {
        return NGX_ERROR;
    }
    if (held == NULL) {
        return NGX_OK;
    }
    status = ngx_http_modsecurity_process_response_body_chain(r, held, ctx);
    return status == NGX_ERROR || status > NGX_OK ? NGX_ERROR : NGX_OK;
}

ngx_int_t
ngx_http_modsecurity_body_filter(ngx_http_request_t *r, ngx_chain_t *in)
{
    ngx_http_modsecurity_ctx_t *ctx;
    ngx_int_t status;

    ctx = ngx_http_modsecurity_get_module_ctx(r);
    if (r != r->main && in != NULL &&
        ngx_http_modsecurity_release_main_response(r->main) != NGX_OK) {
        return NGX_ERROR;
    }
    if (ctx != NULL && ctx->response_headers_pending &&
        ngx_http_modsecurity_pending_response(r, ctx, &in, &status)
            == NGX_DONE) {
        return status;
    }
    status = ngx_http_modsecurity_prepare_response_body_filter(r, in, &ctx);
    if (status == NGX_DONE) {
        return ngx_http_modsecurity_discard_replaced_response_body(r, ctx, in);
    }
    if (status == NGX_DECLINED) {
        return ngx_http_next_body_filter(r, in);
    }
    if (status != NGX_OK) {
        return status;
    }
    status = ngx_http_modsecurity_process_response_body_chain(r, in, ctx);
    if (ctx->phase4_precommit_active) {
        ctx->phase4_precommit_active = 0;
        if (status >= NGX_HTTP_SPECIAL_RESPONSE && !r->header_sent) {
            ctx->response_headers_pending = 0;
            if (status < NGX_HTTP_BAD_REQUEST &&
                ctx->intervention_redirect_location_installed &&
                r->headers_out.location != NULL) {
                return ngx_http_modsecurity_send_redirect(r, ctx, status);
            }
            return ngx_http_modsecurity_phase4_send_terminal_error(r, ctx,
                status);
        }
    }
    return status;
}

static ngx_int_t
ngx_http_modsecurity_phase4_handle_intervention(ngx_http_request_t *r, const ngx_http_modsecurity_conf_t *mcf)
{
    ngx_http_modsecurity_ctx_t *ctx = ngx_http_modsecurity_get_module_ctx(r);
    msconnector_late_intervention_policy policy;
    msconnector_late_intervention_action action;
    ngx_int_t log_result;
    const char *actual;
    const char *wanted = "deny";

    if (mcf == NULL) {
        return NGX_ERROR;
    }
    if (ctx != NULL && ctx->contract.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        return ngx_http_modsecurity_phase4_fail_control(r, mcf, ctx,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR);
    }
    if (ctx && ctx->last_intervention_status >= 300 && ctx->last_intervention_status < 400) {
        wanted = "redirect";
    }
    if (ctx && ctx->phase4_headers_checked) {
        return ctx->phase4_strict_abort ? NGX_ERROR : NGX_OK;
    }
    if (ctx) ctx->phase4_headers_checked = 1;
    if (ctx) {
        ctx->phase4_intervention = 1;
        ctx->response_committed = r->header_sent ? 1 : 0;
    }


    msconnector_late_intervention_policy_init(&policy);
    action = msconnector_late_intervention_resolve(&policy,
        r->header_sent ? 1 : 0,
        ngx_http_modsecurity_phase4_response_started(r, ctx),
        mcf->phase4_mode == MSCONNECTOR_PHASE4_MODE_STRICT);
    actual = ngx_http_modsecurity_phase4_actual_action(action, wanted);

    if (action == MSCONNECTOR_LATE_INTERVENTION_DENY_IF_POSSIBLE) {
        log_result = ngx_http_modsecurity_phase4_log_event(r, mcf, wanted, actual,
            "response_not_committed");
        if (log_result != NGX_OK) {
            return log_result;
        }
        return ctx != NULL && ctx->last_intervention_status > 0
            ? ctx->last_intervention_status : NGX_HTTP_FORBIDDEN;
    }
    if (action == MSCONNECTOR_LATE_INTERVENTION_ABORT_CONNECTION) {
        if (ctx) {
            ctx->phase4_strict_abort = 1;
        }
        r->connection->error = 1;
        ngx_log_error(NGX_LOG_ERR, r->connection->log, 0,
            "modsecurity phase4 intervention after response commit, action=abort_connection, uri=\"%V\"", &r->uri);
        log_result = ngx_http_modsecurity_phase4_log_event(r, mcf, wanted, actual,
            "response_committed_strict");
        if (log_result != NGX_OK) {
            return log_result;
        }
        return NGX_ERROR;
    }
    return ngx_http_modsecurity_phase4_log_event(r, mcf, wanted, actual,
        "response_committed_safe");
}

static const char *
ngx_http_modsecurity_phase4_actual_action(msconnector_late_intervention_action action,
    const char *requested_action)
{
    const char *name = msconnector_late_intervention_action_name(action);

    if (ngx_strcmp(name, "deny_if_possible") == 0) {
        return requested_action != NULL &&
            ngx_strcmp(requested_action, "redirect") == 0
            ? "redirect" : "deny";
    }
    return name;
}

static const char *
ngx_http_modsecurity_phase4_mode_name(ngx_uint_t mode)
{
    switch (mode) {
    case MSCONNECTOR_PHASE4_MODE_OFF:
        return "off";
    case MSCONNECTOR_PHASE4_MODE_SAFE:
        return "safe";
    case MSCONNECTOR_PHASE4_MODE_STRICT:
        return "strict";
    default:
        return NULL;
    }
}

static int
ngx_http_modsecurity_phase4_original_status(const ngx_http_request_t *r)
{
    if (r->err_status != 0) {
        return (int)r->err_status;
    }

    if (r->headers_out.status != 0) {
        return (int)r->headers_out.status;
    }

    return NGX_HTTP_OK;
}

static const char *
ngx_http_modsecurity_phase4_message_id(const char *actual)
{
    if (strcmp(actual, "abort_connection") == 0) {
        return MSCONN_EVENT_PHASE4_HARD_ABORT_AFTER_200;
    }

    if (strcmp(actual, "log_only") == 0) {
        return MSCONN_EVENT_PHASE4_LATE_INTERVENTION;
    }

    return MSCONN_EVENT_RESPONSE_BLOCKED;
}

static int
ngx_http_modsecurity_phase4_visible_status(const char *actual,
    int intervention_status, int original_status)
{
    if (strcmp(actual, "deny") == 0 || strcmp(actual, "redirect") == 0) {
        return intervention_status;
    }

    return original_status;
}

static const char *
ngx_http_modsecurity_phase4_transport_result(const char *actual)
{
    if (strcmp(actual, "abort_connection") == 0) {
        return "connection_aborted";
    }

    if (strcmp(actual, "log_only") == 0) {
        return "log_only";
    }

    return "http_status";
}

static int
ngx_http_modsecurity_phase4_response_started(const ngx_http_request_t *r,
    const ngx_http_modsecurity_ctx_t *ctx)
{
    if (r->header_sent) {
        return 1;
    }

    return ctx != NULL && !ctx->phase4_precommit_active &&
        ctx->response_body_seen;
}

static void
ngx_http_modsecurity_phase4_copy_content_type(const ngx_http_request_t *r,
    char *content_type, size_t content_type_size)
{
    size_t content_type_length;

    content_type[0] = '\0';
    if (r->headers_out.content_type.data == NULL ||
        r->headers_out.content_type.len == 0U ||
        r->headers_out.content_type.len >= content_type_size) {
        return;
    }

    content_type_length = r->headers_out.content_type.len;
    ngx_memcpy(content_type, r->headers_out.content_type.data,
        content_type_length);
    content_type[content_type_length] = '\0';
}

static void
ngx_http_modsecurity_phase4_copy_intervention_identifier(
    const ngx_http_modsecurity_ctx_t *ctx,
    char *rule_id, size_t rule_id_size)
{
    size_t length;

    rule_id[0] = '\0';
    if (ctx == NULL || ctx->last_intervention_rule_id[0] == '\0') {
        return;
    }

    length = ngx_strlen(ctx->last_intervention_rule_id);
    if (length >= rule_id_size) {
        length = rule_id_size - 1U;
    }
    ngx_memcpy(rule_id, ctx->last_intervention_rule_id, length);
    rule_id[length] = '\0';
}

static ngx_int_t
ngx_http_modsecurity_phase4_log_event(ngx_http_request_t *r, const ngx_http_modsecurity_conf_t *mcf, const char *wanted, const char *actual, const char *reason)
{
    msconnector_event event;
    char rule_id[MSCONNECTOR_MAX_RULE_ID_LENGTH + 1U];
    char content_type[256];
    int original_status;
    ngx_int_t write_result;
    ngx_http_modsecurity_ctx_t *ctx = ngx_http_modsecurity_get_module_ctx(r);
    ngx_http_modsecurity_event_request_metadata_t request_metadata;

    if (mcf == NULL) {
        return NGX_ERROR;
    }
    if (mcf->phase4_log_file == NULL ||
        mcf->phase4_log_file->fd == NGX_INVALID_FILE) {
        return NGX_OK;
    }

    original_status = ngx_http_modsecurity_phase4_original_status(r);
    ngx_http_modsecurity_phase4_copy_content_type(r, content_type,
        sizeof(content_type));
    ngx_http_modsecurity_phase4_copy_intervention_identifier(ctx, rule_id,
        sizeof(rule_id));
    request_metadata = ngx_http_modsecurity_event_request_metadata(r);

    msconnector_event_init(&event);
    event.meta.message_id = ngx_http_modsecurity_phase4_message_id(actual);
    event.meta.level = msconnector_event_default_level(event.meta.message_id);
    event.meta.message = msconnector_event_default_message(event.meta.message_id);
    event.meta.event = "phase4_intervention";
    event.meta.connector = "nginx";
    event.meta.integration_mode = "native-nginx-http-module";
    event.meta.transaction_id = ctx != NULL && ctx->event_transaction_id.len > 0U
        ? (const char *) ctx->event_transaction_id.data : "";
    event.decision.phase = MSCONNECTOR_PHASE_RESPONSE_BODY;
    event.decision.status = MSCONNECTOR_STATUS_BLOCKED;
    event.decision.action = actual;
    event.decision.requested_action = wanted;
    event.decision.actual_action = actual;
    event.decision.rule_id = rule_id;
    event.decision.reason = reason;
    event.http.http_status = ctx != NULL && ctx->last_intervention_status > 0
        ? (int)ctx->last_intervention_status : NGX_HTTP_FORBIDDEN;
    event.http.original_http_status = original_status;
    event.http.visible_http_status = ngx_http_modsecurity_phase4_visible_status(
        actual, event.http.http_status, original_status);
    event.http.transport_result =
        ngx_http_modsecurity_phase4_transport_result(actual);
    /* The serializer owns query redaction and its matching integrity view.
     * Supply only the existing pool-owned, NUL-terminated request metadata. */
    event.request.method = request_metadata.method;
    event.request.uri = request_metadata.uri;
    event.flags.late_intervention = ctx != NULL && ctx->response_committed;
    if (event.flags.late_intervention) {
        event.flags.late_intervention_mode =
            ngx_http_modsecurity_phase4_mode_name(mcf->phase4_mode);
    }
    event.body.content_type = content_type;
    event.body.bytes_seen = ctx != NULL ? ctx->response_body_bytes_seen : 0U;
    event.body.bytes_inspected = ctx != NULL
        ? ctx->response_body_bytes_inspected : 0U;
    event.flags.response_started =
        ngx_http_modsecurity_phase4_response_started(r, ctx);
    event.flags.response_committed = ctx != NULL && ctx->response_committed;
    event.flags.headers_sent = r->header_sent ? 1 : 0;
    event.flags.body_started = ctx != NULL && ctx->response_body_seen;
    /* The Phase-4 event is emitted from the last_buf/last_in_chain finish
     * path, so this marks engine EOS delivery only. */
    event.flags.eos_seen = ctx != NULL && ctx->native_response_body_eos;
    event.flags.body_truncated = ctx != NULL && ctx->response_body_truncated;
    event.flags.connection_aborted = ctx != NULL && ctx->phase4_strict_abort;

    write_result = ngx_http_modsecurity_write_phase_event_jsonl(r, mcf, &event,
        "phase4");
    /* This is solely the optional event for an already classified late
     * Safe rule intervention. A failed sink/serializer must not turn that
     * decision into a processing error or abort a committed response. */
    if (mcf->phase4_mode == MSCONNECTOR_PHASE4_MODE_SAFE &&
        r->header_sent && ctx != NULL &&
        ctx->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE &&
        ngx_strcmp(actual, "log_only") == 0) {
        return NGX_OK;
    }
    return ngx_http_modsecurity_phase4_event_write_result(r, ctx, write_result);
}

static ngx_int_t
ngx_http_modsecurity_phase4_log_failure(ngx_http_request_t *r,
    const ngx_http_modsecurity_conf_t *mcf, ngx_http_modsecurity_ctx_t *ctx)
{
    msconnector_event event;
    ngx_http_modsecurity_event_request_metadata_t metadata;
    int body_limit;
    int engine_timeout;

    if (r == NULL || mcf == NULL || ctx == NULL) {
        return NGX_ERROR;
    }
    if (ctx->phase4_headers_checked) {
        return NGX_OK;
    }
    ctx->phase4_headers_checked = 1;
    if (mcf->phase4_log_file == NULL ||
        mcf->phase4_log_file->fd == NGX_INVALID_FILE) {
        return NGX_OK;
    }
    body_limit = ctx->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT;
    engine_timeout = ctx->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_ENGINE_TIMEOUT;
    metadata = ngx_http_modsecurity_event_request_metadata(r);
    msconnector_event_init(&event);
    event.meta.message_id = MSCONN_EVENT_CONNECTOR_ERROR;
    if (body_limit) {
        event.meta.message_id = MSCONN_EVENT_BODY_LIMIT;
    } else if (engine_timeout) {
        event.meta.message_id = MSCONN_EVENT_ENGINE_TIMEOUT;
    } else if (ctx->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE) {
        event.meta.message_id = MSCONN_EVENT_INVALID_ENGINE_RESPONSE;
    }
    event.meta.level = msconnector_event_default_level(event.meta.message_id);
    event.meta.message = msconnector_event_default_message(event.meta.message_id);
    event.meta.event = "connector_error";
    event.meta.connector = "nginx";
    event.meta.integration_mode = "native-nginx-http-module";
    event.meta.transaction_id = ctx->event_transaction_id.len > 0U
        ? (const char *)ctx->event_transaction_id.data : "";
    event.decision.phase = MSCONNECTOR_PHASE_RESPONSE_BODY;
    event.decision.status = body_limit ? MSCONNECTOR_STATUS_BLOCKED : MSCONNECTOR_STATUS_ERROR;
    event.decision.requested_action = body_limit ? "deny" : "error";
    event.decision.action = r->header_sent ? "abort_connection" : "error";
    event.decision.actual_action = r->header_sent ? "abort_connection" : "";
    if (body_limit) {
        event.http.http_status = NGX_HTTP_REQUEST_ENTITY_TOO_LARGE;
    } else {
        event.http.http_status = engine_timeout ? NGX_HTTP_GATEWAY_TIME_OUT
            : NGX_HTTP_INTERNAL_SERVER_ERROR;
    }
    if (ctx->native_response_body_limit_rejection) {
        event.decision.action = "deny";
        event.decision.requested_action = "deny";
        event.decision.actual_action = r->header_sent ? "abort_connection" : "deny";
        event.http.http_status = NGX_HTTP_FORBIDDEN;
        event.body.limit_outcome = "reject";
    }
    event.http.original_http_status = ngx_http_modsecurity_phase4_original_status(r);
    event.http.visible_http_status = r->header_sent ? event.http.original_http_status : 0;
    event.http.transport_result = r->header_sent ? "connection_aborted" : "not_observable";
    event.request.method = metadata.method;
    event.request.uri = metadata.uri;
    event.body.bytes_seen = ctx->response_body_bytes_seen;
    event.body.bytes_inspected = ctx->response_body_bytes_inspected;
    event.flags.headers_sent = r->header_sent ? 1 : 0;
    event.flags.response_committed = event.flags.headers_sent;
    event.flags.response_started = event.flags.headers_sent;
    event.flags.connection_aborted = r->header_sent && r->connection->error;
    event.flags.body_truncated = ctx->response_body_truncated;
    /* Actual native EOS can precede a post-return budget rejection; never
     * describe that rejected Common completion as successful phase4 EOS. */
    event.flags.eos_seen = ctx->native_response_body_eos;
    event.flags.timeout_stage = engine_timeout ? "response_body" : NULL;
    return ngx_http_modsecurity_write_phase_event_jsonl(r, mcf, &event, "phase4");
}
