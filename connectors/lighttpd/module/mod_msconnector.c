/* SPDX-License-Identifier: Apache-2.0 */
#include "first.h"

#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include "array.h"
#include "base.h"
#include "buffer.h"
#include "fdevent.h"
#include "http_chunk.h"
#include "http_header.h"
#include "http_status.h"
#include "log.h"
#include "plugin.h"
#include "request.h"
#include "response.h"

#include "common/runtime/msconnector_runtime.h"
#include "connectors/lighttpd/src/lighttpd_modsecurity_mapper.h"
#include "msconnector/late_intervention.h"
#include "msconnector/phase4_hold.h"
#include "msconnector/transaction_contract.h"
#include "connectors/profile_registry.h"

#ifdef LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION
#define MSCONNECTOR_LIGHTTPD_EVENT_INTEGRATION_MODE "patched-native-lighttpd"
#else
#define MSCONNECTOR_LIGHTTPD_EVENT_INTEGRATION_MODE "native-lighttpd-plugin"
#endif

typedef struct {
    int enabled;
    int expose_host_transaction_id;
    const buffer *config_file;
    const buffer *request_body_gate;
} plugin_config;

typedef struct {
    PLUGIN_DATA;
    plugin_config defaults;
    msconnector_runtime *runtime;
    size_t total_header_limit;
    size_t header_count_limit;
    unsigned long host_transaction_counter;
#ifdef LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION
    int request_body_hooks_enabled;
    int response_body_hooks_enabled;
#endif
} plugin_data;

typedef struct {
    msconnector_runtime_transaction *transaction;
    lighttpd_modsecurity_map_storage request_storage;
    lighttpd_modsecurity_map_storage response_storage;
    msconnector_request request;
    msconnector_response response;
    char host_request_id[96];
    int technical_failed;
    int failure_response_selected;
    int host_response_attempted;
    int response_processed;
    int request_body_finished;
    int request_intervened;
    int request_body_gate_rejected;
    int response_body_finished;
    int api_failed;
#ifdef LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION
    int response_body_aborted;
    off_t request_body_next_offset;
    off_t response_body_next_offset;
    /* Streaming flags taken off the request while Phase 4 holds the response. */
    unsigned short held_stream_flags;
#endif
} handler_ctx;

/* Allocation failure still needs a per-request terminal marker.  This
 * read-only tombstone is never passed to Common or freed. */
static handler_ctx mod_msconnector_failed_context = { .technical_failed = 1 };
static void mod_msconnector_record_api_failure(handler_ctx *ctx) {
    msconnector_error error;
    if (ctx == NULL || ctx->api_failed) {
        return;
    }
    ctx->api_failed = 1;
    msconnector_error_init(&error);
    (void)msconnector_runtime_transaction_fail(ctx->transaction,
        MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, &error);
}

INIT_FUNC(mod_msconnector_init);
FREE_FUNC(mod_msconnector_free);
SETDEFAULTS_FUNC(mod_msconnector_set_defaults);
REQUEST_FUNC(mod_msconnector_handle_uri_clean);
REQUEST_FUNC(mod_msconnector_handle_response_start);
#ifdef LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION
static handler_t mod_msconnector_process_response_headers(
    request_st *r, void *p_d);
#endif
REQUEST_FUNC(mod_msconnector_handle_request_reset);
REQUEST_FUNC(mod_msconnector_request_reset_hook);
#ifdef LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION
static handler_t mod_msconnector_handle_request_body(
    request_st *r,
    const chunkqueue *queue,
    off_t queue_offset,
    off_t length,
    off_t stream_offset,
    int eos,
    void *p_d);
static plugin_body_hook_result mod_msconnector_handle_response_body(
    request_st *r,
    const unsigned char *data,
    size_t length,
    off_t stream_offset,
    int eos,
    void *p_d);
static plugin_body_hook_result mod_msconnector_handle_response_abort(
    request_st *r,
    plugin_response_abort_reason reason,
    void *p_d);
#endif

static const plugin mod_msconnector_plugin = {
  .name                         = "msconnector",
  .version                      = LIGHTTPD_VERSION_ID,
  .init                         = mod_msconnector_init,
  .cleanup                      = mod_msconnector_free,
  .set_defaults                 = mod_msconnector_set_defaults,
  .handle_uri_clean             = mod_msconnector_handle_uri_clean,
  .handle_response_start        = mod_msconnector_handle_response_start,
  .handle_request_reset         = mod_msconnector_request_reset_hook,
#ifdef LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION
  .handle_request_body          = mod_msconnector_handle_request_body,
  .handle_response_body         = mod_msconnector_handle_response_body,
  .handle_response_abort        = mod_msconnector_handle_response_abort,
#endif
};

INIT_FUNC(mod_msconnector_init) {
    plugin_data * const p = ck_calloc(1, sizeof(*p));
    p->self = &mod_msconnector_plugin;
    return p;
}

__attribute_cold__
__declspec_dllexport__
int mod_msconnector_plugin_init(plugin *p);
int mod_msconnector_plugin_init(plugin *p) {
    memcpy(p, &mod_msconnector_plugin, sizeof(*p));
    return 0;
}

FREE_FUNC(mod_msconnector_free) {
    plugin_data * const p = p_d;
    msconnector_runtime_destroy(&p->runtime);
}

static void mod_msconnector_merge_config_cpv(
        plugin_config * const config,
        const config_plugin_value_t * const cpv) {
    switch (cpv->k_id) {
      case 0: /* msconnector.enabled */
        config->enabled = cpv->v.u != 0U;
        break;
      case 1: /* msconnector.config-file */
        config->config_file = cpv->v.b;
        break;
      case 2: /* msconnector.expose-host-transaction-id */
        config->expose_host_transaction_id = cpv->v.u != 0U;
        break;
      case 3: /* msconnector.request-body-gate */
        config->request_body_gate = cpv->v.b;
        break;
      default:
        break;
    }
}

static void mod_msconnector_merge_config(
        plugin_config * const config,
        const config_plugin_value_t *cpv) {
    do {
        mod_msconnector_merge_config_cpv(config, cpv);
    } while ((++cpv)->k_id != -1);
}

SETDEFAULTS_FUNC(mod_msconnector_set_defaults) {
    static const config_plugin_keys_t keys[] = {
      { CONST_STR_LEN("msconnector.enabled"),
        T_CONFIG_BOOL,
        T_CONFIG_SCOPE_SERVER }
     ,{ CONST_STR_LEN("msconnector.config-file"),
        T_CONFIG_STRING,
        T_CONFIG_SCOPE_SERVER }
     ,{ CONST_STR_LEN("msconnector.expose-host-transaction-id"),
        T_CONFIG_BOOL,
        T_CONFIG_SCOPE_SERVER }
     ,{ CONST_STR_LEN("msconnector.request-body-gate"),
        T_CONFIG_STRING,
        T_CONFIG_SCOPE_SERVER }
     ,{ NULL, 0,
        T_CONFIG_UNSET,
        T_CONFIG_SCOPE_UNSET }
    };
    plugin_data * const p = p_d;
#ifndef LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION
    msconnector_request_mapper_contract request_contract;
    msconnector_response_mapper_contract response_contract;
#else
    msconnector_body_mode request_body_mode;
    msconnector_body_mode response_body_mode;
#endif
    char error[512] = "";

    if (!config_plugin_values_init(srv, p, keys, "mod_msconnector")) {
        return HANDLER_ERROR;
    }
    if (p->nconfig > 0 && p->cvlist->v.u2[1]) {
        const config_plugin_value_t *cpv =
            p->cvlist + p->cvlist->v.u2[0];
        if (cpv->k_id != -1) {
            mod_msconnector_merge_config(&p->defaults, cpv);
        }
    }
    if (!p->defaults.enabled) {
        return HANDLER_GO_ON;
    }
    if (p->defaults.config_file == NULL ||
        buffer_is_blank(p->defaults.config_file)) {
        log_error(
            srv->errh,
            __FILE__,
            __LINE__,
            "msconnector.config-file is required when msconnector.enabled is true");
        return HANDLER_ERROR;
    }
    if (!msconnector_runtime_config_check(
            "lighttpd",
            p->defaults.config_file->ptr,
            error,
            sizeof(error))) {
        log_error(
            srv->errh,
            __FILE__,
            __LINE__,
            "msconnector runtime config check failed: %s",
            error[0] == '\0' ? "unknown error" : error);
        return HANDLER_ERROR;
    }
    if (!msconnector_runtime_create(
            "lighttpd",
            p->defaults.config_file->ptr,
            &p->runtime,
            error,
            sizeof(error))) {
        log_error(
            srv->errh,
            __FILE__,
            __LINE__,
            "msconnector runtime creation failed: %s",
            error[0] == '\0' ? "unknown error" : error);
        return HANDLER_ERROR;
    }
    if (!msconnector_runtime_set_event_integration_mode(
            p->runtime, MSCONNECTOR_LIGHTTPD_EVENT_INTEGRATION_MODE)) {
        log_error(
            srv->errh,
            __FILE__,
            __LINE__,
            "msconnector runtime could not set %s event integration mode",
            MSCONNECTOR_LIGHTTPD_EVENT_INTEGRATION_MODE);
        msconnector_runtime_destroy(&p->runtime);
        return HANDLER_ERROR;
    }

    {
        const char *solution_id =
#ifdef LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION
            "lighttpd-patched";
#else
            "lighttpd-stock";
#endif
        const msconnector_transaction_profile *profile =
            msconnector_profile_registry_find(solution_id);
        if (profile == NULL ||
            msconnector_transaction_profile_phase_route(profile,
                MSCONNECTOR_PHASE_REQUEST_HEADERS) !=
                MSCONNECTOR_TRANSACTION_PHASE_ROUTE_DIRECT ||
            msconnector_transaction_profile_phase_route(profile,
                MSCONNECTOR_PHASE_RESPONSE_HEADERS) !=
                MSCONNECTOR_TRANSACTION_PHASE_ROUTE_DIRECT) {
            log_error(srv->errh, __FILE__, __LINE__,
                "lighttpd transaction profile is missing direct P1/P3 support");
            msconnector_runtime_destroy(&p->runtime);
            return HANDLER_ERROR;
        }
        if (!msconnector_runtime_set_transaction_profile(p->runtime, profile)) {
            log_error(srv->errh, __FILE__, __LINE__,
                "lighttpd transaction profile injection failed");
            msconnector_runtime_destroy(&p->runtime);
            return HANDLER_ERROR;
        }
    }

#ifdef LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION
    request_body_mode = msconnector_runtime_request_body_mode(p->runtime);
    response_body_mode = msconnector_runtime_response_body_mode(p->runtime);
    if (request_body_mode == MSCONNECTOR_BODY_MODE_BUFFERED ||
        (response_body_mode != MSCONNECTOR_BODY_MODE_NONE &&
         response_body_mode != MSCONNECTOR_BODY_MODE_STREAMING)) {
        log_error(
            srv->errh,
            __FILE__,
            __LINE__,
            "patched lighttpd module requires request_body_mode=none or streaming and response_body_mode=none or streaming");
        msconnector_runtime_destroy(&p->runtime);
        return HANDLER_ERROR;
    }
    if (request_body_mode == MSCONNECTOR_BODY_MODE_STREAMING &&
        (p->defaults.request_body_gate == NULL ||
         buffer_is_blank(p->defaults.request_body_gate) ||
         strcmp(p->defaults.request_body_gate->ptr, "pre-upstream") != 0)) {
        log_error(
            srv->errh,
            __FILE__,
            __LINE__,
            "patched lighttpd request_body_mode=streaming requires msconnector.request-body-gate=pre-upstream");
        msconnector_runtime_destroy(&p->runtime);
        return HANDLER_ERROR;
    }
    if (request_body_mode != MSCONNECTOR_BODY_MODE_STREAMING &&
        p->defaults.request_body_gate != NULL &&
        !buffer_is_blank(p->defaults.request_body_gate)) {
        log_error(
            srv->errh,
            __FILE__,
            __LINE__,
            "msconnector.request-body-gate is only valid with request_body_mode=streaming");
        msconnector_runtime_destroy(&p->runtime);
        return HANDLER_ERROR;
    }
    if (msconnector_runtime_phase4_mode(p->runtime) == MSCONNECTOR_PHASE4_MODE_STRICT &&
        response_body_mode != MSCONNECTOR_BODY_MODE_STREAMING) {
        log_error(srv->errh, __FILE__, __LINE__,
            "patched lighttpd phase4_mode=strict requires response_body_mode=streaming");
        msconnector_runtime_destroy(&p->runtime);
        return HANDLER_ERROR;
    }
    p->request_body_hooks_enabled =
        request_body_mode == MSCONNECTOR_BODY_MODE_STREAMING;
    p->response_body_hooks_enabled =
        response_body_mode == MSCONNECTOR_BODY_MODE_STREAMING;
#else
    msconnector_runtime_request_contract(p->runtime, &request_contract);
    msconnector_runtime_response_contract(p->runtime, &response_contract);
    if (request_contract.request_body != MSCONNECTOR_MAPPER_UNSUPPORTED ||
        response_contract.response_body != MSCONNECTOR_MAPPER_UNSUPPORTED) {
        log_error(
            srv->errh,
            __FILE__,
            __LINE__,
            "stock lighttpd module requires request_body_mode=none and response_body_mode=none; rebuild lighttpd with the version-contract-selected streaming-hook patch for request streaming");
        msconnector_runtime_destroy(&p->runtime);
        return HANDLER_ERROR;
    }
#endif

    p->total_header_limit =
        msconnector_runtime_total_header_limit(p->runtime);
    p->header_count_limit =
        msconnector_runtime_header_count_limit(p->runtime);

    return HANDLER_GO_ON;
}

static handler_ctx *handler_ctx_create(plugin_data * const p) {
    handler_ctx * const ctx = calloc(1U, sizeof(*ctx));
    if (ctx == NULL) {
        return NULL;
    }
    lighttpd_modsecurity_map_storage_init(&ctx->request_storage);
    lighttpd_modsecurity_map_storage_init(&ctx->response_storage);
    ++p->host_transaction_counter;
    if (p->host_transaction_counter == 0U) {
        ++p->host_transaction_counter;
    }
    (void)snprintf(
        ctx->host_request_id,
        sizeof(ctx->host_request_id),
        "lighttpd-%ld-%lu",
        (long)getpid(),
        p->host_transaction_counter);
    return ctx;
}

static void handler_ctx_destroy(handler_ctx **ctx_ptr) {
    handler_ctx *ctx;
    if (ctx_ptr == NULL || *ctx_ptr == NULL) {
        return;
    }
    ctx = *ctx_ptr;
    if (ctx == &mod_msconnector_failed_context) {
        *ctx_ptr = NULL;
        return;
    }
    msconnector_runtime_transaction_destroy(&ctx->transaction);
    lighttpd_modsecurity_map_storage_free(&ctx->request_storage);
    lighttpd_modsecurity_map_storage_free(&ctx->response_storage);
    free(ctx);
    *ctx_ptr = NULL;
}

static handler_t mod_msconnector_error_response(
        request_st * const r,
        const msconnector_runtime * const runtime,
        msconnector_error_code code) {
    int status = msconnector_runtime_error_http_status(runtime, code);
    if (status < 400 || status > 599) {
        status = 500;
    }
    return http_status_set_err(r, status);
}

/* Preserve the terminal adapter state until request reset; a retry must not
 * create a fresh transaction or select a second response after a failure. */
static handler_t mod_msconnector_fail_request(
        request_st *r,
        const msconnector_runtime *runtime,
        handler_ctx *ctx,
        msconnector_error_code code) {
    msconnector_error error;
    handler_t result;
    if (ctx != NULL && ctx->technical_failed) return HANDLER_ERROR;
    if (ctx != NULL) ctx->technical_failed = 1;
    msconnector_error_init(&error);
    if (ctx != NULL && ctx->transaction != NULL) {
        (void)msconnector_runtime_transaction_set_response_commit_state_checked(
            ctx->transaction, r->write_queue.bytes_out > 0,
            r->resp_header_len > 0U &&
                r->write_queue.bytes_out > (off_t)r->resp_header_len, &error);
        (void)msconnector_runtime_transaction_fail(ctx->transaction,
            MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, &error);
    }
    /* Even a partial header owns the output.  HANDLER_ERROR stops the host
     * path; it does not assert that a transport abort was observed. */
    if (r->write_queue.bytes_out > 0 ||
        (ctx != NULL && ctx->host_response_attempted)) return HANDLER_ERROR;
    result = mod_msconnector_error_response(r, runtime, code);
    if (result != HANDLER_ERROR && ctx != NULL && ctx->transaction != NULL &&
        msconnector_runtime_transaction_record_failure_host_action(
            ctx->transaction, r->http_status, 0, &error) != 1)
        return HANDLER_ERROR;
    if (result != HANDLER_ERROR && ctx != NULL)
        ctx->failure_response_selected = 1;
    return result;
}

static int mod_msconnector_emit_host_transaction_id(
    request_st *r, const plugin_data *p, const handler_ctx *ctx);

/* The status of an error document, or the redirect status when the rule names a
 * target. A redirect without a usable target stays a denial. */
static int mod_msconnector_select_decision_status(
        request_st * const r,
        const msconnector_decision * const decision,
        msconnector_decision_action *action) {
    const int status = msconnector_decision_http_status(decision);

    if (msconnector_decision_is_redirect(decision) &&
        decision->redirect_url != NULL && decision->redirect_url[0] != '\0' &&
        strpbrk(decision->redirect_url, "\r\n") == NULL &&
        status >= 300 && status <= 399) {
        http_header_response_set(r, HTTP_HEADER_LOCATION,
            CONST_STR_LEN("Location"), decision->redirect_url,
            (uint32_t)strlen(decision->redirect_url));
        *action = MSCONNECTOR_DECISION_ACTION_REDIRECT;
        return status;
    }
    *action = MSCONNECTOR_DECISION_ACTION_DENY;
    return status < 400 || status > 599 ? 403 : status;
}

static handler_t mod_msconnector_apply_decision(
        request_st * const r,
        const plugin_data * const p,
        handler_ctx * const ctx,
        const msconnector_decision * const decision) {
    handler_t result;
    msconnector_error runtime_error;
    msconnector_decision_action action;
    int status;
    if (ctx != NULL && (ctx->technical_failed || ctx->api_failed)) {
        return HANDLER_ERROR;
    }
    if (!msconnector_decision_is_disruptive(decision)) {
        return HANDLER_GO_ON;
    }
    /* A parsed backend response still owns framing and queued entity bytes.
     * Replace that uncommitted response before selecting our error document;
     * selecting a status alone can leave Lighttpd waiting on the old body. */
    if (r->write_queue.bytes_out > 0) {
        return mod_msconnector_fail_request(r, p->runtime, ctx,
            MSCONNECTOR_ERROR_HOST_API_FAILURE);
    }
    if (ctx != NULL && ctx->response_processed) {
        http_response_reset(r);
        if (!mod_msconnector_emit_host_transaction_id(r, p, ctx)) {
            return mod_msconnector_fail_request(r, p->runtime, ctx,
                MSCONNECTOR_ERROR_HOST_API_FAILURE);
        }
    }
    status = mod_msconnector_select_decision_status(r, decision, &action);
    /* Response-start filters run after Lighttpd's error-document preparation.
     * Explicitly finish this empty replacement instead of awaiting the old
     * upstream Content-Length or an error-document pass that already ran.
     * A redirect has no error document either. */
    result = (ctx != NULL && ctx->response_processed) ||
            action == MSCONNECTOR_DECISION_ACTION_REDIRECT
        ? http_status_set_err_fin(r, status)
        : http_status_set_err(r, status);
    if (ctx != NULL) ctx->host_response_attempted = 1;
    if (result == HANDLER_ERROR) {
        return mod_msconnector_fail_request(r, p->runtime, ctx,
            MSCONNECTOR_ERROR_HOST_API_FAILURE);
    }

    /*
     * lighttpd applies a disruptive intervention as a redirect or as an
     * error response.  Record that actual host action only after
     * http_status_set_err() has selected the client-visible status.  This is
     * deliberately distinct from the Common decision event, which records
     * the rule engine's requested action before a host can apply it.
     */
    if (result != HANDLER_ERROR && ctx != NULL && ctx->transaction != NULL) {
        msconnector_error_init(&runtime_error);
        if (msconnector_runtime_transaction_record_host_action(
                ctx->transaction,
                decision,
                action,
                r->http_status,
                "http_status",
                0,
                &runtime_error) != 1) {
            log_error(
                r->conf.errh,
                __FILE__,
                __LINE__,
                "msconnector host-action event was not recorded: %s",
                msconnector_error_code_name(runtime_error.code));
            return mod_msconnector_fail_request(r, p->runtime, ctx, runtime_error.code);
        }
    }
    (void)p;
    return result;
}

/*
 * These response-header helpers are shared by the Stock and Patched host
 * paths.  They must remain outside the stream-hook ABI guard: Stock invokes
 * mod_msconnector_emit_host_transaction_id() from its response-start hook,
 * while only the entity-body callbacks below require the patched ABI.
 */
static int mod_msconnector_response_headers_committed(
        const request_st *r) {
    return r != NULL && r->resp_header_len > 0U &&
        r->write_queue.bytes_out >= (off_t)r->resp_header_len;
}

/*
 * The host transaction ID is created by handler_ctx_create(), never derived
 * from request metadata, and takes precedence over the legacy fallback
 * transaction_id_header.  A private runtime harness can opt in to returning
 * that host-generated value on the actual response so it can correlate one
 * wire exchange with Common Runtime evidence.  This is deliberately disabled
 * by default: the serial includes process-local information and is not a
 * general-purpose public response header.
 *
 * Use response_set rather than response_insert.  In particular, an upstream
 * response or a client-controlled request header bearing this name must not
 * yield a second or forged response value.  This function is called only
 * after the real response has been mapped into Common Runtime, so the
 * evidence header cannot influence ModSecurity response evaluation.
 */
static int mod_msconnector_emit_host_transaction_id(
        request_st * const r,
        const plugin_data * const p,
        const handler_ctx * const ctx) {
    size_t transaction_id_size;

    if (p == NULL || !p->defaults.expose_host_transaction_id) {
        return 1;
    }
    if (r == NULL || ctx == NULL || ctx->host_request_id[0] == '\0') {
        return 0;
    }
    if (mod_msconnector_response_headers_committed(r)) {
        log_error(
            r->conf.errh,
            __FILE__,
            __LINE__,
            "msconnector evidence host transaction header would be emitted after response commit");
        return 0;
    }
    transaction_id_size = strlen(ctx->host_request_id);
    if (transaction_id_size >= sizeof(ctx->host_request_id)) {
        log_error(
            r->conf.errh,
            __FILE__,
            __LINE__,
            "msconnector host transaction identifier is not bounded");
        return 0;
    }
    http_header_response_set(
        r,
        HTTP_HEADER_OTHER,
        CONST_STR_LEN("X-Msconnector-Host-Transaction-Id"),
        ctx->host_request_id,
        (uint32_t)transaction_id_size);
    return 1;
}

#ifdef LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION

typedef struct {
    handler_ctx *ctx;
    msconnector_error runtime_error;
} mod_msconnector_body_append_context;

static int mod_msconnector_append_request_body_range(
        void *userdata,
        const unsigned char *data,
        size_t size,
        char *error,
        size_t error_len) {
    mod_msconnector_body_append_context *append = userdata;

    if (msconnector_runtime_transaction_append_request_body_chunk(
            append->ctx->transaction,
            data,
            size,
            &append->runtime_error) != 1) {
        (void)snprintf(
            error,
            error_len,
            "request body append failed: %s",
            msconnector_error_code_name(append->runtime_error.code));
        return 0;
    }
    return 1;
}

static handler_t mod_msconnector_finish_request_body(
        request_st *r,
        const plugin_data *p,
        handler_ctx *ctx) {
    msconnector_decision decision;
    msconnector_error runtime_error;

    if (ctx == NULL) return HANDLER_ERROR;
    if (ctx != NULL && (ctx->technical_failed || ctx->api_failed)) return HANDLER_ERROR;
    if (ctx->request_body_finished) {
        return HANDLER_GO_ON;
    }
    msconnector_decision_init(&decision);
    msconnector_error_init(&runtime_error);
    if (msconnector_runtime_transaction_finish_request_body(
            ctx->transaction,
            &decision,
            &runtime_error) != 1) {
        log_error(
            r->conf.errh,
            __FILE__,
            __LINE__,
            "msconnector request-body finalization failed: %s",
            msconnector_error_code_name(runtime_error.code));
        return mod_msconnector_fail_request(r, p->runtime, ctx, runtime_error.code);
    }
    ctx->request_body_finished = 1;
    ctx->request_intervened = msconnector_decision_is_disruptive(&decision);
    return mod_msconnector_apply_decision(r, p, ctx, &decision);
}

static handler_t mod_msconnector_reject_request_body_gate_conflict(
        request_st *r,
        handler_ctx *ctx,
        const char *reason) {
    log_error(
        r->conf.errh,
        __FILE__,
        __LINE__,
        "msconnector pre-upstream request-body gate rejected request: %s",
        reason);
    ctx->request_body_gate_rejected = 1;
    return http_status_set_err(r, 501);
}

static handler_t mod_msconnector_prepare_request_body(
        request_st *r,
        const plugin_data *p,
        handler_ctx *ctx) {
    handler_t rc;

    if (ctx == NULL) return HANDLER_ERROR;
    if (ctx != NULL && (ctx->technical_failed || ctx->api_failed)) return HANDLER_ERROR;
    if (ctx != NULL && ctx->request_body_gate_rejected) return HANDLER_FINISHED;
    if (!p->request_body_hooks_enabled || ctx->request_body_finished) {
        return HANDLER_GO_ON;
    }
    if (r->http_version > HTTP_VERSION_1_1) {
        log_error(
            r->conf.errh,
            __FILE__,
            __LINE__,
            "patched msconnector request streaming is limited to HTTP/1.x");
        return http_status_set_err(r, 501);
    }
    if (r->reqbody_length == 0) {
        return mod_msconnector_finish_request_body(r, p, ctx);
    }
    if (r->conf.stream_request_body
        & (FDEVENT_STREAM_REQUEST | FDEVENT_STREAM_REQUEST_BUFMIN)) {
        return mod_msconnector_reject_request_body_gate_conflict(
            r, ctx, "streaming was already active before Phase-2 completion");
    }
    if (http_header_request_get(
            r, HTTP_HEADER_INCREMENTAL, CONST_STR_LEN("Incremental")) != NULL) {
        return mod_msconnector_reject_request_body_gate_conflict(
            r, ctx, "Incremental request streaming is unsupported");
    }
    if (http_header_request_get(
            r, HTTP_HEADER_UPGRADE, CONST_STR_LEN("Upgrade")) != NULL) {
        return mod_msconnector_reject_request_body_gate_conflict(
            r, ctx, "body-bearing Upgrade request streaming is unsupported");
    }

    /*
     * Keep the host request body buffered until the EOS callback has produced
     * the Phase-2 allow decision.  In particular, do not let the proxy
     * gateway's FDEVENT_STREAM_REQUEST exception connect or write upstream
     * while the decision is pending.  FDEVENT_STREAM_REQUEST_POLLIN remains
     * owned by h1_reqbody_read().
     */
    r->conf.stream_request_body &=
      ~(FDEVENT_STREAM_REQUEST | FDEVENT_STREAM_REQUEST_BUFMIN);
    rc = r->con->reqbody_read(r);
    if (rc != HANDLER_GO_ON) {
        return rc;
    }
    return ctx->request_body_finished ? HANDLER_GO_ON : HANDLER_WAIT_FOR_EVENT;
}

static handler_t mod_msconnector_handle_request_body(
        request_st *r,
        const chunkqueue *queue,
        off_t queue_offset,
        off_t length,
        off_t stream_offset,
        int eos,
        void *p_d) {
    const plugin_data *p = p_d;
    handler_ctx *ctx = r->plugin_ctx[p->id];
    mod_msconnector_body_append_context append;
    char mapper_error[256] = "";

    if (ctx != NULL && (ctx->technical_failed || ctx->api_failed)) return HANDLER_ERROR;
    if (ctx != NULL && ctx->request_body_gate_rejected) return HANDLER_FINISHED;
    if (!p->request_body_hooks_enabled || ctx == NULL ||
        ctx->transaction == NULL || ctx->request_body_finished) {
        return HANDLER_GO_ON;
    }
    if (r->conf.stream_request_body
        & (FDEVENT_STREAM_REQUEST | FDEVENT_STREAM_REQUEST_BUFMIN)) {
        return mod_msconnector_reject_request_body_gate_conflict(
            r, ctx, "streaming became active before Phase-2 completion");
    }
    if (stream_offset != ctx->request_body_next_offset) {
        mod_msconnector_record_api_failure(ctx);
        log_error(
            r->conf.errh,
            __FILE__,
            __LINE__,
            "msconnector request-body hook received a non-contiguous range");
        return mod_msconnector_fail_request(
            r, p->runtime, ctx, MSCONNECTOR_ERROR_HOST_API_FAILURE);
    }
    if (length < 0 || stream_offset < 0 ||
        (uintmax_t)length > (uintmax_t)INT64_MAX - (uintmax_t)stream_offset) {
        mod_msconnector_record_api_failure(ctx);
        return mod_msconnector_error_response(r, p->runtime,
            MSCONNECTOR_ERROR_HOST_API_FAILURE);
    }

    append.ctx = ctx;
    msconnector_error_init(&append.runtime_error);
    if (length > 0 && !lighttpd_modsecurity_visit_body_range(
            queue,
            queue_offset,
            length,
            mod_msconnector_append_request_body_range,
            &append,
            mapper_error,
            sizeof(mapper_error))) {
        mod_msconnector_record_api_failure(ctx);
        log_error(
            r->conf.errh,
            __FILE__,
            __LINE__,
            "msconnector request-body mapping failed: offset=%lld length=%lld stream_offset=%lld queue_in=%lld queue_out=%lld runtime_error=%s: %s",
            (long long)queue_offset,
            (long long)length,
            (long long)stream_offset,
            (long long)queue->bytes_in,
            (long long)queue->bytes_out,
            msconnector_error_code_name(append.runtime_error.code),
            mapper_error[0] == '\0' ? "unknown error" : mapper_error);
        return mod_msconnector_fail_request(
            r,
            p->runtime,
            ctx,
            append.runtime_error.code == MSCONNECTOR_ERROR_NONE
              ? MSCONNECTOR_ERROR_HOST_API_FAILURE : append.runtime_error.code);
    }
    ctx->request_body_next_offset += length;
    return eos ? mod_msconnector_finish_request_body(r, p, ctx) : HANDLER_GO_ON;
}

static int mod_msconnector_response_body_committed(
        const request_st *r) {
    return r != NULL && r->resp_header_len > 0U &&
        r->write_queue.bytes_out > (off_t)r->resp_header_len;
}

static plugin_body_hook_result mod_msconnector_abort_committed_response(
        request_st *r,
        const plugin_data *p,
        handler_ctx *ctx,
        msconnector_decision *decision) {
    msconnector_error runtime_error;

    if (!http_chunk_msconnector_abort_response(r)) {
        (void)mod_msconnector_fail_request(r, p->runtime, ctx,
            MSCONNECTOR_ERROR_HOST_API_FAILURE);
        return PLUGIN_BODY_HOOK_ERROR;
    }
    decision->late_intervention = 1;
    msconnector_error_init(&runtime_error);
    if (msconnector_runtime_transaction_record_host_action(
            ctx->transaction, decision,
            MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION,
            mod_msconnector_response_headers_committed(r) ? r->http_status : 0,
            "connection_aborted", 1, &runtime_error) != 1) {
        log_error(r->conf.errh, __FILE__, __LINE__,
            "msconnector Phase-4 abort host action was not recorded: %s",
            msconnector_error_code_name(runtime_error.code));
        (void)mod_msconnector_fail_request(r, p->runtime, ctx, runtime_error.code);
        return PLUGIN_BODY_HOOK_ERROR;
    }
    return PLUGIN_BODY_HOOK_ABORT;
}

static plugin_body_hook_result mod_msconnector_finish_response_body(
        request_st *r,
        const plugin_data *p,
        handler_ctx *ctx) {
    msconnector_decision decision;
    msconnector_error runtime_error;
    msconnector_late_intervention_policy policy;
    msconnector_late_intervention_action action;
    const int headers_committed = r->write_queue.bytes_out > 0;
    const int body_committed = mod_msconnector_response_body_committed(r);
    const enum msconnector_phase4_mode phase4_mode =
        msconnector_runtime_phase4_mode(p->runtime);

    if (ctx == NULL || ctx->technical_failed || ctx->api_failed) {
        return PLUGIN_BODY_HOOK_ERROR;
    }
    if (ctx->response_body_finished) {
        return PLUGIN_BODY_HOOK_CONTINUE;
    }
    msconnector_error_init(&runtime_error);
    if (msconnector_runtime_transaction_set_response_commit_state_checked(
            ctx->transaction, headers_committed, body_committed,
            &runtime_error) != 1) {
        (void)mod_msconnector_fail_request(r, p->runtime, ctx, runtime_error.code);
        return PLUGIN_BODY_HOOK_ERROR;
    }
    msconnector_decision_init(&decision);
    msconnector_error_init(&runtime_error);
    if (msconnector_runtime_transaction_finish_response_body(
            ctx->transaction,
            &decision,
            &runtime_error) != 1) {
        log_error(
            r->conf.errh,
            __FILE__,
            __LINE__,
            "msconnector response-body finalization failed: %s",
            msconnector_error_code_name(runtime_error.code));
        (void)mod_msconnector_fail_request(r, p->runtime, ctx, runtime_error.code);
        return PLUGIN_BODY_HOOK_ERROR;
    }
    ctx->response_body_finished = 1;
    if (!msconnector_decision_is_disruptive(&decision)) {
        return PLUGIN_BODY_HOOK_CONTINUE;
    }
    /* Native Reject and technical engine failures are never downgraded by
     * Safe's late-rule policy. A committed Reject uses the observed H1 stop. */
    if (decision.status == MSCONNECTOR_STATUS_ERROR) {
        (void)mod_msconnector_fail_request(r, p->runtime, ctx,
            MSCONNECTOR_ERROR_MODSECURITY_FAILURE);
        return PLUGIN_BODY_HOOK_ERROR;
    }
    if (msconnector_decision_is_body_limit(&decision)) {
        if (headers_committed) {
            return mod_msconnector_abort_committed_response(r, p, ctx, &decision);
        }
        return mod_msconnector_apply_decision(r, p, ctx, &decision) == HANDLER_ERROR
            ? PLUGIN_BODY_HOOK_ERROR : PLUGIN_BODY_HOOK_ABORT;
    }
    if (phase4_mode == MSCONNECTOR_PHASE4_MODE_OFF) {
        return mod_msconnector_apply_decision(r, p, ctx, &decision) == HANDLER_ERROR
            ? PLUGIN_BODY_HOOK_ERROR : PLUGIN_BODY_HOOK_ABORT;
    }

    msconnector_late_intervention_policy_init(&policy);
    action = msconnector_late_intervention_resolve(
        &policy,
        headers_committed,
        body_committed,
        phase4_mode == MSCONNECTOR_PHASE4_MODE_STRICT);

    if (action == MSCONNECTOR_LATE_INTERVENTION_ABORT_CONNECTION) {
        return mod_msconnector_abort_committed_response(r, p, ctx, &decision);
    }

    if (action == MSCONNECTOR_LATE_INTERVENTION_DENY_IF_POSSIBLE) {
        /* No response byte has committed yet.  Keep the ordinary pre-commit
         * disposition instead of calling it a late log-only downgrade.  The
         * entity callback uses its own result enum, so stop the core append
         * after Lighttpd has accepted the selected error response. */
        return mod_msconnector_apply_decision(r, p, ctx, &decision) == HANDLER_ERROR
            ? PLUGIN_BODY_HOOK_ERROR : PLUGIN_BODY_HOOK_ABORT;
    }

    /* The post-commit path preserves the visible response and records the
     * real safe downgrade instead of fabricating a late 403. */
    decision.late_intervention = 1;
    msconnector_error_init(&runtime_error);
    if (msconnector_runtime_transaction_record_host_action(
            ctx->transaction,
            &decision,
            MSCONNECTOR_DECISION_ACTION_LOG_ONLY,
            r->http_status >= 100 && r->http_status <= 599 ? r->http_status : 200,
            "log_only",
            0,
            &runtime_error) != 1) {
        log_error(
            r->conf.errh,
            __FILE__,
            __LINE__,
            "msconnector Phase-4 log-only host action was not recorded: %s",
            msconnector_error_code_name(runtime_error.code));
        (void)mod_msconnector_fail_request(r, p->runtime, ctx, runtime_error.code);
        return PLUGIN_BODY_HOOK_ERROR;
    }
    return PLUGIN_BODY_HOOK_CONTINUE;
}

/* Lighttpd sends a response as soon as it is started and may be streamed.
 * Without these per-request flags it waits for the end of the response, which
 * keeps the headers and the first bytes back until Phase 4 has decided. */
static void mod_msconnector_hold_response(
        request_st * const r,
        const plugin_data * const p,
        handler_ctx * const ctx) {
    const unsigned short flags = r->conf.stream_response_body &
        (FDEVENT_STREAM_RESPONSE | FDEVENT_STREAM_RESPONSE_BUFMIN);
    const buffer * const type = http_header_response_get(r,
        HTTP_HEADER_CONTENT_TYPE, CONST_STR_LEN("Content-Type"));

    if (flags == 0 || r->write_queue.bytes_out > 0 ||
        !msconnector_phase4_hold_applies(
            msconnector_runtime_phase4_mode(p->runtime),
            type == NULL ? NULL : type->ptr,
            type == NULL ? 0U : buffer_clen(type),
            (int64_t)r->resp_body_scratchpad)) {
        return;
    }
    ctx->held_stream_flags = flags;
    r->conf.stream_response_body &= (unsigned short)~flags;
}

static void mod_msconnector_release_response(
        request_st * const r, handler_ctx * const ctx) {
    r->conf.stream_response_body |= ctx->held_stream_flags;
    ctx->held_stream_flags = 0;
}

static plugin_body_hook_result mod_msconnector_handle_response_body(
        request_st *r,
        const unsigned char *data,
        size_t length,
        off_t stream_offset,
        int eos,
        void *p_d) {
    plugin_data *p = p_d;
    handler_ctx *ctx = r->plugin_ctx[p->id];
    msconnector_error runtime_error;
    handler_t response_start_result;

    if (ctx != NULL && (ctx->technical_failed || ctx->api_failed)) return PLUGIN_BODY_HOOK_ERROR;
    if (!p->response_body_hooks_enabled || ctx == NULL ||
        ctx->transaction == NULL || ctx->request_intervened ||
        ctx->response_body_finished) {
        return PLUGIN_BODY_HOOK_CONTINUE;
    }
    /* mod_proxy may append its first borrowed entity range before the normal
     * response-start dispatch reaches this module.  Map the already-parsed
     * response headers synchronously here; do not defer or retain the body.
     * The ordinary response-start hook becomes a no-op once this succeeds. */
    if (!ctx->response_processed) {
        response_start_result = mod_msconnector_process_response_headers(r, p);
        if (response_start_result == HANDLER_ERROR || !ctx->response_processed) {
            mod_msconnector_record_api_failure(ctx);
            log_error(
                r->conf.errh,
                __FILE__,
                __LINE__,
                "msconnector response headers were not available before an entity-body range");
            (void)mod_msconnector_fail_request(r, p->runtime, ctx,
                MSCONNECTOR_ERROR_HOST_API_FAILURE);
            return PLUGIN_BODY_HOOK_ERROR;
        }
        if (response_start_result != HANDLER_GO_ON) {
            return PLUGIN_BODY_HOOK_ABORT;
        }
        mod_msconnector_hold_response(r, p, ctx);
    }
    if (stream_offset != ctx->response_body_next_offset ||
        stream_offset < 0 ||
        (uintmax_t)length > (uintmax_t)INT64_MAX - (uintmax_t)stream_offset ||
        (length > 0U && data == NULL)) {
        mod_msconnector_record_api_failure(ctx);
        log_error(
            r->conf.errh,
            __FILE__,
            __LINE__,
            "msconnector entity-body hook received an invalid or non-contiguous range");
        (void)mod_msconnector_fail_request(r, p->runtime, ctx, MSCONNECTOR_ERROR_HOST_API_FAILURE);
        return PLUGIN_BODY_HOOK_ERROR;
    }
    msconnector_error_init(&runtime_error);
    if (msconnector_runtime_transaction_set_response_commit_state_checked(
            ctx->transaction,
            r->write_queue.bytes_out > 0,
            mod_msconnector_response_body_committed(r), &runtime_error) != 1) {
        (void)mod_msconnector_fail_request(r, p->runtime, ctx, runtime_error.code);
        return PLUGIN_BODY_HOOK_ERROR;
    }
    msconnector_error_init(&runtime_error);
    if (length > 0U && msconnector_runtime_transaction_append_response_body_chunk(
            ctx->transaction,
            data,
            length,
            &runtime_error) != 1) {
        log_error(
            r->conf.errh,
            __FILE__,
            __LINE__,
            "msconnector entity-body append failed: %s",
            msconnector_error_code_name(runtime_error.code));
        (void)mod_msconnector_fail_request(r, p->runtime, ctx, runtime_error.code);
        return PLUGIN_BODY_HOOK_ERROR;
    }
    ctx->response_body_next_offset += (off_t)length;
    if (eos || msconnector_runtime_transaction_response_body_rejected(
            ctx->transaction)) {
        return mod_msconnector_finish_response_body(r, p, ctx);
    }
    if (ctx->response_body_next_offset > (off_t)MSCONNECTOR_PHASE4_HOLD_BYTES) {
        mod_msconnector_release_response(r, ctx);
    }
    return PLUGIN_BODY_HOOK_CONTINUE;
}

static plugin_body_hook_result mod_msconnector_handle_response_abort(
        request_st *r,
        plugin_response_abort_reason reason,
        void *p_d) {
    const plugin_data *p = p_d;
    handler_ctx *ctx = r->plugin_ctx[p->id];
    msconnector_error runtime_error;

    if (ctx != NULL && (ctx->technical_failed || ctx->api_failed)) return PLUGIN_BODY_HOOK_ERROR;
    if (reason != PLUGIN_RESPONSE_ABORT_UPSTREAM_EOF ||
        !p->response_body_hooks_enabled || ctx == NULL ||
        ctx->transaction == NULL || ctx->response_body_finished ||
        ctx->response_body_aborted) {
        return PLUGIN_BODY_HOOK_CONTINUE;
    }

    /* This is deliberately not the normal EOS callback: an upstream EOF
     * before Content-Length/dechunk completion is a typed abort event.  The
     * host owns the fail-closed response and request reset owns destruction. */
    ctx->response_body_aborted = 1;
    ctx->api_failed = 1;
    msconnector_error_init(&runtime_error);
    if (msconnector_runtime_transaction_cancel(ctx->transaction, 1, &runtime_error) != 1) {
        log_error(r->conf.errh, __FILE__, __LINE__,
            "msconnector upstream disconnect was not recorded: %s",
            msconnector_error_code_name(runtime_error.code));
        (void)mod_msconnector_fail_request(r, p->runtime, ctx, runtime_error.code);
        return PLUGIN_BODY_HOOK_ERROR;
    }
    log_error(
        r->conf.errh,
        __FILE__,
        __LINE__,
        "msconnector event=upstream_eof response-body-abort host-transaction-id=%s offset=%lld",
        ctx->host_request_id,
        (long long)ctx->response_body_next_offset);
    {
        msconnector_error error;
        msconnector_error_init(&error);
        (void)msconnector_runtime_transaction_fail(ctx->transaction,
            MSCONNECTOR_TRANSACTION_ERROR_UPSTREAM_DISCONNECT, &error);
        (void)mod_msconnector_fail_request(r, p->runtime, ctx,
            MSCONNECTOR_ERROR_HOST_API_FAILURE);
    }
    return PLUGIN_BODY_HOOK_ERROR;
}

#endif

/*
 * `response_body_mode=none` means no decoded response entity ever reaches
 * Common Runtime.  At real request reset, after lighttpd has completed or
 * abandoned the host response stream, close the lifecycle as unobserved. The
 * dedicated Runtime API never calls libmodsecurity's response-body processing
 * API and must not be used as Phase-4 evidence.
 */
static handler_t mod_msconnector_finish_uninspected_response_body(
        request_st *r,
        handler_ctx *ctx) {
    msconnector_error runtime_error;

    if (ctx->response_body_finished) {
        return HANDLER_GO_ON;
    }
    msconnector_error_init(&runtime_error);
    if (msconnector_runtime_transaction_finish_unobserved_response_body(
            ctx->transaction,
            &runtime_error) != 1) {
        log_error(
            r->conf.errh,
            __FILE__,
            __LINE__,
            "msconnector unobserved response-body completion failed: %s",
            msconnector_error_code_name(runtime_error.code));
        return HANDLER_ERROR;
    }
    ctx->response_body_finished = 1;
    return HANDLER_GO_ON;
}

static int mod_msconnector_headers_exceed_limit(
        const array * const headers, size_t count_limit, size_t byte_limit) {
    size_t total = 0U;

    if (headers->used > count_limit) {
        return 1;
    }
    for (uint32_t index = 0U; index < headers->used; ++index) {
        const data_string * const header =
            (const data_string *)headers->data[index];
        total += (size_t)buffer_clen(&header->key) +
            (size_t)buffer_clen(&header->value);
    }
    return byte_limit > 0U && total > byte_limit;
}

REQUEST_FUNC(mod_msconnector_handle_uri_clean) {
    plugin_data * const p = p_d;
    handler_ctx **ctx_slot;
    handler_ctx *ctx;
    msconnector_request_mapper_contract contract;
    msconnector_decision decision;
    msconnector_error runtime_error;
    char mapper_error[256] = "";

    if (!p->defaults.enabled || p->runtime == NULL) {
        return HANDLER_GO_ON;
    }
#ifdef LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION
    if (r->http_version > HTTP_VERSION_1_1) {
        log_error(
            r->conf.errh,
            __FILE__,
            __LINE__,
            "patched msconnector full lifecycle is limited to HTTP/1.x; HTTP/2 uses a multiplexed output queue");
        return http_status_set_err(r, 501);
    }
#endif
    ctx_slot = (handler_ctx **)&r->plugin_ctx[p->id];
    if (*ctx_slot != NULL) {
        if ((*ctx_slot)->technical_failed || (*ctx_slot)->api_failed) return HANDLER_ERROR;
        if ((*ctx_slot)->request_body_gate_rejected) return HANDLER_FINISHED;
#ifdef LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION
        return mod_msconnector_prepare_request_body(r, p, *ctx_slot);
#else
        return HANDLER_GO_ON;
#endif
    }
    ctx = handler_ctx_create(p);
    if (ctx == NULL) {
        *ctx_slot = &mod_msconnector_failed_context;
        return r->write_queue.bytes_out > 0 ? HANDLER_ERROR :
            mod_msconnector_error_response(r, p->runtime, MSCONNECTOR_ERROR_INTERNAL);
    }
    *ctx_slot = ctx;

    msconnector_runtime_request_contract(p->runtime, &contract);
#ifndef LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION
    contract.request_body = MSCONNECTOR_MAPPER_UNSUPPORTED;
#endif
    if (p->header_count_limit > 0U &&
        p->header_count_limit < contract.max_header_count) {
        contract.max_header_count = p->header_count_limit;
    }
    if (!lighttpd_modsecurity_map_request(
            r,
            &contract,
            p->total_header_limit,
            &ctx->request_storage,
            &ctx->request,
            mapper_error,
            sizeof(mapper_error))) {
        log_error(
            r->conf.errh,
            __FILE__,
            __LINE__,
            "msconnector request mapping failed: %s",
            mapper_error[0] == '\0' ? "unknown error" : mapper_error);
        return mod_msconnector_fail_request(
            r,
            p->runtime,
            ctx,
            mod_msconnector_headers_exceed_limit(&r->rqst_headers,
                contract.max_header_count, p->total_header_limit)
              ? MSCONNECTOR_ERROR_HEADER_TOO_LARGE
              : MSCONNECTOR_ERROR_HOST_API_FAILURE);
    }

    msconnector_error_init(&runtime_error);
    msconnector_decision_init(&decision);
#ifdef LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION
    if (msconnector_runtime_transaction_begin_request_stream(
#else
    if (msconnector_runtime_transaction_begin(
#endif
            p->runtime,
            &ctx->request,
            ctx->host_request_id,
            &ctx->transaction,
            &decision,
            &runtime_error) != 1) {
        log_error(
            r->conf.errh,
            __FILE__,
            __LINE__,
            "msconnector transaction begin failed: %s",
            msconnector_error_code_name(runtime_error.code));
        return mod_msconnector_fail_request(
            r, p->runtime, ctx, runtime_error.code);
    }
    {
        const handler_t rc = mod_msconnector_apply_decision(r, p, ctx, &decision);
        ctx->request_intervened = msconnector_decision_is_disruptive(&decision);
        if (rc != HANDLER_GO_ON) {
            return rc;
        }
    }
#ifdef LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION
    return mod_msconnector_prepare_request_body(r, p, ctx);
#else
    return HANDLER_GO_ON;
#endif
}

static handler_t mod_msconnector_process_response_headers(
        request_st * const r, void * const p_d) {
    const plugin_data * const p = p_d;
    handler_ctx *ctx;
    msconnector_response_mapper_contract contract;
    msconnector_decision decision;
    msconnector_error runtime_error;
    char mapper_error[256] = "";

    if (!p->defaults.enabled || p->runtime == NULL) {
        return HANDLER_GO_ON;
    }
    ctx = r->plugin_ctx[p->id];
    if (ctx != NULL && (ctx->technical_failed || ctx->api_failed)) {
        /* Permit the error document already selected by fail_request to reach
         * the client.  The terminal context still forbids another engine call. */
        return ctx->technical_failed &&
            ctx->failure_response_selected ? HANDLER_GO_ON : HANDLER_ERROR;
    }
    if (ctx == NULL || ctx->transaction == NULL || ctx->response_processed) {
        return HANDLER_GO_ON;
    }

    /*
     * P1/P2 interventions reach this hook after Lighttpd has created its
     * error document.  That construction clears earlier response headers, so
     * emit the opt-in evidence header here rather than during request setup.
     */
    if (ctx->request_intervened || ctx->request_body_gate_rejected) {
        return mod_msconnector_emit_host_transaction_id(r, p, ctx)
            ? HANDLER_GO_ON : HANDLER_ERROR;
    }

    msconnector_runtime_response_contract(p->runtime, &contract);
#ifndef LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION
    contract.response_body = MSCONNECTOR_MAPPER_UNSUPPORTED;
#endif
    if (p->header_count_limit > 0U &&
        p->header_count_limit < contract.max_header_count) {
        contract.max_header_count = p->header_count_limit;
    }
    if (!lighttpd_modsecurity_map_response(
            r,
            &contract,
            p->total_header_limit,
            &ctx->response_storage,
            &ctx->response,
            mapper_error,
            sizeof(mapper_error))) {
        mod_msconnector_record_api_failure(ctx);
        log_error(
            r->conf.errh,
            __FILE__,
            __LINE__,
            "msconnector response mapping failed: %s",
            mapper_error[0] == '\0' ? "unknown error" : mapper_error);
        return mod_msconnector_fail_request(
            r,
            p->runtime,
            ctx,
            MSCONNECTOR_ERROR_HOST_API_FAILURE);
    }

    msconnector_error_init(&runtime_error);
    msconnector_decision_init(&decision);
    if (msconnector_runtime_transaction_process_response_headers(
            ctx->transaction,
            &ctx->response,
            &decision,
            &runtime_error) != 1) {
        log_error(
            r->conf.errh,
            __FILE__,
            __LINE__,
            "msconnector response processing failed: %s",
            msconnector_error_code_name(runtime_error.code));
        return mod_msconnector_fail_request(
            r, p->runtime, ctx, runtime_error.code);
    }
    ctx->response_processed = 1;
    if (!mod_msconnector_emit_host_transaction_id(r, p, ctx)) {
        return mod_msconnector_fail_request(r, p->runtime, ctx,
            MSCONNECTOR_ERROR_HOST_API_FAILURE);
    }
    return mod_msconnector_apply_decision(r, p, ctx, &decision);
}

#ifdef LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION
static int mod_msconnector_append_response_body_range(
        void *userdata,
        const unsigned char *data,
        size_t size,
        char *error,
        size_t error_len) {
    mod_msconnector_body_append_context *append = userdata;

    if (msconnector_runtime_transaction_append_response_body_chunk(
            append->ctx->transaction, data, size, &append->runtime_error) != 1) {
        (void)snprintf(error, error_len, "%s",
            msconnector_error_code_name(append->runtime_error.code));
        return 0;
    }
    return 1;
}

/* Lighttpd builds its own error pages, and empties 204 and 304 responses,
 * without the entity hooks. Such a response is complete when it starts, so
 * Phase 4 inspects what is queued for it here. */
static handler_t mod_msconnector_inspect_host_response(
        request_st * const r,
        const plugin_data * const p,
        handler_ctx * const ctx) {
    mod_msconnector_body_append_context append;
    const off_t length = chunkqueue_length(&r->write_queue);
    char mapper_error[256] = "";

    append.ctx = ctx;
    msconnector_error_init(&append.runtime_error);
    if (length > 0 && !lighttpd_modsecurity_visit_body_range(
            &r->write_queue, 0, length,
            mod_msconnector_append_response_body_range, &append,
            mapper_error, sizeof(mapper_error))) {
        log_error(r->conf.errh, __FILE__, __LINE__,
            "msconnector response-body mapping failed: %s", mapper_error);
        return mod_msconnector_fail_request(r, p->runtime, ctx,
            append.runtime_error.code == MSCONNECTOR_ERROR_NONE
              ? MSCONNECTOR_ERROR_HOST_API_FAILURE : append.runtime_error.code);
    }
    return mod_msconnector_finish_response_body(r, p, ctx) ==
            PLUGIN_BODY_HOOK_ERROR && !ctx->failure_response_selected
        ? HANDLER_ERROR : HANDLER_GO_ON;
}
#endif

REQUEST_FUNC(mod_msconnector_handle_response_start) {
    const handler_t result = mod_msconnector_process_response_headers(r, p_d);
#ifdef LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION
    const plugin_data * const p = p_d;
    handler_ctx * const ctx = r->plugin_ctx[p->id];

    if (result == HANDLER_GO_ON && p->response_body_hooks_enabled &&
        ctx != NULL && ctx->transaction != NULL && ctx->response_processed &&
        !ctx->technical_failed && !ctx->api_failed &&
        !ctx->host_response_attempted && !ctx->response_body_finished &&
        !ctx->response_body_aborted && r->resp_body_finished == 1 &&
        ctx->response_body_next_offset == 0) {
        return mod_msconnector_inspect_host_response(r, p, ctx);
    }
#endif
    return result;
}

REQUEST_FUNC(mod_msconnector_handle_request_reset) {
    const plugin_data * const p = p_d;
    handler_ctx **ctx_slot = (handler_ctx **)&r->plugin_ctx[p->id];
    handler_ctx *ctx = *ctx_slot;
    msconnector_error runtime_error;
    int defer_transaction_finish = 0;
    handler_t result = HANDLER_GO_ON;

    if (ctx == NULL) {
        return HANDLER_GO_ON;
    }
    if (ctx->technical_failed || ctx->api_failed) {
        handler_ctx_destroy(ctx_slot);
        return HANDLER_ERROR;
    }
    if (ctx->transaction != NULL) {
        /* Stock and body-mode=none paths have no body callback to report output
         * commitment.  Reset observes the real host counters before logging. */
        msconnector_error_init(&runtime_error);
        if (ctx->response_processed && !ctx->host_response_attempted &&
            !ctx->response_body_finished &&
            msconnector_runtime_transaction_set_response_commit_state_checked(
                ctx->transaction, r->write_queue.bytes_out > 0,
                r->resp_header_len > 0U &&
                    r->write_queue.bytes_out > (off_t)r->resp_header_len,
                &runtime_error) != 1) {
            ctx->api_failed = 1;
            log_error(r->conf.errh, __FILE__, __LINE__,
                "msconnector reset commit-state synchronization failed: %s",
                msconnector_error_code_name(runtime_error.code));
            handler_ctx_destroy(ctx_slot);
            return HANDLER_ERROR;
        }
#ifdef LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION
        /* An applied disruptive P3 decision is already terminal.  Reset must
         * finish logging/cleanup without starting another body phase or
         * treating the deliberately replaced response as a missing EOS. */
        if (!ctx->host_response_attempted && !p->response_body_hooks_enabled &&
            ctx->response_processed && !ctx->response_body_finished &&
            mod_msconnector_finish_uninspected_response_body(r, ctx) != HANDLER_GO_ON) {
            result = HANDLER_ERROR;
            defer_transaction_finish = 1;
            log_error(
                r->conf.errh,
                __FILE__,
                __LINE__,
                "msconnector could not complete unobserved response lifecycle before reset");
        }
        else if (!ctx->host_response_attempted && p->response_body_hooks_enabled &&
                 ctx->response_processed && !ctx->response_body_finished) {
            /* A disconnect/reset did not reach the entity EOS callback.  Do
             * not synthesize Phase-4 completion from request reset.  Defer
             * the single bounded finish attempt to handler_ctx_destroy(),
             * which also performs native transaction cleanup exactly once. */
            defer_transaction_finish = 1;
            result = HANDLER_ERROR;
            if (!ctx->response_body_aborted) {
                log_error(
                    r->conf.errh,
                    __FILE__,
                    __LINE__,
                    "msconnector entity-body lifecycle ended without EOS; no synthetic Phase-4 finalization was emitted");
            }
        }
#else
        if (!ctx->host_response_attempted &&
            ctx->response_processed && !ctx->response_body_finished &&
            mod_msconnector_finish_uninspected_response_body(r, ctx) != HANDLER_GO_ON) {
            result = HANDLER_ERROR;
            defer_transaction_finish = 1;
            log_error(
                r->conf.errh,
                __FILE__,
                __LINE__,
                "msconnector could not complete unobserved response lifecycle before reset");
        }
#endif
        if (!defer_transaction_finish) {
            msconnector_error_init(&runtime_error);
            const int finish_result = ctx->request_body_gate_rejected
                ? msconnector_runtime_transaction_finish_host_rejected_request_body(
                    ctx->transaction, &runtime_error)
                : msconnector_runtime_transaction_finish(
                    ctx->transaction, &runtime_error);
            if (finish_result != 1) {
                const char *operation = ctx->request_body_gate_rejected
                    ? "rejected request-body gate logging finalization"
                    : "transaction finish";
                result = HANDLER_ERROR;
                log_error(
                    r->conf.errh,
                    __FILE__,
                    __LINE__,
                    "msconnector %s failed: %s",
                    operation,
                    msconnector_error_code_name(runtime_error.code));
            }
        }
    }
    handler_ctx_destroy(ctx_slot);
    return result;
}

/* lighttpd stops the reset hooks at the first result other than
 * HANDLER_GO_ON and runs them in reverse module order. An error here would
 * skip the reset of mod_proxy and leave its backend state on the request, which
 * lighttpd reuses. Failures are logged where they occur, so the chain goes on. */
REQUEST_FUNC(mod_msconnector_request_reset_hook) {
    (void)mod_msconnector_handle_request_reset(r, p_d);
    return HANDLER_GO_ON;
}
