/* SPDX-License-Identifier: Apache-2.0 */
/* Common runtime module: ModSecurity engine callbacks and the runtime lifecycle. */
#include "msconnector_runtime_internal.h"

static int native_init(void *userdata, msconnector_error *error) {
    msconnector_runtime *runtime = userdata;

    if (runtime == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "runtime is required", "runtime");
    }
    runtime->modsecurity = msc_init();
    if (runtime->modsecurity == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_RUNTIME_UNAVAILABLE,
            "msc_init failed", "libmodsecurity");
    }
    msc_set_connector_info(runtime->modsecurity, runtime->connector_name);
    return 1;
}
static void native_cleanup(void *userdata) {
    msconnector_runtime *runtime = userdata;
    if (runtime != NULL && runtime->modsecurity != NULL) {
        msc_cleanup(runtime->modsecurity);
        runtime->modsecurity = NULL;
    }
}
static void *native_create_rules(void *userdata, msconnector_error *error) {
    (void)userdata;
    RulesSet *rules = msc_create_rules_set();
    if (rules == NULL) {
        (void)runtime_error(error, MSCONNECTOR_ERROR_RULE_LOAD_FAILED,
            "msc_create_rules_set failed", "libmodsecurity");
    }
    return rules;
}
static void native_destroy_rules(void *userdata, void *rules_set) {
    (void)userdata;
    if (rules_set != NULL) {
        (void)msc_rules_cleanup((RulesSet *)rules_set);
    }
}
static void *native_new_transaction(
    void *userdata,
    void *rules_set,
    const char *transaction_id,
    msconnector_error *error) {
    msconnector_runtime *runtime = userdata;
    msconnector_native_transaction *native;
    native = calloc(1U, sizeof(*native));
    if (native == NULL) {
        (void)runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "transaction allocation failed", "libmodsecurity");
        return NULL;
    }
    native->transaction = string_is_empty(transaction_id)
        ? msc_new_transaction(runtime->modsecurity, (RulesSet *)rules_set, NULL)
        : msc_new_transaction_with_id(runtime->modsecurity, (RulesSet *)rules_set,
              transaction_id, NULL);
    if (native->transaction == NULL) {
        free(native);
        (void)runtime_error(error, MSCONNECTOR_ERROR_MODSECURITY_FAILURE,
            "msc_new_transaction failed", "libmodsecurity");
        return NULL;
    }
    return native;
}
static void native_free_transaction(void *userdata, void *native_transaction) {
    msconnector_native_transaction *native = native_transaction;
    (void)userdata;
    if (native != NULL) {
        if (native->transaction != NULL) {
            msc_transaction_cleanup(native->transaction);
        }
        msconnector_secure_zero(native, sizeof(*native));
        free(native);
    }
}
/*
 * libmodsecurity reports SecRequestBodyLimitAction Reject as a disruptive
 * request-body intervention, but uses 403 for its status. Preserve all
 * ordinary rule actions: only the exact no-redirect body-limit signature has
 * the HTTP request-entity semantics of 413 and is rule-ID-free.
 */
static int native_is_request_body_limit_rejection(
    enum msconnector_phase phase,
    const ModSecurityIntervention *intervention) {
    msconnector_intervention common_intervention;

    if (intervention == NULL) {
        return 0;
    }
    common_intervention = msconnector_intervention_make(
        intervention->disruptive, intervention->status, intervention->url,
        intervention->log);
    return msconnector_intervention_is_request_body_limit_rejection(phase,
        &common_intervention);
}
static int native_copy_redirect_target(
    msconnector_native_transaction *native,
    const char *url,
    msconnector_error *error) {
    int length;
    if (!msconnector_intervention_has_redirect_url(url)) {
        return 1;
    }
    length = snprintf(native->redirect_url, sizeof(native->redirect_url), "%s", url);
    if (length < 0 || (size_t)length >= sizeof(native->redirect_url)) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "redirect target exceeds the native runtime limit", "runtime");
    }
    return 1;
}
static void native_capture_rule_id(
    msconnector_native_transaction *native,
    const ModSecurityIntervention *intervention) {
    if (intervention->log != NULL) {
        (void)msconnector_rule_id_extract_for_transaction(native->transaction,
            intervention->log, native->rule_id, sizeof(native->rule_id));
    }
}
/* Validate the unnormalized C API result before any rule/limit mapping. */
static const char *native_intervention_validation_error(
    int intervention_result,
    const ModSecurityIntervention *intervention) {
    if (intervention_result != 0 && intervention_result != 1) {
        return "invalid native intervention result";
    }
    if (intervention->disruptive != 0 && intervention->disruptive != 1) {
        return "invalid native disruptive intervention flag";
    }
    return NULL;
}
static int native_decision(
    const msconnector_runtime *runtime,
    msconnector_native_transaction *native,
    enum msconnector_phase phase,
    int response_append_active,
    msconnector_decision *decision,
    msconnector_error *error) {
    ModSecurityIntervention intervention;
    msconnector_intervention common_intervention;
    int intervention_result;
    int disruptive;
    int body_limit;
    int response_limit;
    const char *validation_error;

    memset(&intervention, 0, sizeof(intervention));
    intervention.status = 200;
    native->rule_id[0] = '\0';
    native->reason[0] = '\0';
    native->redirect_url[0] = '\0';
    intervention_result = msc_intervention(native->transaction, &intervention);
    validation_error = native_intervention_validation_error(intervention_result, &intervention);
    if (validation_error != NULL) {
        msc_intervention_cleanup(&intervention);
        return runtime_error(error, MSCONNECTOR_ERROR_MODSECURITY_FAILURE,
            validation_error, "msc_intervention");
    }
    disruptive = intervention_result == 1 && intervention.disruptive == 1;
    body_limit = native_is_request_body_limit_rejection(phase, &intervention);
    if (disruptive) {
        /* Correlate a real rule before classifying the supported append-only
         * native limit. Log wording is not a limit signal. */
        native_capture_rule_id(native, &intervention);
        common_intervention = msconnector_intervention_make(intervention.disruptive,
            intervention.status, intervention.url, intervention.log);
        response_limit = msconnector_intervention_is_response_body_limit_rejection(phase,
            &common_intervention, native->rule_id, response_append_active,
            phase == MSCONNECTOR_PHASE_RESPONSE_BODY && !response_append_active);
        if (response_append_active && !response_limit) {
            msc_intervention_cleanup(&intervention);
            return runtime_error(error, MSCONNECTOR_ERROR_MODSECURITY_FAILURE,
                "unexpected disruptive response append intervention", "msc_intervention");
        }
        int intervention_status = msconnector_intervention_normalize_status(
            intervention.url, intervention.status,
            runtime->config.default_block_status);
        (void)snprintf(native->reason, sizeof(native->reason), "%s",
            "ModSecurity rule requested an intervention");
        if (!native_copy_redirect_target(native, intervention.url, error)) {
            msc_intervention_cleanup(&intervention);
            return 0;
        }
        if (body_limit) {
            msconnector_decision_set_body_limit(decision, intervention.status, native->reason);
        } else if (response_limit) {
            msconnector_decision_set_response_body_limit(decision, native->reason);
        } else {
            common_intervention = msconnector_intervention_make(
                1,
                intervention_status,
                native->redirect_url[0] == '\0' ? NULL : native->redirect_url,
                native->reason);
            if (!msconnector_decision_from_intervention(
                    decision,
                    &common_intervention,
                    phase,
                    native->rule_id[0] == '\0' ? NULL : native->rule_id,
                    native->reason)) {
                msc_intervention_cleanup(&intervention);
                return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
                    "failed to map intervention", "runtime");
            }
        }
    } else {
        msconnector_decision_set_allow(decision);
        decision->phase = phase;
    }
    msc_intervention_cleanup(&intervention);
    return 1;
}
static const char *http_version_without_prefix(const char *version) {
    if (string_is_empty(version)) {
        return "1.1";
    }
    return strncmp(version, "HTTP/", 5U) == 0 ? version + 5 : version;
}
static int native_process_connection(
    void *userdata,
    void *native_transaction,
    const msconnector_request *request,
    msconnector_decision *decision,
    msconnector_error *error) {
    msconnector_native_transaction *native = native_transaction;
    const msconnector_runtime *runtime = userdata;
    if (msc_process_connection(native->transaction,
            request->client.address, request->client.port,
            request->server.address, request->server.port) != 1 ||
        msc_process_uri(native->transaction, request->uri, request->method,
            http_version_without_prefix(request->http_version)) != 1) {
        return runtime_error(error, MSCONNECTOR_ERROR_MODSECURITY_FAILURE,
            "connection or URI processing failed", "libmodsecurity");
    }
    if (!string_is_empty(request->hostname) &&
        msc_set_request_hostname(native->transaction,
            (const unsigned char *)request->hostname) != 1) {
        return runtime_error(error, MSCONNECTOR_ERROR_MODSECURITY_FAILURE,
            "request hostname mapping failed", "libmodsecurity");
    }
    return native_decision(runtime, native, MSCONNECTOR_PHASE_URI, 0, decision, error);
}
static int native_process_request_headers(
    void *userdata,
    void *native_transaction,
    const msconnector_request *request,
    msconnector_decision *decision,
    msconnector_error *error) {
    msconnector_native_transaction *native = native_transaction;
    const msconnector_runtime *runtime = userdata;
    for (size_t index = 0U; index < request->header_count; ++index) {
        const msconnector_header *header = &request->headers[index];
        if (msc_add_n_request_header(native->transaction,
                (const unsigned char *)header->name, header->name_size,
                (const unsigned char *)header->value, header->value_size) != 1) {
            return runtime_error(error, MSCONNECTOR_ERROR_MODSECURITY_FAILURE,
                "request header mapping failed", "libmodsecurity");
        }
    }
    if (msc_process_request_headers(native->transaction) != 1) {
        return runtime_error(error, MSCONNECTOR_ERROR_MODSECURITY_FAILURE,
            "request header processing failed", "libmodsecurity");
    }
    return native_decision(runtime, native, MSCONNECTOR_PHASE_REQUEST_HEADERS, 0, decision, error);
}
static int native_append_request_body(
    void *userdata,
    void *native_transaction,
    const unsigned char *data,
    size_t size,
    msconnector_error *error) {
    msconnector_native_transaction *native = native_transaction;
    const msconnector_runtime *runtime = userdata;
    int appended = 1;
    if (size > 0U) {
        appended = msc_append_request_body(native->transaction, data, size);
        if (!msconnector_native_body_append_can_continue(appended)) {
            return runtime_error(error, MSCONNECTOR_ERROR_MODSECURITY_FAILURE,
                "request body append failed", "libmodsecurity");
        }
    }
    native->request_partial_observed |= appended == 0;
    if (!native->request_decision_pending) {
        if (!native_decision(runtime, native, MSCONNECTOR_PHASE_REQUEST_BODY, 0,
                &native->pending_request_decision, error)) return 0;
        native->request_decision_pending = native->pending_request_decision.disruptive != 0;
    }
    return 1;
}
static int native_finish_request_body(
    void *userdata,
    void *native_transaction,
    msconnector_decision *decision,
    msconnector_error *error) {
    msconnector_native_transaction *native = native_transaction;
    const msconnector_runtime *runtime = userdata;
    if (!msconnector_native_phase_succeeded(
            msc_process_request_body(native->transaction))) {
        return runtime_error(error, MSCONNECTOR_ERROR_MODSECURITY_FAILURE,
            "request body processing failed", "libmodsecurity");
    }
    if (native->request_decision_pending) {
        *decision = native->pending_request_decision;
        return 1;
    }
    return native_decision(runtime, native, MSCONNECTOR_PHASE_REQUEST_BODY, 0, decision, error);
}
static int native_process_request_body(
    void *userdata,
    void *native_transaction,
    const msconnector_request *request,
    msconnector_decision *decision,
    msconnector_error *error) {
    return native_append_request_body(userdata, native_transaction,
               request->body.data, request->body.size, error) &&
        native_finish_request_body(userdata, native_transaction, decision, error);
}
static int native_process_response_headers(
    void *userdata,
    void *native_transaction,
    const msconnector_response *response,
    msconnector_decision *decision,
    msconnector_error *error) {
    msconnector_native_transaction *native = native_transaction;
    const msconnector_runtime *runtime = userdata;
    for (size_t index = 0U; index < response->header_count; ++index) {
        const msconnector_header *header = &response->headers[index];
        if (msc_add_n_response_header(native->transaction,
                (const unsigned char *)header->name, header->name_size,
                (const unsigned char *)header->value, header->value_size) != 1) {
            return runtime_error(error, MSCONNECTOR_ERROR_MODSECURITY_FAILURE,
                "response header mapping failed", "libmodsecurity");
        }
    }
    if (msc_process_response_headers(native->transaction, response->status,
            http_version_without_prefix(response->http_version)) != 1) {
        return runtime_error(error, MSCONNECTOR_ERROR_MODSECURITY_FAILURE,
            "response header processing failed", "libmodsecurity");
    }
    return native_decision(runtime, native, MSCONNECTOR_PHASE_RESPONSE_HEADERS, 0, decision, error);
}
static int native_append_response_body(
    void *userdata,
    void *native_transaction,
    const unsigned char *data,
    size_t size,
    msconnector_error *error) {
    msconnector_native_transaction *native = native_transaction;
    const msconnector_runtime *runtime = userdata;
    if (size == 0U) {
        return 1;
    }
    if (!msconnector_native_body_append_can_continue(
            msc_append_response_body(native->transaction, data, size))) {
        return runtime_error(error, MSCONNECTOR_ERROR_MODSECURITY_FAILURE,
            "response body append failed", "libmodsecurity");
    }
    /* Reject can return append success and publish an intervention immediately.
     * Preserve that native result before subsequent chunks/phase processing
     * alter the engine intervention; continue offering every borrowed chunk. */
    if (!native->response_decision_pending) {
        if (!native_decision(runtime, native, MSCONNECTOR_PHASE_RESPONSE_BODY, 1,
                &native->pending_response_decision, error)) {
            return 0;
        }
        native->response_decision_pending = native->pending_response_decision.disruptive != 0;
    }
    return 1;
}
int msconnector_runtime_transaction_response_body_rejected(
    const msconnector_runtime_transaction *transaction) {
    const msconnector_native_transaction *native;

    if (transaction == NULL) {
        return 0;
    }
    native = transaction->modsecurity.native_transaction;
    return native != NULL && native->response_decision_pending;
}
static int native_finish_response_body(
    void *userdata,
    void *native_transaction,
    msconnector_decision *decision,
    msconnector_error *error) {
    msconnector_native_transaction *native = native_transaction;
    const msconnector_runtime *runtime = userdata;
    if (!msconnector_native_phase_succeeded(
            msc_process_response_body(native->transaction))) {
        return runtime_error(error, MSCONNECTOR_ERROR_MODSECURITY_FAILURE,
            "response body processing failed", "libmodsecurity");
    }
    if (native->response_decision_pending) {
        *decision = native->pending_response_decision;
        return 1;
    }
    return native_decision(runtime, native, MSCONNECTOR_PHASE_RESPONSE_BODY, 0, decision, error);
}
static int native_process_response_body(
    void *userdata,
    void *native_transaction,
    const msconnector_response *response,
    msconnector_decision *decision,
    msconnector_error *error) {
    return native_append_response_body(userdata, native_transaction,
               response->body.data, response->body.size, error) &&
        native_finish_response_body(userdata, native_transaction, decision, error);
}
static int native_process_logging(
    void *userdata,
    void *native_transaction,
    msconnector_error *error) {
    msconnector_native_transaction *native = native_transaction;
    (void)userdata;
    if (msc_process_logging(native->transaction) != 1) {
        return runtime_error(error, MSCONNECTOR_ERROR_MODSECURITY_FAILURE,
            "logging phase failed", "libmodsecurity");
    }
    return 1;
}
static int rules_add_inline(
    void *userdata,
    void *rules_set,
    const char *rules,
    msconnector_error *error) {
    const char *native_error = NULL;
    int result;
    (void)userdata;
    result = msc_rules_add((RulesSet *)rules_set, rules, &native_error);
    if (result < 0) {
        if (native_error != NULL) {
            msc_rules_error_cleanup(native_error);
        }
        return runtime_error(error, MSCONNECTOR_ERROR_RULE_PARSE_FAILED,
            "libmodsecurity rejected inline rules", "libmodsecurity");
    }
    if (native_error != NULL) {
        msc_rules_error_cleanup(native_error);
    }
    return 1;
}
static int rules_add_file(
    void *userdata,
    void *rules_set,
    const char *path,
    msconnector_error *error) {
    const char *native_error = NULL;
    int result;
    (void)userdata;
    result = msc_rules_add_file((RulesSet *)rules_set, path, &native_error);
    if (result < 0) {
        if (native_error != NULL) {
            msc_rules_error_cleanup(native_error);
        }
        return runtime_error(error, MSCONNECTOR_ERROR_RULE_LOAD_FAILED,
            "libmodsecurity rejected rules file", "libmodsecurity");
    }
    if (native_error != NULL) {
        msc_rules_error_cleanup(native_error);
    }
    return 1;
}
static int start_runtime(msconnector_runtime *runtime, char *error, size_t error_len) {
    msconnector_modsecurity_engine_ops ops;
    msconnector_rule_loader_backend rule_backend;
    msconnector_rule_loader loader;
    msconnector_error common_error;

    if (runtime->config.enable != MSCONNECTOR_BOOL_ON) {
        return 1;
    }
    memset(&ops, 0, sizeof(ops));
    ops.userdata = runtime;
    ops.init = native_init;
    ops.cleanup = native_cleanup;
    ops.create_rules_set = native_create_rules;
    ops.destroy_rules_set = native_destroy_rules;
    ops.new_transaction = native_new_transaction;
    ops.free_transaction = native_free_transaction;
    ops.process_connection = native_process_connection;
    ops.process_request_headers = native_process_request_headers;
    ops.process_request_body = native_process_request_body;
    ops.append_request_body = native_append_request_body;
    ops.finish_request_body = native_finish_request_body;
    ops.process_response_headers = native_process_response_headers;
    ops.process_response_body = native_process_response_body;
    ops.append_response_body = native_append_response_body;
    ops.finish_response_body = native_finish_response_body;
    ops.process_logging = native_process_logging;
    msconnector_modsecurity_engine_init(&runtime->engine, &ops);
    msconnector_error_init(&common_error);
    if (!msconnector_modsecurity_engine_start(&runtime->engine, &common_error) ||
        !msconnector_modsecurity_engine_create_rules(&runtime->engine, &common_error)) {
        set_text_error(error, error_len, common_error.message);
        return 0;
    }
    memset(&rule_backend, 0, sizeof(rule_backend));
    rule_backend.userdata = runtime;
    rule_backend.add_inline = rules_add_inline;
    rule_backend.add_file = rules_add_file;
    msconnector_rule_loader_init(&loader, runtime->engine.rules_set, &rule_backend);
    if (!msconnector_rule_loader_load_config(&loader, &runtime->config, &common_error)) {
        set_text_error(error, error_len, common_error.message);
        return 0;
    }
    if (!string_is_empty(runtime->config.phase4_log_path)) {
        runtime->event_file = open_event_file_secure(runtime->config.phase4_log_path);
        if (runtime->event_file == NULL) {
            if (error != NULL && error_len > 0U) {
                (void)snprintf(error, error_len, "cannot open event_path %s: %s",
                    runtime->config.phase4_log_path, strerror(errno));
            }
            return 0;
        }
        (void)setvbuf(runtime->event_file, NULL, _IOLBF, 0U);
    }
    return 1;
}
int msconnector_runtime_create(
    const char *connector_name,
    const char *config_path,
    msconnector_runtime **out,
    char *error,
    size_t error_len) {
    msconnector_runtime *runtime;
    if (out != NULL) {
        *out = NULL;
    }
    if (out == NULL) {
        set_text_error(error, error_len, "runtime output is required");
        return 0;
    }
    if (error != NULL && error_len > 0U) {
        error[0] = '\0';
    }
    runtime = calloc(1U, sizeof(*runtime));
    if (runtime == NULL) {
        set_text_error(error, error_len, "runtime allocation failed");
        return 0;
    }
    if (!load_runtime_config(runtime, connector_name, config_path, error, error_len)) {
        msconnector_runtime_destroy(&runtime);
        return 0;
    }
    if (pthread_mutex_init(&runtime->event_lock, NULL) != 0) {
        set_text_error(error, error_len, "event synchronization setup failed");
        msconnector_runtime_destroy(&runtime);
        return 0;
    }
    runtime->event_lock_initialized = 1;
    if (!start_runtime(runtime, error, error_len)) {
        msconnector_runtime_destroy(&runtime);
        return 0;
    }
    *out = runtime;
    return 1;
}

int msconnector_runtime_config_snapshot_get(
    const msconnector_runtime *runtime,
    msconnector_runtime_config_snapshot *snapshot) {
    if (snapshot == NULL) {
        return 0;
    }
    memset(snapshot, 0, sizeof(*snapshot));
    if (runtime == NULL) {
        return 0;
    }
    snapshot->schema_version = 1U;
    snapshot->enabled = runtime->config.enable == MSCONNECTOR_BOOL_ON;
    snapshot->use_error_log = runtime->config.use_error_log == MSCONNECTOR_BOOL_ON;
    snapshot->request_body_mode = runtime->body_policy.request_body_mode;
    snapshot->response_body_mode = runtime->body_policy.response_body_mode;
    snapshot->phase4_mode = runtime->config.phase4_mode;
    snapshot->default_block_status = runtime->config.default_block_status;
    snapshot->default_error_status = runtime->config.default_error_status;
    snapshot->late_intervention_timeout_ms = runtime->config.late_intervention_timeout_ms;
    snapshot->max_header_count = runtime->limits.max_header_count;
    snapshot->max_header_name_size = runtime->limits.max_header_name_size;
    snapshot->max_header_value_size = runtime->limits.max_header_value_size;
    snapshot->max_total_header_bytes = runtime->limits.max_total_header_bytes;
    snapshot->max_event_json_bytes = runtime->limits.max_event_json_bytes;
    snapshot->response_companion_pending_limit = runtime->response_companion.pending_limit;
    snapshot->response_companion_total_limit = runtime->response_companion.total_limit;
    snapshot->response_companion_ttl_ms = runtime->response_companion.ttl_ms;
    return 1;
}

int msconnector_runtime_set_event_integration_mode(
    msconnector_runtime *runtime,
    const char *integration_mode) {
    size_t size;

    if (runtime == NULL ||
        atomic_load_explicit(&runtime->transaction_counter, memory_order_relaxed) != 0UL ||
        !bounded_c_string(integration_mode,
            RUNTIME_INTEGRATION_MODE_SIZE, 1)) {
        return 0;
    }
    size = strlen(integration_mode);
    memcpy(runtime->integration_mode, integration_mode, size + 1U);
    return 1;
}
int msconnector_runtime_set_transaction_profile(
    msconnector_runtime *runtime,
    const msconnector_transaction_profile *profile) {
    if (runtime == NULL || profile == NULL ||
        atomic_load_explicit(&runtime->transaction_counter, memory_order_relaxed) != 0UL ||
        profile->profile_id == 0U || profile->connector_id == NULL ||
        profile->host_adapter_id == NULL || profile->direct_phase_mask == 0U ||
        (runtime->config.phase4_mode == MSCONNECTOR_PHASE4_MODE_STRICT &&
            profile->strict_post_commit_action == 0)) {
        return 0;
    }
    runtime->profile = profile;
    return 1;
}
int msconnector_runtime_config_check(
    const char *connector_name,
    const char *config_path,
    char *error,
    size_t error_len) {
    msconnector_runtime *runtime = NULL;
    int result = msconnector_runtime_create(
        connector_name, config_path, &runtime, error, error_len);
    msconnector_runtime_destroy(&runtime);
    return result;
}
void msconnector_runtime_destroy(msconnector_runtime **runtime_pointer) {
    msconnector_runtime *runtime;
    if (runtime_pointer == NULL || *runtime_pointer == NULL) {
        return;
    }
    runtime = *runtime_pointer;
    msconnector_modsecurity_engine_cleanup(&runtime->engine);
    if (!msconnector_modsecurity_engine_is_closed(&runtime->engine)) {
        /* Live transactions still point into the runtime, its rules set and
         * its event log. Keeping this memory is the safe outcome; the last
         * transaction releases the native engine. */
        (void)fprintf(stderr,
            "msconnector warning: runtime destroyed with live transactions; its memory is kept\n");
        *runtime_pointer = NULL;
        return;
    }
    if (runtime->event_file != NULL) {
        if (fclose(runtime->event_file) != 0) {
            /* destroy() has no error channel; keep a lost final flush of
             * the event log visible instead of discarding it silently. */
            (void)fprintf(stderr,
                "msconnector warning: closing the event log failed: %s\n",
                strerror(errno));
        }
        runtime->event_file = NULL;
    }
    if (runtime->event_lock_initialized) {
        (void)pthread_mutex_destroy(&runtime->event_lock);
    }
    msconnector_secure_zero(runtime, sizeof(*runtime));
    free(runtime);
    *runtime_pointer = NULL;
}
void msconnector_runtime_request_contract(
    const msconnector_runtime *runtime,
    msconnector_request_mapper_contract *contract) {
    if (contract == NULL) {
        return;
    }
    msconnector_request_mapper_contract_init(contract);
    if (runtime != NULL) {
        contract->max_header_count = runtime->limits.max_header_count;
        contract->request_body = runtime->body_policy.request_body_mode == MSCONNECTOR_BODY_MODE_NONE
            ? MSCONNECTOR_MAPPER_UNSUPPORTED : MSCONNECTOR_MAPPER_OPTIONAL;
    }
}
void msconnector_runtime_response_contract(
    const msconnector_runtime *runtime,
    msconnector_response_mapper_contract *contract) {
    if (contract == NULL) {
        return;
    }
    msconnector_response_mapper_contract_init(contract);
    if (runtime != NULL) {
        contract->max_header_count = runtime->limits.max_header_count;
        contract->response_body = runtime->body_policy.response_body_mode == MSCONNECTOR_BODY_MODE_NONE
            ? MSCONNECTOR_MAPPER_UNSUPPORTED : MSCONNECTOR_MAPPER_OPTIONAL;
    }
}
msconnector_body_mode msconnector_runtime_request_body_mode(
    const msconnector_runtime *runtime) {
    return runtime == NULL ? MSCONNECTOR_BODY_MODE_NONE
        : runtime->body_policy.request_body_mode;
}
msconnector_body_mode msconnector_runtime_response_body_mode(
    const msconnector_runtime *runtime) {
    return runtime == NULL ? MSCONNECTOR_BODY_MODE_NONE
        : runtime->body_policy.response_body_mode;
}
enum msconnector_phase4_mode msconnector_runtime_phase4_mode(
    const msconnector_runtime *runtime) {
    return runtime == NULL ? MSCONNECTOR_PHASE4_MODE_UNSET
        : runtime->config.phase4_mode;
}
size_t msconnector_runtime_total_header_limit(const msconnector_runtime *runtime) {
    return runtime == NULL ? 0U : runtime->limits.max_total_header_bytes;
}
size_t msconnector_runtime_header_count_limit(const msconnector_runtime *runtime) {
    return runtime == NULL ? 0U : runtime->limits.max_header_count;
}
int msconnector_runtime_error_log_enabled(const msconnector_runtime *runtime) {
    return runtime != NULL && runtime->config.use_error_log == MSCONNECTOR_BOOL_ON;
}
size_t msconnector_runtime_late_intervention_timeout_ms(
    const msconnector_runtime *runtime) {
    return runtime == NULL ? 0U : runtime->config.late_intervention_timeout_ms;
}
size_t msconnector_runtime_response_companion_pending_limit(
    const msconnector_runtime *runtime) {
    return runtime == NULL ? MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_CAPACITY :
        runtime->response_companion.pending_limit;
}
size_t msconnector_runtime_response_companion_total_limit(
    const msconnector_runtime *runtime) {
    return runtime == NULL ? MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_ACTIVE_CAPACITY :
        runtime->response_companion.total_limit;
}
uint64_t msconnector_runtime_response_companion_ttl_ms(
    const msconnector_runtime *runtime) {
    return runtime == NULL ? MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_DEFAULT_TTL_MS :
        runtime->response_companion.ttl_ms;
}
int msconnector_runtime_error_http_status(
    const msconnector_runtime *runtime,
    msconnector_error_code code) {
    switch (code) {
    case MSCONNECTOR_ERROR_INVALID_CONFIG:
    case MSCONNECTOR_ERROR_RULE_PARSE_FAILED:
    case MSCONNECTOR_ERROR_RULE_LOAD_FAILED:
    case MSCONNECTOR_ERROR_HOST_API_FAILURE:
    case MSCONNECTOR_ERROR_MODSECURITY_FAILURE:
    case MSCONNECTOR_ERROR_IO:
    case MSCONNECTOR_ERROR_INTERNAL:
        return runtime == NULL
            ? msconnector_error_http_status(code)
            : runtime->config.default_error_status;
    default:
        return msconnector_error_http_status(code);
    }
}
