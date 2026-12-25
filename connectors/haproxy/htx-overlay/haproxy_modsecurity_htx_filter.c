/* SPDX-License-Identifier: Apache-2.0 */
/*
 * HAProxy HTX ModSecurity streaming filter selected by version-contract.json.
 *
 * This file is deliberately kept outside the upstream HAProxy tree.  The
 * companion build-overlay.sh copies it into a version-pinned worktree
 * and links it with the repository-owned ModSecurity binding.
 *
 * No mode owns a separate buffer. http_payload walks only the current HTX
 * DATA slices and passes borrowed pointers directly to the matching binding
 * call; no bytes, chains, or HTX blocks are retained in this module.
 *
 * Request bodies are forward-first and Phase 2 is finalized at http_end.
 * Opt-in buffered request mode checks host-buffered EOM and evaluates P2
 * at the request-header boundary before that boundary is released.
 *
 * A response of up to MSCONNECTOR_RESPONSE_HOLD_LIMIT body bytes waits in
 * HAProxy's channel buffer at the response-header boundary until it is
 * complete, so Phase 4 can still change its status. A larger or deliberately
 * streamed response is forwarded while it is inspected, and its Phase 4 is
 * finalized at http_end.
 *
 * A Phase-4 intervention discovered after response commitment is resolved
 * through the Common late-intervention policy. Strict discards queued HTX
 * response data and aborts the affected frontend stream; bytes already handed
 * to the transport cannot be recalled. Wire behavior requires host validation.
 */

#include <errno.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <haproxy/api.h>
#include <haproxy/channel-t.h>
#include <haproxy/channel.h>
#include <haproxy/clock.h>
#include <haproxy/connection.h>
#include <haproxy/errors.h>
#include <haproxy/fd.h>
#include <haproxy/filters.h>
#include <haproxy/global.h>
#include <haproxy/http_ana.h>
#include <haproxy/http_ana-t.h>
#include <haproxy/proxy.h>
#include <haproxy/http.h>
#include <haproxy/http_htx.h>
#include <haproxy/htx.h>
#include <haproxy/init.h>
#include <haproxy/sc_strm.h>
#include <haproxy/stconn.h>
#include <haproxy/stream.h>
#include <haproxy/sample.h>
#include <haproxy/vars.h>
#include <haproxy/tools.h>

#include "haproxy_modsecurity_binding.h"
#include "response_companion_client.h"
#include "msconnector/block_statuses.h"
#include <pthread.h>
#include <stdio.h>
#include <unistd.h>
#include "msconnector/event_jsonl.h"
#include "msconnector/event_protocol.h"
#include "msconnector/config.h"
#include "msconnector/config_parser.h"
#include "msconnector/decision_action.h"
#include "msconnector/late_intervention.h"
#include "msconnector/limits.h"
#include "msconnector/response_hold.h"

#define HAPROXY_MODSECURITY_HTX_MAX_HEADERS MSCONNECTOR_MAX_HEADER_COUNT
#define HAPROXY_MODSECURITY_HTX_MAX_HEADER_NAME_BYTES \
    MSCONNECTOR_MAX_HEADER_NAME_LENGTH
#define HAPROXY_MODSECURITY_HTX_MAX_HEADER_VALUE_BYTES \
    MSCONNECTOR_MAX_HEADER_VALUE_LENGTH
#define HAPROXY_MODSECURITY_HTX_MAX_TOTAL_HEADER_BYTES \
    MSCONNECTOR_MAX_TOTAL_HEADER_BYTES
#define HAPROXY_MODSECURITY_HTX_MAX_METHOD_BYTES 32U
#define HAPROXY_MODSECURITY_HTX_MAX_URI_BYTES 8192U
#define HAPROXY_MODSECURITY_HTX_MAX_PROTOCOL_BYTES 32U
#define HAPROXY_MODSECURITY_HTX_RESPONSE_HANDLE_LENGTH 64U
/* A held response shares the channel buffer with its own headers. */
#define HAPROXY_MODSECURITY_HTX_HOLD_BUFSIZE \
    (MSCONNECTOR_RESPONSE_HOLD_LIMIT + 16384U)

const char *haproxy_modsecurity_htx_filter_id = "modsecurity-htx streaming filter";

struct haproxy_modsecurity_htx_filter_config {
    char *rules_file;
    char *events_path;
    FILE *events_file;
    pthread_mutex_t events_lock;
    int events_lock_initialized;
    int require_complete_request;
    msconnector_error events_error;
    char *response_companion_socket;
    uint64_t response_companion_timeout_ms;
    uid_t response_companion_uid;
    gid_t response_companion_gid;
    int response_companion_uid_set;
    int response_companion_gid_set;
    haproxy_modsecurity_engine *engine;
    msconnector_config common_config;
};

struct haproxy_modsecurity_htx_owned_headers {
    haproxy_modsecurity_header *items;
    char **names;
    char **values;
    unsigned int count;
};

struct haproxy_modsecurity_htx_filter_context {
    struct haproxy_modsecurity_htx_filter_config *config;
    haproxy_modsecurity_transaction *transaction;
    struct {
        char transaction_id[128];
        int disabled;
        int fail_closed;
        int host_failure_applied;
        int error_emitted;
        haproxy_modsecurity_decision error;
    } lifecycle;
    struct {
        struct haproxy_modsecurity_htx_owned_headers headers;
        char *method;
        char *uri;
        char http_version[4];
        int headers_seen;
        int finished;
        uint64_t payload_bytes_seen;
    } request;
    struct {
        int headers_seen;
        int holding;
        int original_status;
        int headers_committed;
        int body_started;
        int finished;
        uint64_t payload_bytes_seen;
        char handle[HAPROXY_MODSECURITY_HTX_RESPONSE_HANDLE_LENGTH + 1U];
        int handle_present;
    } response;
    struct {
        msconnector_response_companion_client client;
        int mode;
        int terminal;
        int terminal_result;
    } companion;
};

typedef int (*haproxy_modsecurity_htx_append_body_chunk)(
    haproxy_modsecurity_transaction *transaction,
    const unsigned char *body,
    unsigned int body_len,
    haproxy_modsecurity_decision *decision);

static size_t haproxy_modsecurity_htx_bounded_text_size(
    const char *value, size_t maximum)
{
    size_t size = 0U;

    if (value == NULL) {
        return 0U;
    }
    while (size <= maximum && value[size] != '\0') {
        ++size;
    }
    return size;
}

static char *haproxy_modsecurity_htx_dup_ist(const struct ist value, size_t limit)
{
    char *copy;

    if (value.len > limit || value.len > SIZE_MAX - 1U) {
        return NULL;
    }
    copy = calloc(value.len + 1U, 1U);
    if (!copy) {
        return NULL;
    }
    if (value.len != 0U) {
        memcpy(copy, value.ptr, value.len);
    }
    return copy;
}

static void haproxy_modsecurity_htx_owned_headers_free(
    struct haproxy_modsecurity_htx_owned_headers *headers)
{
    if (!headers) {
        return;
    }
    for (unsigned int i = 0; i < headers->count; ++i) {
        free(headers->names[i]);
        free(headers->values[i]);
    }
    free(headers->items);
    free(headers->names);
    free(headers->values);
    headers->items = NULL;
    headers->names = NULL;
    headers->values = NULL;
    headers->count = 0U;
}

static void haproxy_modsecurity_htx_request_snapshot_free(
    struct haproxy_modsecurity_htx_filter_context *ctx)
{
    if (!ctx) {
        return;
    }
    haproxy_modsecurity_htx_owned_headers_free(&ctx->request.headers);
    free(ctx->request.method);
    free(ctx->request.uri);
    ctx->request.method = NULL;
    ctx->request.uri = NULL;
    /* http_version stays: Phase 3 reports the protocol of the client. */
}

static int haproxy_modsecurity_htx_companion_enabled(
    const struct haproxy_modsecurity_htx_filter_config *config)
{
    return config != NULL && config->response_companion_socket != NULL;
}

static void haproxy_modsecurity_htx_companion_result_reset(
    msconnector_response_companion_result *result)
{
    if (result != NULL) {
        msconnector_response_companion_result_destroy(result);
    }
}

/* Preserve the concrete MRC1/client failure class when the companion API
 * supplied one.  A missing or unrelated error is deliberately reduced to the
 * connector class: HAProxy lifecycle teardown has no evidence for a more
 * specific engine or protocol cause. */
static msconnector_response_companion_cancel_cause
haproxy_modsecurity_htx_companion_cancel_cause_from_error(
    const msconnector_error *error)
{
    if (error == NULL) {
        return MSCONNECTOR_RESPONSE_COMPANION_CANCEL_CONNECTOR_ERROR;
    }
    switch (error->code) {
    case MSCONNECTOR_ERROR_TIMEOUT:
        return MSCONNECTOR_RESPONSE_COMPANION_CANCEL_ENGINE_TIMEOUT;
    case MSCONNECTOR_ERROR_RUNTIME_UNAVAILABLE:
        return MSCONNECTOR_RESPONSE_COMPANION_CANCEL_ENGINE_UNAVAILABLE;
    case MSCONNECTOR_ERROR_PROTOCOL:
    case MSCONNECTOR_ERROR_PHASE_SEQUENCE:
    case MSCONNECTOR_ERROR_CORRELATION_MISSING:
    case MSCONNECTOR_ERROR_CORRELATION_EXPIRED:
    case MSCONNECTOR_ERROR_CORRELATION_MISMATCH:
        return MSCONNECTOR_RESPONSE_COMPANION_CANCEL_PROTOCOL_ERROR;
    default:
        return MSCONNECTOR_RESPONSE_COMPANION_CANCEL_CONNECTOR_ERROR;
    }
}

/* Every abnormal HTX lifecycle path closes the private stream after an
 * explicit CANCEL where one is still valid.  `close` remains a final guard for
 * an I/O failure during CANCEL and never retains a transaction handle. */
static int haproxy_modsecurity_htx_companion_cancel_and_close(
    struct haproxy_modsecurity_htx_filter_context *ctx,
    const msconnector_error *error)
{
    msconnector_response_companion_result result;
    msconnector_error cancel_error;
    int ok = 1;
    int close_ok;

    if (ctx == NULL || !ctx->companion.client.opened) {
        return ctx != NULL && ctx->companion.terminal ?
            ctx->companion.terminal_result : 1;
    }
    if (ctx->companion.terminal) {
        return ctx->companion.terminal_result;
    }
    ctx->companion.terminal = 1;
    ctx->companion.terminal_result = 0;
    memset(&result, 0, sizeof(result));
    msconnector_error_init(&cancel_error);
    if (ctx->companion.client.claimed &&
        !ctx->companion.client.response_eos) {
        ok = msconnector_response_companion_client_cancel_with_cause(
            &ctx->companion.client,
            haproxy_modsecurity_htx_companion_cancel_cause_from_error(error),
            &result, &cancel_error);
    }
    haproxy_modsecurity_htx_companion_result_reset(&result);
    msconnector_error_init(&cancel_error);
    close_ok = msconnector_response_companion_client_close(
        &ctx->companion.client, &cancel_error);
    ctx->companion.terminal_result = ok == 1 && close_ok == 1;
    return ctx->companion.terminal_result;
}

static int haproxy_modsecurity_htx_copy_common_headers(
    const struct haproxy_modsecurity_htx_owned_headers *headers,
    msconnector_header **out)
{
    msconnector_header *items;

    if (headers == NULL || out == NULL) {
        return -1;
    }
    *out = NULL;
    if (headers->count == 0U) {
        return 0;
    }
    items = calloc(headers->count, sizeof(*items));
    if (items == NULL) {
        return -1;
    }
    for (unsigned int index = 0U; index < headers->count; ++index) {
        const char *name = headers->items[index].name;
        const char *value = headers->items[index].value;
        size_t name_size;
        size_t value_size;

        if (name == NULL || value == NULL) {
            free(items);
            return -1;
        }
        name_size = haproxy_modsecurity_htx_bounded_text_size(name,
            HAPROXY_MODSECURITY_HTX_MAX_HEADER_NAME_BYTES);
        value_size = haproxy_modsecurity_htx_bounded_text_size(value,
            HAPROXY_MODSECURITY_HTX_MAX_HEADER_VALUE_BYTES);
        if (name_size == 0U || name_size > HAPROXY_MODSECURITY_HTX_MAX_HEADER_NAME_BYTES ||
            value_size > HAPROXY_MODSECURITY_HTX_MAX_HEADER_VALUE_BYTES) {
            free(items);
            return -1;
        }
        items[index].name = name;
        items[index].name_size = name_size;
        items[index].value = value;
        items[index].value_size = value_size;
    }
    *out = items;
    return 0;
}

/*
 * The SPOP owner publishes only a bounded opaque MRC1 handle.  The HTX side
 * must copy it while the sample is valid and must never treat arbitrary HAProxy
 * variable text as a socket/session identifier.  A missing handle is allowed
 * for the existing native binding path; a malformed published handle is a
 * protocol error and therefore fails the response transaction closed.
 */
static int haproxy_modsecurity_htx_copy_response_handle(
    struct stream *s, struct haproxy_modsecurity_htx_filter_context *ctx)
{
    struct sample sample = { 0 };
    const char *value;
    size_t length;

    if (!s || !ctx) {
        return -1;
    }
    ctx->response.handle[0] = '\0';
    ctx->response.handle_present = 0;
    sample.sess = s->sess;
    sample.strm = s;
    sample.opt = SMP_OPT_DIR_REQ | SMP_OPT_FINAL;
    if (!vars_get_by_name("txn.modsec.response_handle",
            sizeof("txn.modsec.response_handle") - 1U, &sample, NULL)) {
        return 0;
    }
    if (sample.data.type != SMP_T_STR || !sample.data.u.str.data ||
        !sample.data.u.str.area) {
        return -1;
    }
    length = sample.data.u.str.data;
    if (length != HAPROXY_MODSECURITY_HTX_RESPONSE_HANDLE_LENGTH) {
        return -1;
    }
    value = sample.data.u.str.area;
    for (size_t index = 0U; index < length; ++index) {
        unsigned char character = (unsigned char)value[index];

        if (!((character >= '0' && character <= '9') ||
              (character >= 'a' && character <= 'f'))) {
            return -1;
        }
    }
    memcpy(ctx->response.handle, value, length);
    ctx->response.handle[length] = '\0';
    ctx->response.handle_present = 1;
    return 0;
}

static int haproxy_modsecurity_htx_set_transaction_id(
    const struct stream *s, struct haproxy_modsecurity_htx_filter_context *ctx)
{
    if (s == NULL || ctx == NULL) {
        return -1;
    }
    /* `uniq_id` is generated by the current HAProxy host stream.  Never
     * replace the canonical transaction identity with an attacker-controlled
     * request header: user-provided correlation data is neither unique nor a
     * valid ownership capability.  The counter restarts with the process,
     * so its start time keeps identities of different runs apart. */
    snprintf(ctx->lifecycle.transaction_id, sizeof(ctx->lifecycle.transaction_id),
        "haproxy-htx-%llu-%u",
        (unsigned long long)start_date.tv_sec * 1000000ULL +
            (unsigned long long)start_date.tv_usec, s->uniq_id);
    return 0;
}

static int haproxy_modsecurity_htx_copy_headers(
    const struct htx *htx,
    struct haproxy_modsecurity_htx_owned_headers *headers)
{
    const struct htx_blk *blk;
    unsigned int count = 0U;
    size_t total_header_bytes = 0U;

    if (!htx || !headers) {
        return -1;
    }
    memset(headers, 0, sizeof(*headers));
    for (blk = htx_get_first_blk(htx); blk; blk = htx_get_next_blk(htx, blk)) {
        enum htx_blk_type type = htx_get_blk_type(blk);

        if (type == HTX_BLK_EOH) {
            break;
        }
        if (type == HTX_BLK_HDR) {
            if (count >= HAPROXY_MODSECURITY_HTX_MAX_HEADERS) {
                return -1;
            }
            ++count;
        }
    }
    if (count == 0U) {
        return 0;
    }
    headers->items = calloc(count, sizeof(*headers->items));
    headers->names = calloc(count, sizeof(*headers->names));
    headers->values = calloc(count, sizeof(*headers->values));
    if (!headers->items || !headers->names || !headers->values) {
        haproxy_modsecurity_htx_owned_headers_free(headers);
        return -1;
    }
    for (blk = htx_get_first_blk(htx); blk; blk = htx_get_next_blk(htx, blk)) {
        struct ist name;
        struct ist value;
        enum htx_blk_type type = htx_get_blk_type(blk);

        if (type == HTX_BLK_EOH) {
            break;
        }
        if (type != HTX_BLK_HDR) {
            continue;
        }
        name = htx_get_blk_name(htx, blk);
        value = htx_get_blk_value(htx, blk);
        if (headers->count >= count || name.len == 0U ||
            name.ptr == NULL || (value.len > 0U && value.ptr == NULL) ||
            name.len > HAPROXY_MODSECURITY_HTX_MAX_HEADER_NAME_BYTES ||
            value.len > HAPROXY_MODSECURITY_HTX_MAX_HEADER_VALUE_BYTES ||
            memchr(name.ptr, '\0', name.len) != NULL ||
            memchr(value.ptr, '\0', value.len) != NULL ||
            name.len > HAPROXY_MODSECURITY_HTX_MAX_TOTAL_HEADER_BYTES -
                total_header_bytes ||
            value.len > HAPROXY_MODSECURITY_HTX_MAX_TOTAL_HEADER_BYTES -
                total_header_bytes - name.len) {
            haproxy_modsecurity_htx_owned_headers_free(headers);
            return -1;
        }
        headers->names[headers->count] =
            haproxy_modsecurity_htx_dup_ist(name,
                HAPROXY_MODSECURITY_HTX_MAX_HEADER_NAME_BYTES);
        headers->values[headers->count] =
            haproxy_modsecurity_htx_dup_ist(value,
                HAPROXY_MODSECURITY_HTX_MAX_HEADER_VALUE_BYTES);
        if (!headers->names[headers->count] || !headers->values[headers->count]) {
            haproxy_modsecurity_htx_owned_headers_free(headers);
            return -1;
        }
        headers->items[headers->count].name = headers->names[headers->count];
        headers->items[headers->count].value = headers->values[headers->count];
        total_header_bytes += name.len + value.len;
        ++headers->count;
    }
    return 0;
}

static int haproxy_modsecurity_htx_observed_error_phase(
    const struct haproxy_modsecurity_htx_filter_context *ctx, int observed_phase)
{
    if (observed_phase >= 1 && observed_phase <= 4) { return observed_phase; }
    if (ctx->response.headers_seen) { return 4; }
    if (ctx->request.finished) { return 3; }
    return ctx->request.headers_seen ? 2 : 1;
}

static const char *haproxy_modsecurity_htx_event_reason(
    const haproxy_modsecurity_decision *decision, const char *id)
{
    if (decision->error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        return "native_rule_intervention";
    }
    if (decision->error_class == MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT) {
        return decision->phase == 4 ? "response_body_limit_exceeded" :
            "request_body_limit_exceeded";
    }
    return msconnector_event_protocol_error_name(id);
}

static int haproxy_modsecurity_htx_event_eos(
    const struct haproxy_modsecurity_htx_filter_context *ctx, int phase)
{
    if (phase == 2) { return ctx->request.finished; }
    if (phase == 4) { return ctx->response.finished; }
    return 0;
}

static const char *haproxy_modsecurity_htx_phase4_mode_name(
    enum msconnector_phase4_mode mode)
{
    switch (mode) {
    case MSCONNECTOR_PHASE4_MODE_OFF: return "off";
    case MSCONNECTOR_PHASE4_MODE_SAFE: return "safe";
    case MSCONNECTOR_PHASE4_MODE_STRICT: return "strict";
    case MSCONNECTOR_PHASE4_MODE_UNSET:
    default: return NULL;
    }
}

static void haproxy_modsecurity_htx_prepare_event(
    const struct haproxy_modsecurity_htx_filter_context *ctx,
    const haproxy_modsecurity_decision *decision, msconnector_event *event,
    char *rule_id, size_t rule_id_capacity)
{
    const struct haproxy_modsecurity_htx_filter_config *config = ctx->config;
    const char *id;
    static const enum msconnector_phase phases[] = {
        MSCONNECTOR_PHASE_REQUEST_HEADERS, MSCONNECTOR_PHASE_REQUEST_BODY,
        MSCONNECTOR_PHASE_RESPONSE_HEADERS, MSCONNECTOR_PHASE_RESPONSE_BODY};
    msconnector_event_init(event);
    id = decision->phase <= 2 ? MSCONN_EVENT_REQUEST_BLOCKED : MSCONN_EVENT_RESPONSE_BLOCKED;
    switch (decision->error_class) {
    case MSCONNECTOR_TRANSACTION_ERROR_NONE: break;
    case MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT: id = MSCONN_EVENT_BODY_LIMIT; break;
    case MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE: id = MSCONN_EVENT_INVALID_ENGINE_RESPONSE; break;
    case MSCONNECTOR_TRANSACTION_ERROR_ENGINE_TIMEOUT: id = MSCONN_EVENT_ENGINE_TIMEOUT; break;
    case MSCONNECTOR_TRANSACTION_ERROR_ENGINE_UNAVAILABLE: id = MSCONN_EVENT_ENGINE_UNAVAILABLE; break;
    case MSCONNECTOR_TRANSACTION_ERROR_CLIENT_CANCEL: id = MSCONN_EVENT_CLIENT_CANCEL; break;
    case MSCONNECTOR_TRANSACTION_ERROR_UPSTREAM_DISCONNECT: id = MSCONN_EVENT_UPSTREAM_DISCONNECT; break;
    case MSCONNECTOR_TRANSACTION_ERROR_PROTOCOL:
    case MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE:
    case MSCONNECTOR_TRANSACTION_ERROR_CORRELATION_MISSING:
    case MSCONNECTOR_TRANSACTION_ERROR_CORRELATION_EXPIRED:
    case MSCONNECTOR_TRANSACTION_ERROR_CORRELATION_MISMATCH: id = MSCONN_EVENT_PROTOCOL_ERROR; break;
    default: id = MSCONN_EVENT_CONNECTOR_ERROR; break;
    }
    (void)snprintf(rule_id, rule_id_capacity, "%d", decision->rule_id);
    event->meta.connector = "haproxy";
    event->meta.integration_mode = "native-htx";
    event->meta.transaction_id = ctx->lifecycle.transaction_id;
    event->meta.message_id = id;
    event->decision.phase = phases[decision->phase - 1];
    event->decision.status = decision->error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE &&
        decision->error_class != MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT ?
        MSCONNECTOR_STATUS_ERROR : MSCONNECTOR_STATUS_BLOCKED;
    event->decision.requested_action = decision->action[0] ? decision->action : "deny";
    event->decision.action = event->decision.requested_action;
    event->decision.actual_action = "";
    event->decision.rule_id = decision->error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE &&
        decision->rule_id > 0 ? rule_id : "";
    event->decision.reason = haproxy_modsecurity_htx_event_reason(decision, id);
    event->http.http_status = decision->status;
    event->http.original_http_status = ctx->response.original_status;
    event->http.transport_result = "not_observable";
    event->flags.response_committed = ctx->response.headers_committed;
    event->flags.headers_sent = ctx->response.headers_committed;
    event->flags.body_started = ctx->response.body_started;
    event->flags.response_started = ctx->response.headers_committed;
    event->flags.eos_seen = haproxy_modsecurity_htx_event_eos(ctx, decision->phase);
    event->flags.late_intervention = decision->phase == 4 && ctx->response.headers_committed;
    event->flags.late_intervention_mode = haproxy_modsecurity_htx_phase4_mode_name(
        config->common_config.phase4_mode);
}

/* Sink failure is sticky for every later request, including ordinary Allow
 * results which intentionally emit no Common decision event. */
static int haproxy_modsecurity_htx_event_sink_failed(
    struct haproxy_modsecurity_htx_filter_context *ctx, int observed_phase)
{
    struct haproxy_modsecurity_htx_filter_config *config = ctx ? ctx->config : NULL;
    int failed;
    if (config == NULL || config->events_path == NULL) { return 0; }
    if (!config->events_lock_initialized ||
            pthread_mutex_lock(&config->events_lock) != 0) { failed = 1; }
    else {
        failed = config->events_error.code != MSCONNECTOR_ERROR_NONE ||
            config->events_file == NULL;
        (void)pthread_mutex_unlock(&config->events_lock);
    }
    if (failed) {
        if (ctx->lifecycle.error.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE) {
            ctx->lifecycle.error.error_class = MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR;
            ctx->lifecycle.error.phase = haproxy_modsecurity_htx_observed_error_phase(ctx, observed_phase);
            ctx->lifecycle.error.status = 500;
            ctx->lifecycle.error.disruptive = 1;
            (void)snprintf(ctx->lifecycle.error.action,
                sizeof(ctx->lifecycle.error.action), "deny");
        }
        ctx->lifecycle.fail_closed = 1;
    }
    return failed;
}

/* Only a genuine late Safe rule event is optional. Use a local sink error
 * so this diagnostic cannot poison the transaction or later requests. */
static int haproxy_modsecurity_htx_write_optional_late_event(
    struct haproxy_modsecurity_htx_filter_context *ctx,
    const haproxy_modsecurity_decision *decision)
{
    struct haproxy_modsecurity_htx_filter_config *config = ctx->config;
    msconnector_event event;
    msconnector_error error;
    char line[8192];
    char rule_id[32];
    int ok;

    if (!config->events_lock_initialized ||
        pthread_mutex_lock(&config->events_lock) != 0) {
        ha_warning("modsecurity-htx: optional late Safe event lock failed\n");
        return 0;
    }
    /* A diagnostic must never bypass or clear a prior mandatory failure. */
    if (config->events_error.code != MSCONNECTOR_ERROR_NONE ||
        config->events_file == NULL || ferror(config->events_file)) {
        if (config->events_error.code == MSCONNECTOR_ERROR_NONE) {
            msconnector_error_set(&config->events_error, MSCONNECTOR_ERROR_IO,
                "event stream already failed", "haproxy-htx");
        }
        (void)pthread_mutex_unlock(&config->events_lock);
        (void)haproxy_modsecurity_htx_event_sink_failed(ctx, decision->phase);
        return 0;
    }
    msconnector_error_init(&error);
    haproxy_modsecurity_htx_prepare_event(ctx, decision, &event, rule_id,
        sizeof(rule_id));
    ok = msconnector_event_write_jsonl_stream(&event, config->events_file,
        line, sizeof(line), &error);
    if (!ok) {
        ha_warning("modsecurity-htx: optional late Safe event failed; code=%s\n",
            msconnector_error_code_name(error.code));
        /* The stream was clean under this lock before this optional write.
         * Clear only its new stdio indicator so recovery stays possible. */
        if (ferror(config->events_file)) { clearerr(config->events_file); }
    }
    (void)pthread_mutex_unlock(&config->events_lock);
    return ok;
}

static int haproxy_modsecurity_htx_is_optional_late_event(
    const struct haproxy_modsecurity_htx_filter_context *ctx,
    const haproxy_modsecurity_decision *decision)
{
    const struct haproxy_modsecurity_htx_filter_config *config = ctx->config;

    return decision != NULL && decision->phase == 4 && decision->disruptive &&
        !decision->body_limit &&
        decision->error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE &&
        config->common_config.phase4_mode == MSCONNECTOR_PHASE4_MODE_SAFE &&
        (ctx->response.headers_committed || ctx->response.body_started) &&
        !ctx->lifecycle.fail_closed &&
        ctx->lifecycle.error.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE;
}

static void haproxy_modsecurity_htx_record_event_failure(
    struct haproxy_modsecurity_htx_filter_context *ctx,
    const haproxy_modsecurity_decision *decision)
{
    if (ctx->lifecycle.error.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        if (decision->error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE) {
            ctx->lifecycle.error = *decision;
        } else {
            ctx->lifecycle.error.error_class = MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR;
            ctx->lifecycle.error.phase = decision->phase;
            ctx->lifecycle.error.status = 500;
            ctx->lifecycle.error.disruptive = 1;
            (void)snprintf(ctx->lifecycle.error.action,
                sizeof(ctx->lifecycle.error.action), "deny");
        }
    }
    (void)haproxy_modsecurity_htx_event_sink_failed(ctx, decision ? decision->phase : 0);
}

static int haproxy_modsecurity_htx_prepare_request_body_event(
    struct haproxy_modsecurity_htx_filter_context *ctx,
    msconnector_event *event)
{
    struct haproxy_modsecurity_htx_filter_config *config = ctx->config;

    if (!haproxy_modsecurity_transaction_request_body_event(ctx->transaction,
            event, &config->events_error) ||
            event->meta.transaction_id == NULL ||
            strcmp(event->meta.transaction_id, ctx->lifecycle.transaction_id) != 0) {
        if (config->events_error.code == MSCONNECTOR_ERROR_NONE) {
            msconnector_error_set(&config->events_error, MSCONNECTOR_ERROR_PHASE_SEQUENCE,
                "native P2 event correlation mismatch", "haproxy-htx");
        }
        return 0;
    }
    return 1;
}

static int haproxy_modsecurity_htx_write_event(
    struct haproxy_modsecurity_htx_filter_context *ctx,
    const haproxy_modsecurity_decision *decision)
{
    struct haproxy_modsecurity_htx_filter_config *config = ctx ? ctx->config : NULL;
    msconnector_event event;
    char line[8192];
    char rule_id[32];
    int ok;
    if (config == NULL || config->events_path == NULL) { return 1; }
    if (haproxy_modsecurity_htx_is_optional_late_event(ctx, decision)) {
        return haproxy_modsecurity_htx_write_optional_late_event(ctx, decision);
    }
    if (haproxy_modsecurity_htx_event_sink_failed(ctx, decision ? decision->phase : 0)) { return 0; }
    if (decision == NULL) { return 0; }
    if (!decision->disruptive &&
            decision->error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE &&
            decision->phase != 2) { return 1; }
    if (pthread_mutex_lock(&config->events_lock) != 0) {
        ctx->lifecycle.fail_closed = 1;
        if (ctx->lifecycle.error.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE) {
            ctx->lifecycle.error.error_class = MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR;
            ctx->lifecycle.error.phase = decision->phase;
        }
        return 0;
    }
    if (decision->phase < 1 || decision->phase > 4) {
        msconnector_error_set(&config->events_error, MSCONNECTOR_ERROR_INTERNAL,
            "native event phase is invalid", "haproxy-htx");
        (void)pthread_mutex_unlock(&config->events_lock);
        (void)haproxy_modsecurity_htx_event_sink_failed(ctx, decision ? decision->phase : 0);
        return 0;
    }
    if (!decision->disruptive &&
            decision->error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        if (!haproxy_modsecurity_htx_prepare_request_body_event(ctx, &event)) {
            (void)pthread_mutex_unlock(&config->events_lock);
            haproxy_modsecurity_htx_record_event_failure(ctx, decision);
            return 0;
        }
    } else {
        haproxy_modsecurity_htx_prepare_event(ctx, decision, &event, rule_id, sizeof(rule_id));
    }
    ok = msconnector_event_write_jsonl_stream(&event, config->events_file,
        line, sizeof(line), &config->events_error);
    (void)pthread_mutex_unlock(&config->events_lock);
    if (!ok) {
        haproxy_modsecurity_htx_record_event_failure(ctx, decision);
    }
    return ok;
}

static void haproxy_modsecurity_htx_report_decision(
    const char *stage, struct haproxy_modsecurity_htx_filter_context *ctx,
    const haproxy_modsecurity_decision *decision)
{
    if (!haproxy_modsecurity_htx_write_event(ctx, decision) ||
            !decision || !decision->disruptive) {
        return;
    }
    /* Do not include decision->log_message, URI, headers, or body bytes. */
    ha_warning("modsecurity-htx: %s intervention observed; transaction_id=%s phase=%d status=%d rule_id=%d action=%s\n",
        stage, ctx && ctx->lifecycle.transaction_id[0] ? ctx->lifecycle.transaction_id : "unavailable",
        decision->phase, decision->status, decision->rule_id,
        decision->action[0] ? decision->action : "deny");
}

/* Only Safe lets a response pass that is already on its way to the client.
 * Off keeps the decision of the engine and Strict demands the same. */
static int haproxy_modsecurity_htx_enforces_late_decision(
    const struct haproxy_modsecurity_htx_filter_config *config)
{
    return config == NULL ||
        config->common_config.phase4_mode != MSCONNECTOR_PHASE4_MODE_SAFE;
}

static void haproxy_modsecurity_htx_report_late_decision(
    const struct haproxy_modsecurity_htx_filter_config *config,
    struct haproxy_modsecurity_htx_filter_context *ctx,
    const haproxy_modsecurity_decision *decision)
{
    msconnector_late_intervention_policy policy;
    msconnector_late_intervention_action action;
    const char *requested_action;
    const char *resolved_action;
    const char *host_action;
    int strict_mode;

    if (!haproxy_modsecurity_htx_write_event(ctx, decision) ||
            !decision || !decision->disruptive) {
        return;
    }
    strict_mode = haproxy_modsecurity_htx_enforces_late_decision(config);
    msconnector_late_intervention_policy_init(&policy);
    action = msconnector_late_intervention_resolve(&policy,
        ctx != NULL && ctx->response.headers_committed,
        ctx != NULL && ctx->response.body_started, strict_mode);
    requested_action = decision->action[0] ? decision->action : "deny";
    resolved_action = msconnector_late_intervention_action_name(action);
    /* Safe deliberately forwards the original response after recording
     * a real log-only downgrade.  Strict requests HAProxy's stream-kill path
     * immediately after this record; wire-level behavior remains separately
     * subject to native host-runtime verification. */
    host_action = action == MSCONNECTOR_LATE_INTERVENTION_LOG_ONLY
        ? "log_only" : "abort_connection";
    ha_warning("modsecurity-htx: response-body late intervention observed; transaction_id=%s phase=%d status=%d rule_id=%d requested_action=%s resolved_policy_action=%s host_action=%s\n",
        ctx && ctx->lifecycle.transaction_id[0] ? ctx->lifecycle.transaction_id : "unavailable",
        decision->phase, decision->status, decision->rule_id, requested_action,
        resolved_action, host_action);
}

static void haproxy_modsecurity_htx_abort_context(
    struct haproxy_modsecurity_htx_filter_context *ctx)
{
    if (!ctx) {
        return;
    }
    /* Context teardown is normally an internal/connector failure.  An
     * upstream disconnect is only valid when an explicit host callback has
     * established that observation; this generic abort path has no such
     * evidence and must not manufacture one on the MRC1 wire. */
    haproxy_modsecurity_htx_companion_cancel_and_close(ctx, NULL);
    if (ctx->transaction) {
        haproxy_modsecurity_transaction_abort(ctx->transaction);
        ctx->transaction = NULL;
    }
    haproxy_modsecurity_htx_request_snapshot_free(ctx);
    ctx->lifecycle.disabled = 1;
}

static int haproxy_modsecurity_htx_finish_context(
    struct haproxy_modsecurity_htx_filter_context *ctx)
{
    if (!ctx || !ctx->transaction) {
        return 0;
    }
    {
        const int rc = haproxy_modsecurity_transaction_finish_with_decision(
            ctx->transaction, &ctx->lifecycle.error);
        ctx->transaction = NULL;
        return rc;
    }
}

static int haproxy_modsecurity_htx_error_phase(
    const struct haproxy_modsecurity_htx_filter_context *ctx)
{
    if (ctx->response.headers_seen) {
        return 4;
    }
    if (ctx->request.finished) {
        return 3;
    }
    if (ctx->request.headers_seen) {
        return 2;
    }
    return 1;
}

static void haproxy_modsecurity_htx_report_error(
    struct haproxy_modsecurity_htx_filter_context *ctx)
{
    char line[4096];
    if (ctx == NULL || ctx->lifecycle.error_emitted) {
        return;
    }
    if (ctx->lifecycle.error.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        ctx->lifecycle.error.error_class = ctx->transaction != NULL ?
            haproxy_modsecurity_transaction_error(ctx->transaction) :
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR;
        if (ctx->lifecycle.error.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE) {
            ctx->lifecycle.error.error_class = MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR;
        }
        ctx->lifecycle.error.phase = haproxy_modsecurity_htx_error_phase(ctx);
    }
    if (!haproxy_modsecurity_htx_write_event(ctx, &ctx->lifecycle.error)) { return; }
    if (haproxy_modsecurity_error_event_write(&ctx->lifecycle.error,
            ctx->lifecycle.transaction_id, line, sizeof(line))) {
        ctx->lifecycle.error_emitted = 1;
        ha_warning("%s", line);
    }
}

/*
 * A request Phase-1 or response-header Phase-3 deny is still precommit: the
 * current HTX headers have not been forwarded by this filter callback.  Use
 * HAProxy's normal error-reply path so the client receives an actual HTTP
 * reply, rather than returning an error to the generic filter handler after
 * setting txn->status (that path supplies a NULL reply and only truncates the
 * stream).
 *
 * A disruptive decision that cannot be represented by the proven local-reply
 * path must not be reclassified as observer-only.  Latch the filter into its
 * fail-closed error state instead; this preserves the enforcement boundary
 * without claiming an unverified redirect or status mapping.
 * This helper handles validated deny replies; the separate redirect helper
 * uses HAProxy's public literal-Location API. Other disruptive shapes remain
 * fail-closed rather than becoming observer-only fail-open.
 */
static int haproxy_modsecurity_htx_apply_precommit_deny(
    struct stream *s, struct haproxy_modsecurity_htx_filter_context *ctx,
    const haproxy_modsecurity_decision *decision)
{
    int status;

    if (!s || !s->txn || !ctx || !decision || !decision->disruptive ||
        strcmp(decision->action, "deny") != 0) {
        return 0;
    }
    if (decision->status != 0 &&
        !msconnector_block_status_is_allowed(decision->status)) {
        ha_warning("modsecurity-htx: precommit deny host action not attempted; transaction_id=%s phase=%d status=%d reason=unsupported-block-status\n",
            ctx->lifecycle.transaction_id[0] ? ctx->lifecycle.transaction_id : "unavailable",
            decision->phase, decision->status);
        return 0;
    }
    status = msconnector_block_status_normalize(decision->status);
    if (!msconnector_block_status_is_allowed(status)) {
        return 0;
    }

    /* Disable before the generated local response can revisit this filter. */
    if (haproxy_modsecurity_htx_finish_context(ctx) != 0) {
        return 0;
    }
    ctx->lifecycle.disabled = 1;
    s->txn->status = (short)status;
    http_set_term_flags(s);
    http_reply_and_close(s, (short)status, http_error_message(s));
    return 1;
}

/* HAProxy copies the literal Location into HTX during this synchronous call.
 * No log-format parser, native borrowed URL, or status normalization is used. */
static int haproxy_modsecurity_htx_apply_precommit_redirect(
    struct stream *s, struct haproxy_modsecurity_htx_filter_context *ctx,
    const haproxy_modsecurity_decision *decision)
{
    struct redirect_rule rule;
    size_t length = 0U;
    char location[sizeof(decision->redirect_url)];

    if (s == NULL || s->txn == NULL || ctx == NULL || decision == NULL ||
            !decision->disruptive || strcmp(decision->action, "redirect") != 0 ||
            decision->error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE ||
            decision->phase < 1 || decision->phase > 4 ||
            ctx->response.headers_committed ||
            !haproxy_modsecurity_redirect_url_length(decision->redirect_url,
                sizeof(decision->redirect_url), &length)) {
        return 0;
    }
    switch (decision->status) {
    case 301: case 302: case 303: case 307: case 308: break;
    default: return 0;
    }
    memcpy(location, decision->redirect_url, length + 1U);
    if (haproxy_modsecurity_htx_finish_context(ctx) != 0) { return 0; }
    ctx->lifecycle.disabled = 1;
    memset(&rule, 0, sizeof(rule));
    rule.type = REDIRECT_TYPE_LOCATION;
    rule.rdr_str = location;
    rule.rdr_len = (int)length;
    rule.code = decision->status;
    rule.flags = decision->phase <= 2 ? REDIRECT_FLAG_FROM_REQ : 0U;
    return http_apply_redirect_rule(&rule, s, s->txn) == 1;
}

static int haproxy_modsecurity_htx_apply_precommit_decision(
    struct stream *s, struct haproxy_modsecurity_htx_filter_context *ctx,
    const haproxy_modsecurity_decision *decision)
{
    if (ctx == NULL || ctx->response.headers_committed) { return 0; }
    if (decision != NULL && strcmp(decision->action, "redirect") == 0) {
        return haproxy_modsecurity_htx_apply_precommit_redirect(s, ctx, decision);
    }
    return haproxy_modsecurity_htx_apply_precommit_deny(s, ctx, decision);
}

/* Before commitment the host can report a rejected URI or a technical error. */
static int haproxy_modsecurity_htx_fail_closed_precommit(
    struct stream *s, struct haproxy_modsecurity_htx_filter_context *ctx,
    const char *stage)
{
    int status = 500;

    if (ctx != NULL) {
        ctx->lifecycle.fail_closed = 1;
        if (ctx->lifecycle.host_failure_applied) {
            return -1;
        }
        ctx->lifecycle.host_failure_applied = 1;
        if (ctx->lifecycle.error.error_class == MSCONNECTOR_TRANSACTION_ERROR_PROTOCOL &&
            ctx->lifecycle.error.phase == 1 && ctx->lifecycle.error.status == 414) {
            status = 414;
        } else if (ctx->lifecycle.error.error_class ==
                MSCONNECTOR_TRANSACTION_ERROR_UPSTREAM_DISCONNECT) {
            status = 502;
        } else if (ctx->lifecycle.error.error_class ==
                MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT &&
            ctx->lifecycle.error.phase == 2 && ctx->lifecycle.error.status == 413) {
            status = 413;
        }
    }
    haproxy_modsecurity_htx_report_error(ctx);
    haproxy_modsecurity_htx_abort_context(ctx);
    if (!s || !s->txn) {
        return -1;
    }
    ha_warning("modsecurity-htx: fail-closed %s; transaction_id=%s status=%d\n",
        stage != NULL ? stage : "phase", ctx != NULL && ctx->lifecycle.transaction_id[0] ?
        ctx->lifecycle.transaction_id : "unavailable", status);
    s->txn->status = (short)status;
    http_set_term_flags(s);
    http_reply_and_close(s, (short)status, http_error_message(s));
    return -1;
}


/* Drop only bytes still owned by this stream's response queue. Bytes already
 * passed to the frontend transport are no longer in this HTX buffer and cannot
 * be recalled. A terminal http_end must also return an error: a positive filter
 * return lets flt_http_end advance its pre-callback offset after this purge. */
static void haproxy_modsecurity_htx_abort_response_stream(struct stream *s)
{
    if (s == NULL) {
        return;
    }
    channel_htx_erase(&s->res, htxbuf(&s->res.buf));
    if (s->scf != NULL && s->scf->sedesc != NULL) {
        struct connection *connection = sc_conn(s->scf);
        const char *mux = conn_get_mux_name(connection);
        /* H1 SILENT mux shutdown still calls the transport with clean=1.
         * Latch unclean TLS shutdown first. H2 keeps its stream shutdown:
         * closing its shared transport would also terminate neighbour streams. */
        if (connection != NULL && conn_xprt_ready(connection) &&
                mux != NULL && strcmp(mux, "H1") == 0) {
            const int fd = conn_fd(connection);

            conn_xprt_shutw_hard(connection);
            /* Without an announced length the close itself ends the response.
             * Only a TCP reset tells the client that it is incomplete. */
            if (fd >= 0 && s->txn != NULL &&
                    !(s->txn->rsp.flags & HTTP_MSGF_XFER_LEN)) {
                HA_ATOMIC_OR(&fdtab[fd].state, FD_LINGER_RISK);
            }
        }
    }
    stream_abort(s);
    if (s->scf != NULL) {
        s->scf->flags |= SC_FL_NOLINGER;
        sc_abort(s->scf);
        sc_shutdown(s->scf);
    }
    stream_shutdown(s, SF_ERR_KILLED);
}

static void haproxy_modsecurity_htx_fail_closed_postcommit(
    struct stream *s, struct haproxy_modsecurity_htx_filter_context *ctx,
    const char *stage)
{
    if (ctx != NULL) {
        ctx->lifecycle.fail_closed = 1;
        if (ctx->lifecycle.host_failure_applied) {
            return;
        }
        ctx->lifecycle.host_failure_applied = 1;
    }
    haproxy_modsecurity_htx_report_error(ctx);
    ha_warning("modsecurity-htx: fail-closed postcommit %s; transaction_id=%s\n",
        stage != NULL ? stage : "phase", ctx != NULL && ctx->lifecycle.transaction_id[0] ?
        ctx->lifecycle.transaction_id : "unavailable");
    haproxy_modsecurity_htx_abort_context(ctx);
    haproxy_modsecurity_htx_abort_response_stream(s);
}

/* Request callbacks can be delivered late by a host stream.  Once response
 * headers are committed, generating a new local reply would itself violate
 * the HTTP lifecycle, so the same request-phase failure must terminate the
 * already committed stream instead.  P4 of a held response uses the same choice.
 */
static void haproxy_modsecurity_htx_fail_closed_request_phase(
    struct stream *s, struct haproxy_modsecurity_htx_filter_context *ctx,
    const char *stage)
{
    if (ctx != NULL && ctx->response.headers_committed) {
        haproxy_modsecurity_htx_fail_closed_postcommit(s, ctx, stage);
    } else {
        (void)haproxy_modsecurity_htx_fail_closed_precommit(s, ctx, stage);
    }
}

static int haproxy_modsecurity_htx_apply_precommit_decision_or_fail_closed(
    struct stream *s, struct haproxy_modsecurity_htx_filter_context *ctx,
    const haproxy_modsecurity_decision *decision, const char *stage)
{
    if (ctx != NULL && ctx->lifecycle.disabled) { return 0; }
    if (ctx != NULL && !ctx->lifecycle.fail_closed &&
            haproxy_modsecurity_htx_apply_precommit_decision(s, ctx, decision)) { return 1; }
    if (ctx != NULL && ctx->lifecycle.error.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        ctx->lifecycle.error.error_class = MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR;
        ctx->lifecycle.error.phase = decision != NULL ? decision->phase :
            haproxy_modsecurity_htx_error_phase(ctx);
        ctx->lifecycle.error.status = 500;
        ctx->lifecycle.error.disruptive = 1;
        (void)snprintf(ctx->lifecycle.error.action, sizeof(ctx->lifecycle.error.action), "deny");
    }
    haproxy_modsecurity_htx_fail_closed_request_phase(s, ctx, stage);
    return 0;
}

/* HTX carries the actual frontend protocol version, including HTTP/2.0 and 3.0.
 * Keep an owned bare version for the synchronous native request mapper. */
static int haproxy_modsecurity_htx_request_version(struct ist version, char output[4])
{
    output[0] = 0;
    if (version.ptr == NULL || version.len != 8U ||
        memcmp(version.ptr, "HTTP/", 5U) != 0 ||
        (memcmp(version.ptr + 5U, "1.0", 3U) != 0 &&
         memcmp(version.ptr + 5U, "1.1", 3U) != 0 &&
         memcmp(version.ptr + 5U, "2.0", 3U) != 0 &&
         memcmp(version.ptr + 5U, "3.0", 3U) != 0)) {
        return -1;
    }
    memcpy(output, version.ptr + 5U, 3U);
    output[3] = 0;
    return 0;
}

/* HAProxy keeps the scheme and authority in the URI of every HTTP/2 and HTTP/3
 * request and of an HTTP/1 request in absolute form. Rules expect the path, as
 * on every other host, so REQUEST_FILENAME must not start with "http://". */
static char *haproxy_modsecurity_htx_dup_request_target(const struct htx_sl *sl)
{
    struct ist uri = htx_sl_req_uri(sl);

    if (sl->flags & HTX_SL_F_HAS_SCHM) {
        struct http_uri_parser parser = http_uri_parser_init(uri);
        struct ist path = http_parse_path(&parser);

        if (path.len == 0U) {
            uri = sl->info.req.meth == HTTP_METH_OPTIONS ? ist("*") : ist("/");
        } else if (path.ptr[0] != '/') {
            /* "http://host?query" has an empty path, which stands for "/". */
            char *target = calloc(path.len + 2U, 1U);

            if (target != NULL) {
                target[0] = '/';
                memcpy(target + 1, path.ptr, path.len);
            }
            return target;
        } else {
            uri = path;
        }
    }
    return haproxy_modsecurity_htx_dup_ist(uri, HAPROXY_MODSECURITY_HTX_MAX_URI_BYTES);
}

static int haproxy_modsecurity_htx_capture_request_headers(
    struct filter *filter, const struct http_msg *msg)
{
    struct haproxy_modsecurity_htx_filter_context *ctx = filter->ctx;
    const struct htx *htx;
    const struct htx_sl *sl;
    struct ist method;
    struct ist uri;

    if (!ctx || !msg || !msg->chn) {
        return -1;
    }
    htx = htxbuf(&msg->chn->buf);
    sl = http_get_stline(htx);
    if (!sl) {
        return -1;
    }
    uri = htx_sl_req_uri(sl);
    if (uri.len > HAPROXY_MODSECURITY_HTX_MAX_URI_BYTES) {
        ctx->lifecycle.error = (haproxy_modsecurity_decision){
            .disruptive = 1,
            .status = 414,
            .phase = 1,
            .error_class = MSCONNECTOR_TRANSACTION_ERROR_PROTOCOL,
            .action = "error"
        };
        return -1;
    }
    if (haproxy_modsecurity_htx_copy_headers(htx, &ctx->request.headers) != 0) {
        return -1;
    }
    if (haproxy_modsecurity_htx_request_version(htx_sl_req_vsn(sl),
            ctx->request.http_version) != 0) {
        haproxy_modsecurity_htx_request_snapshot_free(ctx);
        return -1;
    }
    method = htx_sl_req_meth(sl);
    ctx->request.method = haproxy_modsecurity_htx_dup_ist(method,
        HAPROXY_MODSECURITY_HTX_MAX_METHOD_BYTES);
    ctx->request.uri = haproxy_modsecurity_htx_dup_request_target(sl);
    if (!ctx->request.method || !ctx->request.uri) {
        haproxy_modsecurity_htx_request_snapshot_free(ctx);
        return -1;
    }
    return 0;
}

/* Use the active frontend stream's actual socket metadata.  This must not
 * synthesize a loopback address or a nominal port when HAProxy cannot supply
 * a real peer/local endpoint: the Common mapper treats both endpoints as
 * required transaction metadata. */
static int haproxy_modsecurity_htx_capture_request_endpoints(
    const struct stream *s, haproxy_modsecurity_request *request,
    char client_address[INET6_ADDRSTRLEN],
    char server_address[INET6_ADDRSTRLEN])
{
    const struct sockaddr_storage *client_endpoint;
    const struct sockaddr_storage *server_endpoint;
    int client_family;
    int server_family;

    if (!s || !s->scf || !request || !client_address || !server_address) {
        return -1;
    }
    client_endpoint = sc_src(s->scf);
    server_endpoint = sc_dst(s->scf);
    if (!client_endpoint || !server_endpoint) {
        return -1;
    }
    client_family = addr_to_str(client_endpoint, client_address,
        INET6_ADDRSTRLEN);
    server_family = addr_to_str(server_endpoint, server_address,
        INET6_ADDRSTRLEN);
    /* addr_to_str preserves HAProxy's supported Internet and UNIX endpoint
     * families.  Reject only conversion failure/unknown families; replacing a
     * valid UNIX endpoint with an invented IP would violate the same
     * invariant. */
    if (client_family <= 0 || server_family <= 0) {
        return -1;
    }

    request->client_ip = client_address;
    request->client_port = get_host_port(client_endpoint);
    request->server_ip = server_address;
    request->server_port = get_host_port(server_endpoint);
    return 0;
}

static int haproxy_modsecurity_htx_begin_request(
    struct stream *s, struct filter *filter)
{
    struct haproxy_modsecurity_htx_filter_context *ctx = filter->ctx;
    struct haproxy_modsecurity_htx_filter_config *config = FLT_CONF(filter);
    haproxy_modsecurity_request request;
    haproxy_modsecurity_decision decision;
    char client_address[INET6_ADDRSTRLEN];
    char server_address[INET6_ADDRSTRLEN];
    int rc;

    if (!ctx || !config || !config->engine || !ctx->request.method ||
        !ctx->request.uri || !ctx->request.http_version[0]) {
        return -1;
    }
    memset(&request, 0, sizeof(request));
    request.request_id = ctx->lifecycle.transaction_id;
    request.method = ctx->request.method;
    request.uri = ctx->request.uri;
    request.http_version = ctx->request.http_version;
    request.headers = ctx->request.headers.items;
    request.header_count = ctx->request.headers.count;
    if (haproxy_modsecurity_htx_capture_request_endpoints(s, &request,
            client_address, server_address) != 0) {
        return -1;
    }
    rc = haproxy_modsecurity_transaction_begin_request_with_profile(
        config->engine, &request, "haproxy-htx", &decision,
        &ctx->transaction);
    haproxy_modsecurity_htx_request_snapshot_free(ctx);
    if (rc != 0) {
        ctx->lifecycle.error = decision;
        return -1;
    }
    haproxy_modsecurity_htx_report_decision("request", ctx, &decision);
    if (ctx->lifecycle.fail_closed) { return -1; }
    /* P1 is precommit. Translate validated deny and redirect decisions;
     * unsupported disruptive shapes fail closed. */
    if (decision.disruptive &&
        !haproxy_modsecurity_htx_apply_precommit_decision_or_fail_closed(s, ctx,
            &decision, "request disruptive decision")) { return -1; }
    return 0;
}

static int haproxy_modsecurity_htx_append_data(
    struct haproxy_modsecurity_htx_filter_context *ctx, struct ist value,
    haproxy_modsecurity_htx_append_body_chunk append_body_chunk,
    uint64_t *body_bytes_seen)
{
    haproxy_modsecurity_decision decision;

    /* `value.ptr` is borrowed from HAProxy's current HTX buffer. */
    if (value.len > UINT_MAX ||
        (append_body_chunk == &haproxy_modsecurity_transaction_append_request_body_chunk &&
         *body_bytes_seen > (uint64_t)SIZE_MAX - value.len)) {
        ctx->lifecycle.error.error_class = MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR;
        ctx->lifecycle.error.body_limit = 0;
        ctx->lifecycle.error.phase = haproxy_modsecurity_htx_error_phase(ctx);
        return -1;
    }
    if (append_body_chunk(ctx->transaction, (const unsigned char *)value.ptr,
            (unsigned int)value.len, &decision) != 0) {
        ctx->lifecycle.error = decision;
        return -1;
    }
    *body_bytes_seen = msconnector_transaction_counter_add(
        *body_bytes_seen, value.len);
    return 0;
}

static int haproxy_modsecurity_htx_append_payload(
    struct filter *filter, const struct http_msg *msg, unsigned int offset, unsigned int len,
    haproxy_modsecurity_htx_append_body_chunk append_body_chunk,
    uint64_t *body_bytes_seen)
{
    struct haproxy_modsecurity_htx_filter_context *ctx = filter->ctx;
    struct htx *htx;
    struct htx_ret found;
    unsigned int remaining = len;

    if (!ctx || !ctx->transaction || !msg || !msg->chn || !append_body_chunk ||
            !body_bytes_seen) {
        return -1;
    }
    htx = htxbuf(&msg->chn->buf);
    found = htx_find_offset(htx, offset);
    offset = found.ret;
    for (const struct htx_blk *blk = found.blk; blk;
            blk = htx_get_next_blk(htx, blk)) {
        enum htx_blk_type type;
        uint32_t block_size;

        if (remaining == 0U) {
            break;
        }
        type = htx_get_blk_type(blk);
        block_size = htx_get_blksz(blk);

        if (type == HTX_BLK_UNUSED) {
            continue;
        }
        if (type != HTX_BLK_DATA) {
            if (offset != 0U || block_size > remaining) {
                return -1;
            }
            remaining -= block_size;
            offset = 0U;
            continue;
        }
        {
            struct ist value = htx_get_blk_value(htx, blk);

            if (offset > value.len) {
                return -1;
            }
            value = istadv(value, offset);
            if (value.len > remaining) {
                value = isttrim(value, remaining);
            }
            if (haproxy_modsecurity_htx_append_data(ctx, value,
                    append_body_chunk, body_bytes_seen) != 0) {
                return -1;
            }
            remaining -= (unsigned int)value.len;
        }
        offset = 0U;
    }
    return remaining == 0U ? 0 : -1;
}

static int haproxy_modsecurity_htx_append_request_payload(
    struct filter *filter, const struct http_msg *msg, unsigned int offset, unsigned int len)
{
    return haproxy_modsecurity_htx_append_payload(
        filter, msg, offset, len,
        haproxy_modsecurity_transaction_append_request_body_chunk,
        &((struct haproxy_modsecurity_htx_filter_context *)filter->ctx)->request.payload_bytes_seen);
}

static int haproxy_modsecurity_htx_process_response_headers(
    struct stream *s, struct filter *filter, const struct http_msg *msg)
{
    struct haproxy_modsecurity_htx_filter_context *ctx = filter->ctx;
    struct haproxy_modsecurity_htx_owned_headers headers;
    const struct htx *htx;
    const struct htx_sl *sl;
    char protocol[sizeof("HTTP/1.1")];
    haproxy_modsecurity_response response;
    haproxy_modsecurity_decision decision;
    int rc;

    if (!ctx || !ctx->transaction || !msg || !msg->chn) {
        return -1;
    }
    htx = htxbuf(&msg->chn->buf);
    sl = http_get_stline(htx);
    if (!sl || haproxy_modsecurity_htx_copy_headers(htx, &headers) != 0) {
        return -1;
    }
    /* Rules see the protocol of the client, not the one of the backend. */
    (void)snprintf(protocol, sizeof(protocol), "HTTP/%s", ctx->request.http_version);
    memset(&response, 0, sizeof(response));
    response.status = s && s->txn && s->txn->status > 0 ? s->txn->status : 200;
    response.protocol = protocol;
    response.headers = headers.items;
    response.header_count = headers.count;
    rc = haproxy_modsecurity_transaction_process_response_headers(
        ctx->transaction, &response, &decision);
    haproxy_modsecurity_htx_owned_headers_free(&headers);
    if (rc != 0) {
        ctx->lifecycle.error = decision;
        return -1;
    }
    ctx->response.headers_seen = 1;
    ctx->response.original_status = response.status;
    haproxy_modsecurity_htx_report_decision("response-header", ctx, &decision);
    if (ctx->lifecycle.fail_closed) { return -1; }
    /* P3 remains precommit: translate validated deny or redirect replies,
     * and fail closed for unsupported disruptive shapes. */
    if (decision.disruptive &&
        !haproxy_modsecurity_htx_apply_precommit_decision_or_fail_closed(s, ctx,
            &decision, "response-header disruptive decision")) { return -1; }
    return 0;
}

static int haproxy_modsecurity_htx_companion_result_is_forwardable(
    const msconnector_response_companion_result *result)
{
    return result != NULL && result->success == 1 &&
        (result->decision == MSCONNECTOR_DECISION_KIND_ALLOW ||
         result->decision == MSCONNECTOR_DECISION_KIND_LOG_ONLY);
}

static int haproxy_modsecurity_htx_companion_record_precommit_outcome(
    struct haproxy_modsecurity_htx_filter_context *ctx,
    msconnector_decision_action action, int visible_status)
{
    msconnector_response_companion_result result;
    msconnector_error error;
    int ok;

    if (ctx == NULL || !ctx->companion.client.claimed) {
        return 0;
    }
    memset(&result, 0, sizeof(result));
    msconnector_error_init(&error);
    ok = msconnector_response_companion_client_outcome(
        &ctx->companion.client, action, visible_status, 0, &result,
        &error);
    haproxy_modsecurity_htx_companion_result_reset(&result);
    if (ok == 1) {
        memset(&result, 0, sizeof(result));
        msconnector_error_init(&error);
        ok = msconnector_response_companion_client_release(
            &ctx->companion.client, &result, &error);
        haproxy_modsecurity_htx_companion_result_reset(&result);
        if (ok == 1) {
            msconnector_error_init(&error);
            ok = msconnector_response_companion_client_close(
                &ctx->companion.client, &error);
            ctx->companion.terminal = 1;
            ctx->companion.terminal_result = ok == 1;
            return ctx->companion.terminal_result;
        }
    }
    {
        const int cleanup_ok = haproxy_modsecurity_htx_companion_cancel_and_close(ctx, &error);
        return ok == 1 && cleanup_ok == 1;
    }
}

static int haproxy_modsecurity_htx_companion_record_terminal_outcome(
    struct haproxy_modsecurity_htx_filter_context *ctx,
    msconnector_decision_action action, int visible_status,
    int connection_aborted, int record_host_action)
{
    msconnector_response_companion_result result;
    msconnector_error error;
    int ok;

    if (ctx == NULL || !ctx->companion.client.claimed ||
        !ctx->companion.client.response_eos) {
        return 0;
    }
    /* OUTCOME records an actual host translation of a disruptive decision.
     * Allow and ordinary log-only results have no host action; emitting an
     * OUTCOME for them is rejected by the Runtime, so their normal terminal
     * sequence is EOS -> RELEASE. */
    ok = 1;
    if (record_host_action) {
        memset(&result, 0, sizeof(result));
        msconnector_error_init(&error);
        ok = msconnector_response_companion_client_outcome(
            &ctx->companion.client, action, visible_status,
            connection_aborted, &result, &error);
        haproxy_modsecurity_htx_companion_result_reset(&result);
    }
    if (ok == 1) {
        memset(&result, 0, sizeof(result));
        msconnector_error_init(&error);
        ok = msconnector_response_companion_client_release(
            &ctx->companion.client, &result, &error);
        haproxy_modsecurity_htx_companion_result_reset(&result);
    }
    if (ok != 1) {
        haproxy_modsecurity_htx_companion_cancel_and_close(ctx, &error);
        return 0;
    }
    msconnector_error_init(&error);
    ok = msconnector_response_companion_client_close(
        &ctx->companion.client, &error);
    ctx->companion.terminal = 1;
    ctx->companion.terminal_result = ok == 1;
    return ctx->companion.terminal_result;
}

static int haproxy_modsecurity_htx_companion_open_and_claim(
    struct stream *s, const struct haproxy_modsecurity_htx_filter_config *config,
    struct haproxy_modsecurity_htx_filter_context *ctx)
{
    msconnector_response_companion_result result;
    msconnector_error error;
    int ok;

    if (s == NULL || config == NULL || ctx == NULL ||
        !haproxy_modsecurity_htx_companion_enabled(config) ||
        haproxy_modsecurity_htx_copy_response_handle(s, ctx) != 0 ||
        !ctx->response.handle_present) {
        return 0;
    }
    memset(&result, 0, sizeof(result));
    msconnector_error_init(&error);
    ok = msconnector_response_companion_client_open(&ctx->companion.client,
        config->response_companion_socket,
        config->response_companion_timeout_ms, config->response_companion_uid,
        config->response_companion_gid, &error);
    if (ok == 1) {
        ok = msconnector_response_companion_client_claim(
            &ctx->companion.client, ctx->response.handle, &result,
            &error);
    }
    haproxy_modsecurity_htx_companion_result_reset(&result);
    if (ok != 1) {
        haproxy_modsecurity_htx_companion_cancel_and_close(ctx, &error);
    }
    return ok == 1;
}

static int haproxy_modsecurity_htx_companion_commit(
    struct haproxy_modsecurity_htx_filter_context *ctx)
{
    msconnector_response_companion_result result;
    msconnector_error error;
    int ok;

    if (ctx == NULL || !ctx->companion.client.claimed) {
        return 0;
    }
    memset(&result, 0, sizeof(result));
    msconnector_error_init(&error);
    ok = msconnector_response_companion_client_commit(
        &ctx->companion.client, 1, 0, &result, &error) == 1 &&
        haproxy_modsecurity_htx_companion_result_is_forwardable(&result);
    haproxy_modsecurity_htx_companion_result_reset(&result);
    if (ok != 1) {
        haproxy_modsecurity_htx_companion_cancel_and_close(ctx, &error);
    }
    return ok == 1;
}

static int haproxy_modsecurity_htx_process_companion_response_headers(
    struct stream *s, struct filter *filter, const struct http_msg *msg)
{
    struct haproxy_modsecurity_htx_filter_context *ctx = filter->ctx;
    const struct haproxy_modsecurity_htx_filter_config *config = FLT_CONF(filter);
    struct haproxy_modsecurity_htx_owned_headers headers;
    msconnector_header *common_headers = NULL;
    const struct htx *htx;
    const struct htx_sl *sl;
    struct ist protocol;
    char *protocol_copy = NULL;
    msconnector_response response;
    msconnector_response_companion_result result;
    msconnector_error error;
    haproxy_modsecurity_decision host_decision;
    msconnector_decision_action host_action;
    int status;
    int ok;

    if (ctx == NULL || config == NULL || msg == NULL || msg->chn == NULL ||
        !ctx->companion.mode || !ctx->request.finished ||
        !haproxy_modsecurity_htx_companion_open_and_claim(s, config, ctx)) {
        return haproxy_modsecurity_htx_fail_closed_precommit(s, ctx,
            "response-companion claim");
    }
    htx = htxbuf(&msg->chn->buf);
    sl = http_get_stline(htx);
    memset(&headers, 0, sizeof(headers));
    if (sl == NULL || haproxy_modsecurity_htx_copy_headers(htx, &headers) != 0 ||
        haproxy_modsecurity_htx_copy_common_headers(&headers, &common_headers) != 0) {
        haproxy_modsecurity_htx_owned_headers_free(&headers);
        free(common_headers);
        return haproxy_modsecurity_htx_fail_closed_precommit(s, ctx,
            "response-companion response headers");
    }
    protocol = htx_sl_res_vsn(sl);
    protocol_copy = haproxy_modsecurity_htx_dup_ist(protocol,
        HAPROXY_MODSECURITY_HTX_MAX_PROTOCOL_BYTES);
    if (protocol_copy == NULL) {
        haproxy_modsecurity_htx_owned_headers_free(&headers);
        free(common_headers);
        return haproxy_modsecurity_htx_fail_closed_precommit(s, ctx,
            "response-companion response version");
    }
    memset(&response, 0, sizeof(response));
    response.status = s != NULL && s->txn != NULL && s->txn->status > 0 ?
        s->txn->status : 200;
    response.http_version = protocol_copy;
    response.headers = common_headers;
    response.header_count = headers.count;
    memset(&result, 0, sizeof(result));
    msconnector_error_init(&error);
    ok = msconnector_response_companion_client_response_headers(
        &ctx->companion.client, &response, &result, &error);
    free(protocol_copy);
    haproxy_modsecurity_htx_owned_headers_free(&headers);
    free(common_headers);
    if (ok != 1 || result.success != 1) {
        haproxy_modsecurity_htx_companion_result_reset(&result);
        return haproxy_modsecurity_htx_fail_closed_precommit(s, ctx,
            "response-companion phase-3");
    }
    ctx->response.headers_seen = 1;
    if (haproxy_modsecurity_htx_companion_result_is_forwardable(&result)) {
        haproxy_modsecurity_htx_companion_result_reset(&result);
        return 0;
    }

    if (result.decision == MSCONNECTOR_DECISION_KIND_ERROR ||
            result.decision == MSCONNECTOR_DECISION_KIND_UNSUPPORTED) {
        haproxy_modsecurity_htx_companion_result_reset(&result);
        return haproxy_modsecurity_htx_fail_closed_precommit(s, ctx,
            "response-companion technical phase-3 failure");
    }
    memset(&host_decision, 0, sizeof(host_decision));
    host_decision.disruptive = 1;
    host_decision.phase = 3;
    if (result.decision == MSCONNECTOR_DECISION_KIND_REDIRECT) {
        size_t length = 0U;
        host_decision.status = (int)result.status;
        (void)snprintf(host_decision.action, sizeof(host_decision.action), "redirect");
        if (haproxy_modsecurity_redirect_url_length(result.redirect_url,
                sizeof(host_decision.redirect_url), &length)) {
            memcpy(host_decision.redirect_url, result.redirect_url, length + 1U);
        }
        host_action = MSCONNECTOR_DECISION_ACTION_REDIRECT;
    } else {
        host_decision.status = result.decision == MSCONNECTOR_DECISION_KIND_DENY &&
            msconnector_block_status_is_allowed((int)result.status) ? (int)result.status : 503;
        (void)snprintf(host_decision.action, sizeof(host_decision.action), "deny");
        host_action = MSCONNECTOR_DECISION_ACTION_DENY;
    }
    status = host_decision.status;
    /* The result owns its URL. The local native-shaped decision owns the copy
     * through host translation and only then records OUTCOME before RELEASE. */
    haproxy_modsecurity_htx_companion_result_reset(&result);
    if (haproxy_modsecurity_htx_apply_precommit_decision_or_fail_closed(s, ctx,
            &host_decision, "response-companion disruptive phase-3")) {
        ctx->response.headers_committed = 1;
        if (!haproxy_modsecurity_htx_companion_record_precommit_outcome(ctx,
                host_action, status)) {
            haproxy_modsecurity_htx_fail_closed_postcommit(s, ctx,
                "response-companion precommit outcome acknowledgement");
            return -1;
        }
        return 1;
    }
    return -1;
}

static int haproxy_modsecurity_htx_send_companion_response_chunk(
    struct haproxy_modsecurity_htx_filter_context *ctx,
    const char *data, size_t data_size)
{
    while (data_size != 0U) {
        msconnector_response_companion_result result;
        msconnector_error error;
        size_t chunk_size = data_size;

        if (chunk_size > MSCONNECTOR_RESPONSE_COMPANION_TRANSPORT_MAX_BODY_CHUNK) {
            chunk_size = MSCONNECTOR_RESPONSE_COMPANION_TRANSPORT_MAX_BODY_CHUNK;
        }
        memset(&result, 0, sizeof(result));
        msconnector_error_init(&error);
        if (msconnector_response_companion_client_body_chunk(
                &ctx->companion.client,
                (const unsigned char *)data, chunk_size, &result, &error) != 1 ||
            !haproxy_modsecurity_htx_companion_result_is_forwardable(&result)) {
            haproxy_modsecurity_htx_companion_result_reset(&result);
            return -1;
        }
        haproxy_modsecurity_htx_companion_result_reset(&result);
        data += chunk_size;
        data_size -= chunk_size;
    }
    return 0;
}

static int haproxy_modsecurity_htx_append_companion_response_block(
    struct haproxy_modsecurity_htx_filter_context *ctx,
    const struct htx *htx, const struct htx_blk *blk, unsigned int *offset,
    unsigned int *remaining)
{
    enum htx_blk_type type = htx_get_blk_type(blk);
    uint32_t block_size = htx_get_blksz(blk);

    if (type == HTX_BLK_UNUSED) {
        return 0;
    }
    if (type == HTX_BLK_DATA) {
        struct ist value = htx_get_blk_value(htx, blk);
        size_t data_size;

        if (*offset > value.len) {
            return -1;
        }
        value = istadv(value, *offset);
        if (value.len > *remaining) {
            value = isttrim(value, *remaining);
        }
        data_size = value.len;
        if (haproxy_modsecurity_htx_send_companion_response_chunk(ctx,
                value.ptr, value.len) != 0) {
            return -1;
        }
        *remaining -= (unsigned int)data_size;
    } else {
        if (*offset != 0U || block_size > *remaining) {
            return -1;
        }
        *remaining -= block_size;
    }
    *offset = 0U;
    return 0;
}

static int haproxy_modsecurity_htx_append_companion_response_payload(
    struct filter *filter, const struct http_msg *msg, unsigned int offset,
    unsigned int len)
{
    struct haproxy_modsecurity_htx_filter_context *ctx = filter->ctx;
    struct htx *htx;
    const struct htx_blk *blk;
    struct htx_ret found;
    unsigned int remaining = len;

    if (ctx == NULL || !ctx->companion.client.claimed || msg == NULL ||
        msg->chn == NULL) {
        return -1;
    }
    htx = htxbuf(&msg->chn->buf);
    found = htx_find_offset(htx, offset);
    blk = found.blk;
    offset = found.ret;
    while (blk != NULL && remaining != 0U) {
        if (haproxy_modsecurity_htx_append_companion_response_block(ctx, htx,
                blk, &offset, &remaining) != 0) {
            return -1;
        }
        blk = htx_get_next_blk(htx, blk);
    }
    return remaining == 0U ? 0 : -1;
}

static int haproxy_modsecurity_htx_append_response_payload(
    struct filter *filter, const struct http_msg *msg, unsigned int offset, unsigned int len)
{
    return haproxy_modsecurity_htx_append_payload(
        filter, msg, offset, len,
        haproxy_modsecurity_transaction_append_response_body_chunk,
        &((struct haproxy_modsecurity_htx_filter_context *)filter->ctx)->response.payload_bytes_seen);
}

static void haproxy_modsecurity_htx_report_companion_intervention(
    const struct haproxy_modsecurity_htx_filter_context *ctx,
    const msconnector_response_companion_result *result,
    msconnector_decision_action actual_action)
{
    if (result->body_limit) {
        ha_warning("modsecurity-htx: response-companion phase-4 native body-limit intervention; transaction_id=%s requested=%s host_action=%s body_limit=1\n",
            ctx->lifecycle.transaction_id[0] ? ctx->lifecycle.transaction_id : "unavailable",
            msconnector_decision_kind_name(result->decision),
            msconnector_decision_action_name(actual_action));
    } else {
        ha_warning("modsecurity-htx: response-companion phase-4 intervention; transaction_id=%s rule_id=%s requested=%s host_action=%s\n",
            ctx->lifecycle.transaction_id[0] ? ctx->lifecycle.transaction_id : "unavailable",
            result->rule_id != NULL ? result->rule_id : "unavailable",
            msconnector_decision_kind_name(result->decision),
            msconnector_decision_action_name(actual_action));
    }
}

static int haproxy_modsecurity_htx_finish_companion_response(
    struct stream *s, struct filter *filter, struct http_msg *msg,
    struct haproxy_modsecurity_htx_filter_context *ctx)
{
    const struct haproxy_modsecurity_htx_filter_config *config = FLT_CONF(filter);
    msconnector_response_companion_result result;
    msconnector_error error;
    msconnector_decision_action actual_action;
    msconnector_late_intervention_policy policy;
    msconnector_late_intervention_action late_action;
    int visible_status;
    int connection_aborted = 0;
    int record_host_action = 0;
    int strict_mode;

    if (ctx->lifecycle.disabled) {
        unregister_data_filter(s, msg->chn, filter);
        return 1;
    }
    if (ctx->response.finished) {
        haproxy_modsecurity_htx_fail_closed_postcommit(s, ctx,
            "duplicate response-companion body eos");
        unregister_data_filter(s, msg->chn, filter);
        return -1;
    }
    if (!ctx->response.headers_seen ||
        !ctx->companion.client.claimed) {
        haproxy_modsecurity_htx_fail_closed_postcommit(s, ctx,
            "response-companion body eos without response phase");
        unregister_data_filter(s, msg->chn, filter);
        return -1;
    }
    ctx->response.finished = 1;
    memset(&result, 0, sizeof(result));
    msconnector_error_init(&error);
    if (msconnector_response_companion_client_body_eos(
            &ctx->companion.client, &result, &error) != 1 || result.success != 1) {
        haproxy_modsecurity_htx_companion_result_reset(&result);
        haproxy_modsecurity_htx_fail_closed_postcommit(s, ctx,
            "response-companion phase-4 eos");
        unregister_data_filter(s, msg->chn, filter);
        return -1;
    }
    visible_status = s != NULL && s->txn != NULL && s->txn->status > 0 ?
        s->txn->status : 200;
    if (haproxy_modsecurity_htx_companion_result_is_forwardable(&result)) {
        actual_action = result.decision == MSCONNECTOR_DECISION_KIND_LOG_ONLY ?
            MSCONNECTOR_DECISION_ACTION_LOG_ONLY :
            MSCONNECTOR_DECISION_ACTION_ALLOW;
    } else if (result.decision == MSCONNECTOR_DECISION_KIND_ERROR ||
        result.decision == MSCONNECTOR_DECISION_KIND_UNSUPPORTED) {
        haproxy_modsecurity_htx_companion_result_reset(&result);
        haproxy_modsecurity_htx_fail_closed_postcommit(s, ctx,
            "response-companion terminal failure");
        unregister_data_filter(s, msg->chn, filter);
        return -1;
    } else if (result.body_limit) {
        /* Native Reject remains enforcement in every optional P4 mode.  The
         * authenticated MRC1 classification is never inferred from status or
         * a missing rule identifier. */
        actual_action = MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION;
        connection_aborted = 1;

    } else if (config != NULL && config->common_config.phase4_mode == MSCONNECTOR_PHASE4_MODE_OFF) {
        actual_action = MSCONNECTOR_DECISION_ACTION_ALLOW;
        connection_aborted = 0;
        record_host_action = 0;
    } else {
        strict_mode = config != NULL && config->common_config.phase4_mode ==
            MSCONNECTOR_PHASE4_MODE_STRICT;
        msconnector_late_intervention_policy_init(&policy);
        late_action = msconnector_late_intervention_resolve(&policy, 1, 1,
            strict_mode);
        actual_action = late_action == MSCONNECTOR_LATE_INTERVENTION_LOG_ONLY ?
            MSCONNECTOR_DECISION_ACTION_LOG_ONLY :
            MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION;
        connection_aborted = actual_action ==
            MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION;
        record_host_action = 1;

    }
    /* A shutdown request is not a transport observation.  Stop the affected
     * stream without reporting connection_aborted through OUTCOME. */
    if (connection_aborted) {
        /* Clean enforcement requires successful EOS RELEASE and close.
         * abort_context() alone discards that result, so check it before
         * reporting a successful policy intervention.  No OUTCOME is sent:
         * the shutdown request still is not a transport observation. */
        if (!haproxy_modsecurity_htx_companion_cancel_and_close(ctx, NULL)) {
            haproxy_modsecurity_htx_companion_result_reset(&result);
            haproxy_modsecurity_htx_fail_closed_postcommit(s, ctx,
                "response-companion terminal cleanup");
            unregister_data_filter(s, msg->chn, filter);
            return -1;
        }
        haproxy_modsecurity_htx_report_companion_intervention(ctx, &result,
            actual_action);
        haproxy_modsecurity_htx_companion_result_reset(&result);
        haproxy_modsecurity_htx_abort_context(ctx);
        ctx->lifecycle.fail_closed = 1;
        haproxy_modsecurity_htx_abort_response_stream(s);
        unregister_data_filter(s, msg->chn, filter);
        return -1;
    }
    if (!haproxy_modsecurity_htx_companion_record_terminal_outcome(ctx,
            actual_action, visible_status, 0, record_host_action)) {
        haproxy_modsecurity_htx_companion_result_reset(&result);
        haproxy_modsecurity_htx_fail_closed_postcommit(s, ctx,
            "response-companion terminal cleanup");
        unregister_data_filter(s, msg->chn, filter);
        return -1;
    }
    if (record_host_action) {
        haproxy_modsecurity_htx_report_companion_intervention(ctx, &result,
            actual_action);
    }
    haproxy_modsecurity_htx_companion_result_reset(&result);
    unregister_data_filter(s, msg->chn, filter);
    return 1;
}

static void haproxy_modsecurity_htx_close_events(
    struct haproxy_modsecurity_htx_filter_config *config)
{
    if (!msconnector_event_file_close(&config->events_file, &config->events_error)) {
        ha_alert("modsecurity-htx: events-file close or prior sink failure\n");
    }
    if (config->events_lock_initialized) {
        (void)pthread_mutex_destroy(&config->events_lock);
        config->events_lock_initialized = 0;
    }
    free(config->events_path);
    config->events_path = NULL;
}

/* Create the engine and load the rules; the alert names the faulty rule. */
static int haproxy_modsecurity_htx_load_engine(
    struct haproxy_modsecurity_htx_filter_config *config)
{
    haproxy_modsecurity_engine_config engine_config;
    haproxy_modsecurity_decision decision;

    if (!config->rules_file || config->rules_file[0] == '\0') {
        ha_alert("modsecurity-htx: rules-file is required without response-companion-socket\n");
        return -1;
    }
    memset(&engine_config, 0, sizeof(engine_config));
    engine_config.connector_info = "HAProxy native HTX streaming overlay";
    engine_config.common_config = config->common_config;
    engine_config.rules_file = config->rules_file;
    if (haproxy_modsecurity_engine_create(&engine_config, &config->engine, &decision) != 0) {
        ha_alert("modsecurity-htx: failed to initialize the ModSecurity engine: %s\n",
            decision.log_message);
        return -1;
    }
    return 0;
}

static int haproxy_modsecurity_htx_filter_check(struct proxy *px, struct flt_conf *fconf)
{
    struct haproxy_modsecurity_htx_filter_config *config = fconf->conf;
    const struct flt_conf *previous;

    /* Filters run in the order of their declaration. Behind the compression
     * filter, Phase 4 would get compressed bytes and rules would not match. */
    list_for_each_entry(previous, &px->filter_configs, list) {
        if (previous == fconf) {
            break;
        }
        if (previous->id == http_comp_flt_id) {
            ha_alert("modsecurity-htx: %s '%s': declare 'filter modsecurity-htx' "
                "before 'filter compression'\n", proxy_type_str(px), px->id);
            return 1;
        }
    }
    /* "haproxy -c" does not call the init callback. Load the rules here as
     * well, so that the configuration check reports a broken rules file. */
    if (!(global.mode & MODE_CHECK) || !config ||
        haproxy_modsecurity_htx_companion_enabled(config)) {
        return 0;
    }
    if (haproxy_modsecurity_htx_load_engine(config) != 0) {
        return 1;
    }
    haproxy_modsecurity_engine_destroy(config->engine);
    config->engine = NULL;
    return 0;
}

static int haproxy_modsecurity_htx_filter_init(struct proxy *px, struct flt_conf *fconf)
{
    struct haproxy_modsecurity_htx_filter_config *config = fconf->conf;

    if (!config) {
        ha_alert("modsecurity-htx: filter configuration is required\n");
        return -1;
    }
    if (config->require_complete_request &&
        (!(px->options & PR_O_WREQ_BODY) ||
         haproxy_modsecurity_htx_companion_enabled(config))) {
        ha_alert("modsecurity-htx: request-body-mode buffered requires option http-buffer-request and the direct rules-file route\n");
        return -1;
    }
    if (config->events_path != NULL) {
        int fd = -1;
        if (pthread_mutex_init(&config->events_lock, NULL) != 0) { return -1; }
        config->events_lock_initialized = 1;
        if (!msconnector_open_private_event_file(config->events_path, &fd)) {
            ha_alert("modsecurity-htx: events-file is not a secure private event file\n");
            haproxy_modsecurity_htx_close_events(config);
            return -1;
        }
        config->events_file = fdopen(fd, "a");
        if (config->events_file == NULL) {
            (void)close(fd); haproxy_modsecurity_htx_close_events(config); return -1;
        }
    }
    if (haproxy_modsecurity_htx_companion_enabled(config)) {
        fconf->flags |= FLT_CFG_FL_HTX;
        return 0;
    }
    if (haproxy_modsecurity_htx_load_engine(config) != 0) {
        haproxy_modsecurity_htx_close_events(config);
        return -1;
    }
    if (global.tune.bufsize < (int)HAPROXY_MODSECURITY_HTX_HOLD_BUFSIZE) {
        ha_warning("modsecurity-htx: tune.bufsize %d is too small to hold every response of up to %u bytes for Phase 4; set it to at least %u\n",
            global.tune.bufsize, MSCONNECTOR_RESPONSE_HOLD_LIMIT,
            HAPROXY_MODSECURITY_HTX_HOLD_BUFSIZE);
    }
    fconf->flags |= FLT_CFG_FL_HTX;
    return 0;
}

static void haproxy_modsecurity_htx_filter_deinit(struct proxy *px, struct flt_conf *fconf)
{
    struct haproxy_modsecurity_htx_filter_config *config = fconf ? fconf->conf : NULL;

    (void)px;
    if (!config) {
        return;
    }
    if (config->engine != NULL) {
        haproxy_modsecurity_engine_destroy(config->engine);
    }
    haproxy_modsecurity_htx_close_events(config);
    free(config->rules_file);
    free(config->response_companion_socket);
    free(config);
    fconf->conf = NULL;
}

static int haproxy_modsecurity_htx_filter_attach(struct stream *s, struct filter *filter)
{
    struct haproxy_modsecurity_htx_filter_context *ctx;
    struct haproxy_modsecurity_htx_filter_config *config;

    (void)s;
    config = FLT_CONF(filter);
    ctx = calloc(1U, sizeof(*ctx));
    if (!ctx || !config) {
        free(ctx);
        return -1;
    }
    ctx->config = config;
    ctx->companion.mode =
        haproxy_modsecurity_htx_companion_enabled(config);
    filter->ctx = ctx;
    return 1;
}

static void haproxy_modsecurity_htx_filter_detach(struct stream *s, struct filter *filter)
{
    struct haproxy_modsecurity_htx_filter_context *ctx = filter ? filter->ctx : NULL;

    (void)s;
    if (!ctx) {
        return;
    }
    haproxy_modsecurity_htx_abort_context(ctx);
    free(ctx);
    filter->ctx = NULL;
}

/* Nothing of a held response has left HAProxy, so every P4 decision still
 * selects the status that the client receives. */
static void haproxy_modsecurity_htx_apply_held_decision(
    struct stream *s, struct haproxy_modsecurity_htx_filter_context *ctx,
    const haproxy_modsecurity_decision *decision)
{
    haproxy_modsecurity_htx_report_decision("response-body", ctx, decision);
    if (ctx->lifecycle.fail_closed) {
        (void)haproxy_modsecurity_htx_fail_closed_precommit(s, ctx,
            "response event sink");
    } else if (decision->disruptive) {
        (void)haproxy_modsecurity_htx_apply_precommit_decision_or_fail_closed(
            s, ctx, decision, "response-body disruptive decision");
    } else if (haproxy_modsecurity_transaction_set_response_commit_state(
                ctx->transaction, 1, 0) != 0 ||
            haproxy_modsecurity_htx_finish_context(ctx) != 0) {
        (void)haproxy_modsecurity_htx_fail_closed_precommit(s, ctx,
            "held response completion");
    } else {
        ctx->response.headers_committed = 1;
    }
}

/* A backend can end its response by closing the connection. HAProxy's QUIC mux
 * then resets the stream and drops queued bytes when a filter has seen the
 * payload. An explicit end of message lets the client receive all of it. */
static void haproxy_modsecurity_htx_mark_quic_response_end(
    const struct stream *s, const struct http_msg *msg)
{
    const struct connection *connection =
        s->scf != NULL && s->scf->sedesc != NULL ? sc_conn(s->scf) : NULL;
    struct htx *htx;

    if ((msg->flags & HTTP_MSGF_XFER_LEN) || connection == NULL ||
            strcmp(conn_get_mux_name(connection), "QUIC") != 0 ||
            s->txn->meth == HTTP_METH_CONNECT || s->txn->status == 101 ||
            (s->scb->flags & SC_FL_ERROR)) {
        return;
    }
    if (b_alloc(&msg->chn->buf, DB_CHANNEL) == NULL) {
        return;
    }
    htx = htx_from_buf(&msg->chn->buf);
    if (htx_add_endof(htx, HTX_BLK_EOT) != NULL) {
        htx->flags |= HTX_FL_EOM;
    }
    htx_to_buf(htx, &msg->chn->buf);
}

static int haproxy_modsecurity_htx_finish_response(
    struct stream *s, struct filter *filter, struct http_msg *msg,
    struct haproxy_modsecurity_htx_filter_context *ctx)
{
    haproxy_modsecurity_decision decision;
    const struct haproxy_modsecurity_htx_filter_config *config = FLT_CONF(filter);
    msconnector_late_intervention_policy policy;
    msconnector_late_intervention_action late_action;

    if (ctx->companion.mode) {
        return haproxy_modsecurity_htx_finish_companion_response(s, filter,
            msg, ctx);
    }
    if (ctx->lifecycle.disabled) {
        unregister_data_filter(s, msg->chn, filter);
        return 1;
    }
    if (ctx->response.finished) {
        haproxy_modsecurity_htx_fail_closed_postcommit(s, ctx,
            "duplicate response body eos");
        unregister_data_filter(s, msg->chn, filter);
        return -1;
    }
    if (!ctx->transaction || !ctx->response.headers_seen) {
        haproxy_modsecurity_htx_fail_closed_postcommit(s, ctx,
            "response body eos without response phase");
        unregister_data_filter(s, msg->chn, filter);
        return -1;
    }
    /* This is the only Phase-4 evaluation point, for a held response as well
     * as for HTX http_end, and it is idempotently guarded so the binding's
     * finish primitive is called exactly once. */
    ctx->response.finished = 1;
    if (haproxy_modsecurity_transaction_finish_response_body(ctx->transaction,
            &decision) != 0) {
        ctx->lifecycle.error = decision;
        haproxy_modsecurity_htx_fail_closed_request_phase(s, ctx,
            "response body eos");
        unregister_data_filter(s, msg->chn, filter);
        return ctx->response.headers_committed ? -1 : 1;
    }
    if (!ctx->response.headers_committed) {
        haproxy_modsecurity_htx_apply_held_decision(s, ctx, &decision);
        return 1;
    }
    /* Native Reject and real processing failures are never Safe rule-only
     * downgrades, regardless of the optional event sink's availability. */
    if (decision.body_limit ||
        decision.error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        ctx->lifecycle.error = decision;
        haproxy_modsecurity_htx_fail_closed_postcommit(s, ctx,
            "native response body failure");
        unregister_data_filter(s, msg->chn, filter);
        return -1;
    }
    haproxy_modsecurity_htx_report_late_decision(config, ctx, &decision);
    if (ctx->lifecycle.fail_closed) {
        haproxy_modsecurity_htx_fail_closed_postcommit(s, ctx, "response event sink");
        unregister_data_filter(s, msg->chn, filter);
        return -1;
    }
    if (decision.disruptive) {
        msconnector_late_intervention_policy_init(&policy);
        late_action = msconnector_late_intervention_resolve(&policy, 1, 1,
            haproxy_modsecurity_htx_enforces_late_decision(config));
        if (late_action != MSCONNECTOR_LATE_INTERVENTION_LOG_ONLY) {
            /* Strict and Off P4 is enforcement, not a log-only request.  This uses
             * HAProxy's supported postcommit stream-kill primitive; the exact
             * client-visible wire result is an explicit native-runtime test
             * obligation rather than a reason to forward the response. */
            haproxy_modsecurity_htx_abort_context(ctx);
            ctx->lifecycle.fail_closed = 1;
            haproxy_modsecurity_htx_abort_response_stream(s);
            unregister_data_filter(s, msg->chn, filter);
            return -1;
        }
    }
    /* Safe resolves to log-only; normal terminal cleanup is allowed to
     * complete without a disruptive host action. */
    if (haproxy_modsecurity_htx_finish_context(ctx) != 0) {
        haproxy_modsecurity_htx_fail_closed_postcommit(s, ctx,
            "response terminal completion");
    } else {
        haproxy_modsecurity_htx_mark_quic_response_end(s, msg);
    }
    unregister_data_filter(s, msg->chn, filter);
    return ctx->lifecycle.fail_closed ? -1 : 1;
}

enum haproxy_modsecurity_htx_hold_state {
    HAPROXY_MODSECURITY_HTX_HOLD_WAIT,
    HAPROXY_MODSECURITY_HTX_HOLD_COMPLETE,
    HAPROXY_MODSECURITY_HTX_HOLD_RELEASE,
    HAPROXY_MODSECURITY_HTX_HOLD_BACKEND_ABORTED
};

/* Whether the response is delivered piece by piece by intent. */
static int haproxy_modsecurity_htx_response_streams(
    const struct stream *s, const struct htx *htx)
{
    struct http_hdr_ctx type = { .blk = NULL };

    if (s->txn->status < 200 || s->txn->meth == HTTP_METH_CONNECT) {
        return 1;
    }
    if (!http_find_header(htx, ist("content-type"), &type, 1)) {
        return 0;
    }
    return msconnector_response_hold_exempt_type(type.value.ptr,
        type.value.len);
}

/* Whether more body bytes are known to follow than a held response may have. */
static int haproxy_modsecurity_htx_response_exceeds_hold(const struct htx *htx)
{
    uint64_t body = 0U;

    for (const struct htx_blk *blk = htx_get_first_blk(htx); blk != NULL;
            blk = htx_get_next_blk(htx, blk)) {
        if (htx_get_blk_type(blk) == HTX_BLK_DATA) {
            body += htx_get_blksz(blk);
        }
    }
    return body > MSCONNECTOR_RESPONSE_HOLD_LIMIT ||
        (htx->extra != HTX_UNKOWN_PAYLOAD_LENGTH &&
            htx->extra > MSCONNECTOR_RESPONSE_HOLD_LIMIT - body);
}

static enum haproxy_modsecurity_htx_hold_state
haproxy_modsecurity_htx_response_hold_state(
    const struct stream *s, const struct http_msg *msg)
{
    const struct channel *chn = msg->chn;
    const struct htx *htx = htxbuf(&chn->buf);
    const struct stconn *server = chn_prod(chn);

    if (haproxy_modsecurity_htx_response_streams(s, htx) ||
            haproxy_modsecurity_htx_response_exceeds_hold(htx)) {
        return HAPROXY_MODSECURITY_HTX_HOLD_RELEASE;
    }
    if (htx->flags & (HTX_FL_PARSING_ERROR | HTX_FL_PROCESSING_ERROR)) {
        return HAPROXY_MODSECURITY_HTX_HOLD_BACKEND_ABORTED;
    }
    if (!htx_expect_more(htx)) {
        return HAPROXY_MODSECURITY_HTX_HOLD_COMPLETE;
    }
    if (server->flags & (SC_FL_ERROR | SC_FL_EOS | SC_FL_ABRT_DONE)) {
        /* Without any announced length the close ends the response. */
        return !(msg->flags & HTTP_MSGF_XFER_LEN) &&
                !(server->flags & (SC_FL_ERROR | SC_FL_ABRT_DONE)) ?
            HAPROXY_MODSECURITY_HTX_HOLD_COMPLETE :
            HAPROXY_MODSECURITY_HTX_HOLD_BACKEND_ABORTED;
    }
    /* A buffer below the documented size cannot take more bytes, and a
     * client that has gone needs no decision. */
    if (channel_htx_full(chn, htx, global.tune.maxrewrite) ||
            sc_waiting_room(server) ||
            (s->scf->flags & (SC_FL_ERROR | SC_FL_SHUT_DONE))) {
        return HAPROXY_MODSECURITY_HTX_HOLD_RELEASE;
    }
    return HAPROXY_MODSECURITY_HTX_HOLD_WAIT;
}

/* Finish P4 while the complete response still waits in the channel buffer. */
static int haproxy_modsecurity_htx_decide_held_response(
    struct stream *s, struct filter *filter, struct http_msg *msg)
{
    struct haproxy_modsecurity_htx_filter_context *ctx = filter->ctx;
    struct htx *htx = htxbuf(&msg->chn->buf);
    const unsigned int body = (unsigned int)(co_data(msg->chn) +
        http_get_hdrs_size(htx));

    if (body > htx->data || haproxy_modsecurity_htx_append_response_payload(
            filter, msg, body, htx->data - body) != 0) {
        (void)haproxy_modsecurity_htx_fail_closed_precommit(s, ctx,
            "held response body");
        return 1;
    }
    return haproxy_modsecurity_htx_finish_response(s, filter, msg, ctx);
}

/* Keep a small response at the header boundary until P4 is decided.  The
 * caller resumes here for every further piece as long as 0 is returned. */
static int haproxy_modsecurity_htx_hold_response(
    struct stream *s, struct filter *filter, struct http_msg *msg)
{
    struct haproxy_modsecurity_htx_filter_context *ctx = filter->ctx;

    ctx->response.holding = 0;
    switch (haproxy_modsecurity_htx_response_hold_state(s, msg)) {
    case HAPROXY_MODSECURITY_HTX_HOLD_WAIT:
        ctx->response.holding = 1;
        channel_dont_close(msg->chn);
        return 0;
    case HAPROXY_MODSECURITY_HTX_HOLD_COMPLETE:
        return haproxy_modsecurity_htx_decide_held_response(s, filter, msg);
    case HAPROXY_MODSECURITY_HTX_HOLD_BACKEND_ABORTED:
        ctx->lifecycle.error.error_class =
            MSCONNECTOR_TRANSACTION_ERROR_UPSTREAM_DISCONNECT;
        ctx->lifecycle.error.phase = 4;
        ctx->lifecycle.error.status = 502;
        if (!(s->flags & SF_ERR_MASK)) {
            s->flags |= SF_ERR_SRVCL;
        }
        (void)haproxy_modsecurity_htx_fail_closed_precommit(s, ctx,
            "backend ended an incomplete response");
        return 1;
    case HAPROXY_MODSECURITY_HTX_HOLD_RELEASE:
    default:
        break;
    }
    if (haproxy_modsecurity_transaction_set_response_commit_state(
            ctx->transaction, 1, 0) != 0) {
        return haproxy_modsecurity_htx_fail_closed_precommit(s, ctx,
            "response commit");
    }
    /* The following return lets HAProxy forward the headers.  By the
     * later body EOS they are necessarily committed. */
    ctx->response.headers_committed = 1;
    register_data_filter(s, msg->chn, filter);
    return 1;
}

static int haproxy_modsecurity_htx_handle_response_headers(
    struct stream *s, struct filter *filter, struct http_msg *msg)
{
    struct haproxy_modsecurity_htx_filter_context *ctx = filter->ctx;

    if (ctx->response.headers_committed) {
        haproxy_modsecurity_htx_fail_closed_postcommit(s, ctx,
            "response headers after commitment");
        return -1;
    }
    if (ctx->response.holding) {
        return haproxy_modsecurity_htx_hold_response(s, filter, msg);
    }

        if (ctx->companion.mode) {
            if (ctx->lifecycle.disabled || !ctx->request.finished ||
                haproxy_modsecurity_htx_process_companion_response_headers(
                    s, filter, msg) != 0) {
                /* The companion helper has either generated the only valid
                 * precommit host reply or has already made cleanup terminal. */
                return 1;
            }
            if (!haproxy_modsecurity_htx_companion_commit(ctx)) {
                (void)haproxy_modsecurity_htx_fail_closed_precommit(s, ctx,
                    "response-companion commit");
                return 1;
            }
            ctx->response.headers_committed = 1;
            register_data_filter(s, msg->chn, filter);
            return 1;
        }
        if (ctx->lifecycle.disabled) {
            haproxy_modsecurity_htx_abort_context(ctx);
        } else if (!ctx->transaction) {
            /* P3 without a live P1/P2 transaction is never a valid direct
             * HTX transition.  A previously terminal local reply is handled
             * above; every other case receives the deterministic 500 path. */
            (void)haproxy_modsecurity_htx_fail_closed_precommit(s, ctx,
                "response headers without request transaction");
        } else if (haproxy_modsecurity_htx_process_response_headers(s, filter, msg) != 0) {
            /* P3 before request EOS is an invalid canonical transition.  The
             * binding performs the Common phase validation and reports the
             * protocol/phase error; abort the transaction so the response is
             * never silently passed or detached from P1/P2. */
            (void)haproxy_modsecurity_htx_fail_closed_precommit(s, ctx,
                "response headers");
        } else if (!ctx->lifecycle.disabled) {
            return haproxy_modsecurity_htx_hold_response(s, filter, msg);
        }
    return 1;
}

static int haproxy_modsecurity_htx_finish_request(
    struct stream *s, struct filter *filter, struct http_msg *msg,
    struct haproxy_modsecurity_htx_filter_context *ctx)
{
    haproxy_modsecurity_decision decision;

    unregister_data_filter(s, msg->chn, filter);
    if (ctx->request.finished) {
        if (!ctx->lifecycle.disabled) {
            haproxy_modsecurity_htx_fail_closed_request_phase(s, ctx,
                "duplicate request body eos");
        }
        return 1;
    }
    ctx->request.finished = 1;
    if (ctx->companion.mode) {
        /* The SPOP owner has already evaluated and handed off P1/P2.  This
         * local EOS only establishes the HTX-side ordering precondition for
         * CLAIM/P3; it must not synthesize a second engine phase. */
        if (!ctx->request.headers_seen) {
            haproxy_modsecurity_htx_fail_closed_request_phase(s, ctx,
                "response-companion request body eos without request phase");
        }
        return 1;
    }
    if (ctx->lifecycle.disabled) {
        return 1;
    }
    if (!ctx->request.headers_seen || !ctx->transaction) {
        haproxy_modsecurity_htx_fail_closed_request_phase(s, ctx,
            "request body eos without request phase");
        return 1;
    }
    if (haproxy_modsecurity_transaction_finish_request_body(
            ctx->transaction, &decision) != 0) {
        ctx->lifecycle.error = decision;
        haproxy_modsecurity_htx_fail_closed_request_phase(s, ctx,
            "request body eos");
        return 1;
    }
    if (ctx->config->require_complete_request && !decision.disruptive) {
        msconnector_event event;
        msconnector_error error = {0};

        if (!haproxy_modsecurity_transaction_request_body_event(
                ctx->transaction, &event, &error) ||
            event.flags.body_truncated ||
            event.body.bytes_inspected != ctx->request.payload_bytes_seen ||
            event.body.bytes_seen != ctx->request.payload_bytes_seen) {
            haproxy_modsecurity_htx_fail_closed_request_phase(s, ctx,
                "buffered request was not fully retained by the engine");
            return 1;
        }
    }
    haproxy_modsecurity_htx_report_decision("request-body", ctx, &decision);
    if (ctx->lifecycle.fail_closed) {
        haproxy_modsecurity_htx_fail_closed_request_phase(s, ctx, "request event sink");
        return 1;
    }
    if (decision.disruptive) {
        /* P2 can be reached after HAProxy has borrowed a current DATA slice,
         * but before P3 it still has a valid local reply path.  Scheduler
         * timing yields zero-or-one dispatch observations; it is not
         * incremental-request-forwarding evidence.  Once P3 has started, a
         * body decision cannot be converted into a fabricated HTTP reply and
         * must instead terminate the stream. */
        if (!ctx->response.headers_seen) {
            (void)haproxy_modsecurity_htx_apply_precommit_decision_or_fail_closed(s, ctx,
                &decision, "request-body disruptive decision");
        } else {
            haproxy_modsecurity_htx_fail_closed_postcommit(s, ctx,
                "request-body disruptive decision after response phase");
        }
        return 1;
    }
    return 1;
}

static void haproxy_modsecurity_htx_evaluate_buffered_request(
    struct stream *s, struct filter *filter, struct http_msg *msg)
{
    struct haproxy_modsecurity_htx_filter_context *ctx = filter->ctx;
    const struct htx *htx = htxbuf(&msg->chn->buf);

    /* A full channel may release HAProxy's wait analyser before EOS.
     * EOM, not the wait analyser's result, is the admission condition. */
    if (htx_expect_more(htx) ||
        (htx->flags & (HTX_FL_PARSING_ERROR | HTX_FL_PROCESSING_ERROR))) {
        if (!(htx->flags & (HTX_FL_PARSING_ERROR | HTX_FL_PROCESSING_ERROR)) &&
                (channel_htx_full(msg->chn, htx, global.tune.maxrewrite) ||
                    sc_waiting_room(chn_prod(msg->chn)))) {
            /* The body is larger than the buffer that has to hold it. */
            ctx->lifecycle.error.error_class =
                MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT;
            ctx->lifecycle.error.phase = 2;
            ctx->lifecycle.error.status = 413;
        }
        haproxy_modsecurity_htx_fail_closed_request_phase(s, ctx,
            "buffered request did not reach EOM");
        return;
    }
    if (htx->data != 0U &&
        haproxy_modsecurity_htx_append_request_payload(filter, msg, 0U,
            htx->data) != 0) {
        haproxy_modsecurity_htx_fail_closed_request_phase(s, ctx,
            "buffered request body");
        return;
    }
    (void)haproxy_modsecurity_htx_finish_request(s, filter, msg, ctx);
}

static int haproxy_modsecurity_htx_handle_request_headers(
    struct stream *s, struct filter *filter, struct http_msg *msg)
{
    struct haproxy_modsecurity_htx_filter_context *ctx = filter->ctx;

    if (ctx->request.headers_seen) {
        /* P1 is a single logical phase even when HAProxy reuses the stream or
         * retries a message.  Do not overwrite a live header snapshot or
         * create a second direct transaction for the same filter context. */
        haproxy_modsecurity_htx_fail_closed_request_phase(s, ctx,
            "duplicate request headers");
        return 1;
    }
    ctx->request.headers_seen = 1;
    if (ctx->companion.mode) {
        /* SPOP owns P1/P2 in companion mode.  Creating a local binding here
         * would split one logical transaction across two engines. */
        if (haproxy_modsecurity_htx_set_transaction_id(s, ctx) != 0) {
            haproxy_modsecurity_htx_fail_closed_request_phase(s, ctx,
                "request transaction identity");
        } else if (!ctx->lifecycle.disabled) {
            /* Companion mode still needs the native HTX data-filter hooks to
             * observe the request payload boundary and exactly one local
             * request EOS.  It does not invoke a second engine; it only
             * establishes the P2 ordering precondition for the MRC1 P3/P4
             * claim. */
            register_data_filter(s, msg->chn, filter);
        }
        return 1;
    }
    if (haproxy_modsecurity_htx_set_transaction_id(s, ctx) != 0 ||
        haproxy_modsecurity_htx_capture_request_headers(filter, msg) != 0 ||
        haproxy_modsecurity_htx_begin_request(s, filter) != 0) {
        haproxy_modsecurity_htx_fail_closed_request_phase(s, ctx,
            "request headers");
    } else if (!ctx->lifecycle.disabled) {
        if (ctx->config->require_complete_request) {
            haproxy_modsecurity_htx_evaluate_buffered_request(s, filter, msg);
        } else {
            register_data_filter(s, msg->chn, filter);
        }
    }
    return 1;
}

static int haproxy_modsecurity_htx_filter_http_headers(
    struct stream *s, struct filter *filter, struct http_msg *msg)
{
    const struct haproxy_modsecurity_htx_filter_context *ctx = filter->ctx;

    if (!ctx || !msg || !msg->chn) {
        return -1;
    }
    if (ctx->lifecycle.fail_closed) {
        return -1;
    }
    if (msg->chn->flags & CF_ISRESP) {
        return haproxy_modsecurity_htx_handle_response_headers(s, filter, msg);
    }
    return haproxy_modsecurity_htx_handle_request_headers(s, filter, msg);
}

static int haproxy_modsecurity_htx_filter_request_payload(
    struct stream *s, struct filter *filter, const struct http_msg *msg,
    unsigned int offset, unsigned int len)
{
    struct haproxy_modsecurity_htx_filter_context *ctx = filter->ctx;

    if (ctx->lifecycle.fail_closed) {
        return -1;
    }
    if (ctx->companion.mode) {
        if (!ctx->lifecycle.disabled &&
            (!ctx->request.headers_seen || ctx->request.finished)) {
            ctx->lifecycle.fail_closed = 1;
            haproxy_modsecurity_htx_fail_closed_request_phase(s, ctx,
                "response-companion request payload outside active request phase");
            return -1;
        }
        return (int)len;
    }
    if (ctx->lifecycle.disabled) {
        return (int)len;
    }
    if (!ctx->transaction ||
        haproxy_modsecurity_htx_append_request_payload(filter, msg, offset, len) != 0) {
        ctx->lifecycle.fail_closed = 1;
        haproxy_modsecurity_htx_fail_closed_request_phase(s, ctx, "request body");
        /* The borrowed HTX slice that failed validation must not be forwarded
         * as if it had been inspected successfully. */
        return -1;
    }
    return (int)len;
}

static int haproxy_modsecurity_htx_filter_response_payload(
    struct stream *s, struct filter *filter, const struct http_msg *msg,
    unsigned int offset, unsigned int len)
{
    struct haproxy_modsecurity_htx_filter_context *ctx = filter->ctx;

    if (ctx->companion.mode) {
        if (ctx->lifecycle.disabled) {
            return -1;
        }
        if (!ctx->response.headers_seen ||
            haproxy_modsecurity_htx_append_companion_response_payload(
                filter, msg, offset, len) != 0) {
            haproxy_modsecurity_htx_fail_closed_postcommit(s, ctx,
                "response-companion body");
            return -1;
        }
    } else {
        if (ctx->lifecycle.disabled) {
            return -1;
        }
        if (!ctx->transaction || !ctx->response.headers_seen ||
            haproxy_modsecurity_htx_append_response_payload(filter, msg, offset, len) != 0) {
            haproxy_modsecurity_htx_fail_closed_postcommit(s, ctx, "response body");
            return -1;
        }
    }
    ctx->response.headers_committed = 1;
    ctx->response.body_started = 1;
    return (int)len;
}

static int haproxy_modsecurity_htx_filter_http_payload(
    struct stream *s, struct filter *filter, struct http_msg *msg,
    unsigned int offset, unsigned int len)
{
    const struct haproxy_modsecurity_htx_filter_context *ctx = filter->ctx;

    if (!ctx || !msg || !msg->chn || ctx->lifecycle.fail_closed) {
        return -1;
    }
    if (!(msg->chn->flags & CF_ISRESP)) {
        return haproxy_modsecurity_htx_filter_request_payload(
            s, filter, msg, offset, len);
    }
    return haproxy_modsecurity_htx_filter_response_payload(
        s, filter, msg, offset, len);
}

static int haproxy_modsecurity_htx_filter_http_end(
    struct stream *s, struct filter *filter, struct http_msg *msg)
{
    struct haproxy_modsecurity_htx_filter_context *ctx = filter->ctx;

    if (!ctx || !msg || !msg->chn || ctx->lifecycle.fail_closed) {
        return -1;
    }
    if (!(msg->chn->flags & CF_ISRESP)) {
        if (ctx->config->require_complete_request && ctx->request.finished) {
            return 1;
        }
        return haproxy_modsecurity_htx_finish_request(s, filter, msg, ctx);
    }
    return haproxy_modsecurity_htx_finish_response(s, filter, msg, ctx);
}

static void haproxy_modsecurity_htx_filter_http_reset(
    struct stream *s, struct filter *filter, struct http_msg *msg)
{
    struct haproxy_modsecurity_htx_filter_context *ctx = filter->ctx;

    (void)s;
    (void)msg;
    /* HAProxy calls this for an interim (1xx) response and for an L7 retry.
     * Both precede the response that this filter inspects, so the request
     * phases stay valid.  Afterwards nothing may pass uninspected. */
    if (ctx != NULL && ctx->response.headers_seen) {
        haproxy_modsecurity_htx_abort_context(ctx);
        ctx->lifecycle.fail_closed = 1;
    }
}

static void haproxy_modsecurity_htx_filter_http_reply(
    struct stream *s, struct filter *filter, short status, const struct buffer *reply)
{
    (void)s;
    (void)status;
    (void)reply;
    haproxy_modsecurity_htx_abort_context(filter ? filter->ctx : NULL);
}

static struct flt_ops haproxy_modsecurity_htx_filter_ops = {
    .init = haproxy_modsecurity_htx_filter_init,
    .check = haproxy_modsecurity_htx_filter_check,
    .deinit = haproxy_modsecurity_htx_filter_deinit,
    .attach = haproxy_modsecurity_htx_filter_attach,
    .detach = haproxy_modsecurity_htx_filter_detach,
    .http_headers = haproxy_modsecurity_htx_filter_http_headers,
    .http_payload = haproxy_modsecurity_htx_filter_http_payload,
    .http_end = haproxy_modsecurity_htx_filter_http_end,
    .http_reset = haproxy_modsecurity_htx_filter_http_reset,
    .http_reply = haproxy_modsecurity_htx_filter_http_reply,
};

static int haproxy_modsecurity_htx_parse_u64(
    const char *value, uint64_t minimum, uint64_t maximum, uint64_t *out)
{
    char *end = NULL;
    unsigned long long parsed;

    if (value == NULL || value[0] == '\0' || out == NULL) {
        return 0;
    }
    errno = 0;
    parsed = strtoull(value, &end, 10);
    if (errno != 0 || end == value || *end != '\0' ||
        parsed < minimum || parsed > maximum) {
        return 0;
    }
    *out = (uint64_t)parsed;
    return 1;
}

static int haproxy_modsecurity_htx_private_socket_path_character_is_safe(
    const char *value, size_t index, size_t length)
{
    unsigned char character = (unsigned char)value[index];

    if (character < 32U || character == 127U) {
        return 0;
    }
    return character != '/' || index + 2U >= length ||
        value[index + 1U] != '.' || value[index + 2U] != '.' ||
        (index + 3U != length && value[index + 3U] != '/');
}

static int haproxy_modsecurity_htx_private_socket_path_is_valid(
    const char *value)
{
    size_t length;

    if (value == NULL || value[0] != '/') {
        return 0;
    }
    length = haproxy_modsecurity_htx_bounded_text_size(value,
        MSCONNECTOR_RESPONSE_COMPANION_TRANSPORT_SOCKET_SIZE - 1U);
    if (length == 0U || length >=
        MSCONNECTOR_RESPONSE_COMPANION_TRANSPORT_SOCKET_SIZE) {
        return 0;
    }
    for (size_t index = 0U; index < length; ++index) {
        if (!haproxy_modsecurity_htx_private_socket_path_character_is_safe(
                value, index, length)) {
            return 0;
        }
    }
    return 1;
}

static void haproxy_modsecurity_htx_filter_config_destroy(
    struct haproxy_modsecurity_htx_filter_config *config)
{
    if (config == NULL) {
        return;
    }
    haproxy_modsecurity_htx_close_events(config);
    free(config->rules_file);
    free(config->response_companion_socket);
    free(config);
}

enum haproxy_modsecurity_htx_parse_result {
    HAPROXY_MODSECURITY_HTX_PARSE_UNHANDLED = 0,
    HAPROXY_MODSECURITY_HTX_PARSE_HANDLED,
    HAPROXY_MODSECURITY_HTX_PARSE_ERROR
};

static int parse_events_option(
    struct haproxy_modsecurity_htx_filter_config *config,
    char **args, int pos, char **err)
{
    if (strcmp(args[pos], "events-file") != 0) { return HAPROXY_MODSECURITY_HTX_PARSE_UNHANDLED; }
    if (args[pos + 1] == NULL || args[pos + 1][0] == '\0' || config->events_path != NULL) {
        memprintf(err, "events-file requires one nonempty private path");
        return HAPROXY_MODSECURITY_HTX_PARSE_ERROR;
    }
    config->events_path = strdup(args[pos + 1]);
    if (config->events_path == NULL) { return HAPROXY_MODSECURITY_HTX_PARSE_ERROR; }
    return HAPROXY_MODSECURITY_HTX_PARSE_HANDLED;
}

static int parse_owned_path_option(
    struct haproxy_modsecurity_htx_filter_config *config,
    char **args, int pos, char **err, int cur_arg, int socket_option)
{
    char **target;
    const char *name = socket_option ? "response-companion-socket" : "rules-file";

    if (strcmp(args[pos], name) != 0) {
        return HAPROXY_MODSECURITY_HTX_PARSE_UNHANDLED;
    }
    target = socket_option ? &config->response_companion_socket : &config->rules_file;
    if (args[pos + 1] == NULL || args[pos + 1][0] == '\0' || *target != NULL ||
            (socket_option && config->rules_file != NULL) ||
            (!socket_option && config->response_companion_socket != NULL) ||
            (socket_option && !haproxy_modsecurity_htx_private_socket_path_is_valid(args[pos + 1]))) {
        memprintf(err, "'%s' has an invalid or duplicate value", args[cur_arg]);
        return HAPROXY_MODSECURITY_HTX_PARSE_ERROR;
    }
    *target = strdup(args[pos + 1]);
    if (*target == NULL) {
        memprintf(err, "%s: out of memory", args[cur_arg]);
        return HAPROXY_MODSECURITY_HTX_PARSE_ERROR;
    }
    return HAPROXY_MODSECURITY_HTX_PARSE_HANDLED;
}

static int parse_timeout_option(
    struct haproxy_modsecurity_htx_filter_config *config,
    char **args, int pos, char **err, int cur_arg, int *timeout_set)
{
    if (strcmp(args[pos], "response-companion-timeout-ms") != 0) {
        return HAPROXY_MODSECURITY_HTX_PARSE_UNHANDLED;
    }
    if (args[pos + 1] == NULL || *timeout_set ||
            !haproxy_modsecurity_htx_parse_u64(args[pos + 1], 1U, UINT64_MAX,
                &config->response_companion_timeout_ms)) {
        memprintf(err, "'%s' requires a valid response-companion-timeout-ms", args[cur_arg]);
        return HAPROXY_MODSECURITY_HTX_PARSE_ERROR;
    }
    *timeout_set = 1;
    return HAPROXY_MODSECURITY_HTX_PARSE_HANDLED;
}

static uint64_t haproxy_modsecurity_htx_uid_maximum(void)
{
    return (uint64_t)(uid_t)-1;
}

static uint64_t haproxy_modsecurity_htx_gid_maximum(void)
{
    return (uint64_t)(gid_t)-1;
}

static uint64_t haproxy_modsecurity_htx_identity_maximum(int uid_option)
{
    if (uid_option) {
        return haproxy_modsecurity_htx_uid_maximum();
    }
    return haproxy_modsecurity_htx_gid_maximum();
}

static int parse_identity_option(
    struct haproxy_modsecurity_htx_filter_config *config,
    char **args, int pos, char **err, int cur_arg, int uid_option)
{
    const char *name = uid_option ? "response-companion-uid" : "response-companion-gid";
    int *seen = uid_option ? &config->response_companion_uid_set : &config->response_companion_gid_set;
    uint64_t parsed;
    uint64_t maximum;

    /* Keep the platform-specific limits explicit while selecting them
     * without duplicating the option-processing control flow. */
    maximum = haproxy_modsecurity_htx_identity_maximum(uid_option);

    if (strcmp(args[pos], name) != 0) {
        return HAPROXY_MODSECURITY_HTX_PARSE_UNHANDLED;
    }
    if (args[pos + 1] == NULL || *seen ||
            !haproxy_modsecurity_htx_parse_u64(args[pos + 1], 0U, maximum, &parsed)) {
        memprintf(err, "'%s' requires a valid %s", args[cur_arg], name);
        return HAPROXY_MODSECURITY_HTX_PARSE_ERROR;
    }
    if (uid_option) {
        config->response_companion_uid = (uid_t)parsed;
    } else {
        config->response_companion_gid = (gid_t)parsed;
    }
    *seen = 1;
    return HAPROXY_MODSECURITY_HTX_PARSE_HANDLED;
}

static int parse_phase4_option(
    struct haproxy_modsecurity_htx_filter_config *config,
    char **args, int pos)
{
    if (strcmp(args[pos], "phase4-mode") != 0 || args[pos + 1] == NULL ||
            !msconnector_parse_phase4_mode(args[pos + 1],
                &config->common_config.phase4_mode)) {
        return HAPROXY_MODSECURITY_HTX_PARSE_UNHANDLED;
    }
    return HAPROXY_MODSECURITY_HTX_PARSE_HANDLED;
}

static int parse_request_body_mode_option(
    struct haproxy_modsecurity_htx_filter_config *config,
    char **args, int pos, char **err, int base, int *seen)
{
    if (strcmp(args[pos], "request-body-mode") != 0) {
        return HAPROXY_MODSECURITY_HTX_PARSE_UNHANDLED;
    }
    if (*seen || args[pos + 1] == NULL ||
        (strcmp(args[pos + 1], "buffered") != 0 &&
         strcmp(args[pos + 1], "streamed") != 0)) {
        memprintf(err, "%s: request-body-mode requires a single buffered or streamed value",
            args[base]);
        return HAPROXY_MODSECURITY_HTX_PARSE_ERROR;
    }
    *seen = 1;
    config->require_complete_request = strcmp(args[pos + 1], "buffered") == 0;
    return HAPROXY_MODSECURITY_HTX_PARSE_HANDLED;
}

static int haproxy_modsecurity_htx_filter_parse(
    char **args, int *cur_arg, struct proxy *px, struct flt_conf *fconf,
    char **err, void *private)
{
    struct haproxy_modsecurity_htx_filter_config *config;
    int pos;
    int timeout_set = 0;
    int request_body_mode_set = 0;

    (void)px;
    (void)private;
    config = calloc(1U, sizeof(*config));
    if (!config) {
        memprintf(err, "%s: out of memory", args[*cur_arg]);
        return -1;
    }
    msconnector_config_init(&config->common_config);
    msconnector_config_apply_defaults(&config->common_config);
    pos = *cur_arg + 1;
    while (args[pos] != NULL && args[pos][0] != '\0') {
        int handled = parse_request_body_mode_option(config, args, pos, err,
            *cur_arg, &request_body_mode_set);

        if (handled == HAPROXY_MODSECURITY_HTX_PARSE_UNHANDLED) {
            handled = parse_events_option(config, args, pos, err);
        }
        if (handled == HAPROXY_MODSECURITY_HTX_PARSE_UNHANDLED) {
            handled = parse_owned_path_option(config, args, pos, err, *cur_arg, 0);
        }
        if (handled == HAPROXY_MODSECURITY_HTX_PARSE_UNHANDLED) {
            handled = parse_owned_path_option(config, args, pos, err, *cur_arg, 1);
        }
        if (handled == HAPROXY_MODSECURITY_HTX_PARSE_UNHANDLED) {
            handled = parse_timeout_option(config, args, pos, err, *cur_arg, &timeout_set);
        }
        if (handled == HAPROXY_MODSECURITY_HTX_PARSE_UNHANDLED) {
            handled = parse_identity_option(config, args, pos, err, *cur_arg, 1);
        }
        if (handled == HAPROXY_MODSECURITY_HTX_PARSE_UNHANDLED) {
            handled = parse_identity_option(config, args, pos, err, *cur_arg, 0);
        }
        if (handled == HAPROXY_MODSECURITY_HTX_PARSE_UNHANDLED) {
            handled = parse_phase4_option(config, args, pos);
        }
        if (handled == HAPROXY_MODSECURITY_HTX_PARSE_ERROR) {
            haproxy_modsecurity_htx_filter_config_destroy(config);
            return -1;
        }
        if (handled == HAPROXY_MODSECURITY_HTX_PARSE_UNHANDLED) {
            memprintf(err, "'%s' requires either 'rules-file <path>' or private 'response-companion-socket <absolute-path> response-companion-timeout-ms <ms> response-companion-uid <uid> response-companion-gid <gid>'", args[*cur_arg]);
            haproxy_modsecurity_htx_filter_config_destroy(config);
            return -1;
        }
        pos += 2;
    }
    if (config->response_companion_socket != NULL &&
        (!timeout_set || !config->response_companion_uid_set ||
         !config->response_companion_gid_set)) {
        memprintf(err, "'%s' response companion requires timeout, uid, and gid", args[*cur_arg]);
        haproxy_modsecurity_htx_filter_config_destroy(config);
        return -1;
    }
    if (config->rules_file == NULL && config->response_companion_socket == NULL) {
        memprintf(err, "'%s' requires rules-file or response-companion-socket", args[*cur_arg]);
        haproxy_modsecurity_htx_filter_config_destroy(config);
        return -1;
    }
    *cur_arg = pos;
    fconf->id = haproxy_modsecurity_htx_filter_id;
    fconf->ops = &haproxy_modsecurity_htx_filter_ops;
    fconf->conf = config;
    return 0;
}

static struct flt_kw_list haproxy_modsecurity_htx_filter_keywords = {
    "MODSECURITY_HTX", { }, {
        { "modsecurity-htx", haproxy_modsecurity_htx_filter_parse, NULL },
        { NULL, NULL, NULL },
    }
};

INITCALL1(STG_REGISTER, flt_register_keywords,
    &haproxy_modsecurity_htx_filter_keywords);
