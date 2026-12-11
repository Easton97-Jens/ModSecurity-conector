/* SPDX-License-Identifier: Apache-2.0 */
/*
 * Bridge from owner tasks to the native ModSecurity decision.
 *
 * Private part of haproxy_spop_diagnostic_runtime.c, which includes its
 * parts in a fixed order as one translation unit. Include it nowhere
 * else: it uses the definitions of the parts before it.
 */

#define SPOP_BRIDGE_MAX_HEADERS 128U
#define SPOP_BRIDGE_HEADER_NAME_MAX (MSCONNECTOR_MAX_HEADER_NAME_LENGTH + 1U)
#define SPOP_BRIDGE_HEADER_VALUE_MAX (MSCONNECTOR_MAX_HEADER_VALUE_LENGTH + 1U)

typedef struct spop_bridge_task_context {
    agent_state *state;
    haproxy_modsecurity_transaction *transaction;
    uint64_t lease;
    haproxy_spop_response_companion_owner_command command;
    msconnector_response response;
    msconnector_header common_headers[SPOP_BRIDGE_MAX_HEADERS];
    haproxy_modsecurity_header headers[SPOP_BRIDGE_MAX_HEADERS];
    char header_names[SPOP_BRIDGE_MAX_HEADERS][SPOP_BRIDGE_HEADER_NAME_MAX];
    char header_values[SPOP_BRIDGE_MAX_HEADERS][SPOP_BRIDGE_HEADER_VALUE_MAX];
    unsigned char body[MSCONNECTOR_RESPONSE_COMPANION_TRANSPORT_MAX_BODY_CHUNK];
    char transport_result[64];
    /* An owner task may outlive a timed-out MRC1 callback.  Native decision
     * text therefore belongs to the heap task, never to command storage that
     * was borrowed from that callback. */
    haproxy_spop_response_companion_decision_storage decision_storage;
    msconnector_decision decision;
    msconnector_decision outcome_decision;
    haproxy_spop_response_companion_decision_storage outcome_storage;
    msconnector_error error;
    int success;
    int transaction_consumed;
    int error_event_attempted;
    char transaction_id[128];
} spop_bridge_task_context;

typedef struct spop_bridge_task_result {
    int success;
    int transaction_consumed;
    /* The submitter copies this while the task is still referenced.  It must
     * not retain pointers into the task context after that reference drops. */
    haproxy_spop_response_companion_decision_storage decision_storage;
    msconnector_decision decision;
    msconnector_error error;
} spop_bridge_task_result;

static int copy_bridge_native_decision_text(char *destination, size_t capacity,
        const char *source)
{
    size_t size;

    if (destination == NULL || capacity == 0U || source == NULL) {
        return 0;
    }
    size = strnlen(source, capacity);
    if (size >= capacity) {
        return 0;
    }
    memcpy(destination, source, size);
    destination[size] = '\0';
    return 1;
}

/* The native bridge produces only allow, deny, or redirect decisions.  Copy
 * their borrowed text into the supplied bounded owner before exposing the
 * decision across another lifetime boundary.  Reject any other shape instead
 * of returning a pointer that this bridge cannot safely preserve. */
static int copy_spop_bridge_decision(msconnector_decision *destination,
        haproxy_spop_response_companion_decision_storage *storage,
        const msconnector_decision *source, msconnector_error *error)
{
    if (destination == NULL || source == NULL) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_INTERNAL,
            "SPOP response decision copy is unavailable", "haproxy-spoe-spop");
        return 0;
    }
    if (!msconnector_decision_is_disruptive(source)) {
        if (source->kind != MSCONNECTOR_DECISION_KIND_ALLOW) {
            msconnector_error_set(error, MSCONNECTOR_ERROR_INTERNAL,
                "SPOP response decision has an unsupported non-disruptive kind",
                "haproxy-spoe-spop");
            return 0;
        }
        msconnector_decision_set_allow(destination);
        destination->phase = source->phase;
        return 1;
    }
    if (storage == NULL || source->rule_id != NULL || source->reason == NULL ||
            source->log_message != NULL || !source->intervention.disruptive ||
            source->intervention.status != source->http_status ||
            source->intervention.log_message == NULL) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_INTERNAL,
            "SPOP response decision has an unsupported borrowed-text shape",
            "haproxy-spoe-spop");
        return 0;
    }
    /* Common owns each decision text field independently. Equal native
     * metadata need not retain pointer aliases across that boundary. */
    if (!copy_bridge_native_decision_text(storage->log_message,
            sizeof(storage->log_message), source->reason) ||
            strncmp(source->intervention.log_message, storage->log_message,
                sizeof(storage->log_message)) != 0) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_INTERNAL,
            "SPOP response decision log text exceeds bounded storage",
            "haproxy-spoe-spop");
        return 0;
    }
    if (source->kind == MSCONNECTOR_DECISION_KIND_REDIRECT) {
        if (source->redirect_url == NULL ||
                source->intervention.redirect_url == NULL ||
                !copy_bridge_native_decision_text(storage->redirect_url,
                    sizeof(storage->redirect_url), source->redirect_url) ||
                strncmp(source->intervention.redirect_url, storage->redirect_url,
                    sizeof(storage->redirect_url)) != 0) {
            msconnector_error_set(error, MSCONNECTOR_ERROR_INTERNAL,
                "SPOP response redirect exceeds bounded storage",
                "haproxy-spoe-spop");
            return 0;
        }
        msconnector_decision_set_redirect(destination, source->http_status,
            storage->redirect_url, NULL, storage->log_message);
    } else if (source->kind == MSCONNECTOR_DECISION_KIND_DENY &&
            source->redirect_url == NULL &&
            source->intervention.redirect_url == NULL) {
        msconnector_decision_set_deny(destination, source->http_status, NULL,
            storage->log_message);
    } else {
        msconnector_error_set(error, MSCONNECTOR_ERROR_INTERNAL,
            "SPOP response decision kind is unsupported", "haproxy-spoe-spop");
        return 0;
    }
    destination->phase = source->phase;
    destination->body_limit = source->body_limit;
    destination->late_intervention = source->late_intervention;
    return 1;
}

static void destroy_spop_bridge_task(void *opaque) {
    spop_bridge_task_context *context = opaque;
    if (context != NULL && context->state != NULL &&
            context->state->response_backend_initialized) {
        (void)haproxy_spop_response_companion_backend_dispatch_finished(
            &context->state->response_backend, context->transaction,
            context->lease, context->command.operation,
            context->transaction_consumed);
    }
    if (context != NULL) {
        msconnector_secure_zero(&context->decision_storage,
            sizeof(context->decision_storage));
        msconnector_secure_zero(&context->outcome_storage,
            sizeof(context->outcome_storage));
    }
    free(context);
}

static void copy_spop_bridge_result(const void *opaque, void *result) {
    const spop_bridge_task_context *context = opaque;
    spop_bridge_task_result *output = result;
    if (context == NULL || output == NULL) {
        return;
    }
    output->success = context->success;
    output->transaction_consumed = context->transaction_consumed;
    output->error = context->error;
    msconnector_decision_init(&output->decision);
    if (output->success && !copy_spop_bridge_decision(&output->decision,
            &output->decision_storage, &context->decision, &output->error)) {
        output->success = 0;
    }
}

static enum msconnector_phase bridge_phase_from_native_decision(int phase)
{
    switch (phase) {
    case 1: return MSCONNECTOR_PHASE_REQUEST_HEADERS;
    case 2: return MSCONNECTOR_PHASE_REQUEST_BODY;
    case 3: return MSCONNECTOR_PHASE_RESPONSE_HEADERS;
    case 4: return MSCONNECTOR_PHASE_RESPONSE_BODY;
    case 5: return MSCONNECTOR_PHASE_LOGGING;
    default: return MSCONNECTOR_PHASE_CONNECTION;
    }
}

static int set_bridge_native_decision(spop_bridge_task_context *context,
        const haproxy_modsecurity_decision *native_decision)
{
    haproxy_spop_response_companion_decision_storage *storage;

    if (context == NULL || native_decision == NULL) {
        return 0;
    }
    /* Reject is the only native body-limit result. Keep malformed producer
     * state out of the owner queue instead of dropping its type as Allow. */
    if (native_decision->body_limit != 0 &&
            (native_decision->body_limit != 1 || native_decision->phase != 4 ||
             native_decision->disruptive == 0 || native_decision->status != 403 ||
             native_decision->error_class != MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT ||
             strcmp(native_decision->action, "deny") != 0 ||
             native_decision->redirect_url[0] != '\0' ||
             native_decision->rule_id != 0)) {
        msconnector_error_set(&context->error, MSCONNECTOR_ERROR_INTERNAL,
            "SPOP native response body-limit result is inconsistent",
            "haproxy-spoe-spop");
        return 0;
    }
    if (native_decision->disruptive == 0) {
        msconnector_decision_set_allow(&context->decision);
        context->decision.phase = bridge_phase_from_native_decision(native_decision->phase);
        return 1;
    }
    storage = context->command.decision_storage;
    if (storage == NULL || !copy_bridge_native_decision_text(storage->redirect_url,
            sizeof(storage->redirect_url), native_decision->redirect_url) ||
            !copy_bridge_native_decision_text(storage->log_message,
            sizeof(storage->log_message), native_decision->log_message)) {
        msconnector_error_set(&context->error, MSCONNECTOR_ERROR_INTERNAL,
            "SPOP response decision storage is unavailable", "haproxy-spoe-spop");
        return 0;
    } else if (strcmp(native_decision->action, "redirect") == 0) {
        msconnector_decision_set_redirect(&context->decision,
            native_decision->status, storage->redirect_url, NULL,
            storage->log_message);
    } else {
        msconnector_decision_set_deny(&context->decision,
            native_decision->status, NULL, storage->log_message);
    }
    context->decision.phase = bridge_phase_from_native_decision(native_decision->phase);
    context->decision.body_limit = native_decision->body_limit;
    return 1;
}

static int spop_bridge_error_event_flush(spop_bridge_task_context *context,
        haproxy_modsecurity_decision *native_decision, msconnector_error *error) {
    char line[4096];
    const int rendered = context->transaction_consumed ?
        haproxy_modsecurity_error_event_write_checked(native_decision,
            context->transaction_id, line, sizeof(line), error) :
        haproxy_modsecurity_transaction_error_event_write_checked(context->transaction,
            native_decision, line, sizeof(line), error);
    if (!rendered) {
        return 0;
    }
    if (line[0] == '\0') {
        return 1;
    }
    if (!msconnector_event_file_write(context->state->decision_log, line, error)) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_IO,
            "SPOP response event sink write or flush failed", "haproxy-spoe-spop");
        return 0;
    }
    return 1;
}

static int spop_bridge_error_event_write(spop_bridge_task_context *context,
        haproxy_modsecurity_decision *native_decision)
{
    agent_state *state = context->state;
    msconnector_error error;
    int success = 0;
    if (state == NULL || !state->decision_log_lock_initialized ||
            pthread_mutex_lock(&state->decision_log_lock) != 0) {
        if (context->error.code == MSCONNECTOR_ERROR_NONE) {
            msconnector_error_set(&context->error, MSCONNECTOR_ERROR_INTERNAL,
                "SPOP response event sink is unavailable", "haproxy-spoe-spop");
        }
        return 0;
    }
    error = state->decision_log_error;
    if (error.code != MSCONNECTOR_ERROR_NONE) {
        goto finish;
    }
    if (context->error_event_attempted) {
        success = 1;
        goto finish;
    }
    context->error_event_attempted = 1;
    if (state->decision_log == NULL) {
        success = state->config.decision_log[0] == '\0';
        if (!success) {
            msconnector_error_set(&error, MSCONNECTOR_ERROR_IO,
                "SPOP response event sink is unavailable", "haproxy-spoe-spop");
        }
        goto finish;
    }
    success = spop_bridge_error_event_flush(context, native_decision, &error);
finish:
    if (error.code != MSCONNECTOR_ERROR_NONE) {
        state->decision_log_error = error;
        if (context->error.code == MSCONNECTOR_ERROR_NONE) {
            context->error = error;
        }
    }
    (void)pthread_mutex_unlock(&state->decision_log_lock);
    return success;
}

/* Native P4 observations belong to the successful EOS owner callback.
 * Normal Allow uses EOS -> RELEASE and has no actual host OUTCOME. */
static int spop_bridge_p4_match_events_write(spop_bridge_task_context *context)
{
    agent_state *state = context->state;
    int success;
    if (state == NULL || !state->decision_log_lock_initialized ||
            pthread_mutex_lock(&state->decision_log_lock) != 0) {
        msconnector_error_set(&context->error, MSCONNECTOR_ERROR_IO,
            "SPOP P4 observation sink is unavailable", "haproxy-spoe-spop");
        return 0;
    }
    success = state->decision_log_error.code == MSCONNECTOR_ERROR_NONE;
    int begin = success ? haproxy_modsecurity_transaction_begin_p4_match_events(
        context->transaction, &state->decision_log_error) : 0;
    if (begin == 0) { success = 0; }
    for (size_t index = 0U; success && begin == 1; ++index) {
        msconnector_event event;
        char line[8192];
        char rule_id[32];
        haproxy_modsecurity_p4_event_result result = haproxy_modsecurity_transaction_p4_match_event(
            context->transaction, index, &event, rule_id, sizeof(rule_id), &state->decision_log_error);
        if (result == HAPROXY_MODSECURITY_P4_EVENT_ERROR) { success = 0; break; }
        if (event.meta.transaction_id == NULL ||
                strcmp(event.meta.transaction_id, context->transaction_id) != 0 ||
                event.meta.integration_mode == NULL ||
                strcmp(event.meta.integration_mode, "spop-htx-response-companion") != 0) {
            msconnector_error_set(&state->decision_log_error, MSCONNECTOR_ERROR_PHASE_SEQUENCE,
                "native P4 match owner mismatch", "haproxy-spoe-spop");
            success = 0; break;
        }
        if (state->decision_log != NULL || state->config.decision_log[0] != '\0') {
            success = msconnector_event_write_jsonl_stream(&event, state->decision_log,
                line, sizeof(line), &state->decision_log_error);
        }
        if (result == HAPROXY_MODSECURITY_P4_EVENT_COMPLETE ||
                result == HAPROXY_MODSECURITY_P4_EVENT_INCOMPLETE) { break; }
    }
    if (!success && context->error.code == MSCONNECTOR_ERROR_NONE) {
        context->error = state->decision_log_error;
    }
    (void)pthread_mutex_unlock(&state->decision_log_lock);
    return success;
}

/* An accepted OUTCOME describes host translation separately from the native
 * P4 match stream; write it before RELEASE consumes that native owner. */
static int spop_bridge_outcome_event_write(spop_bridge_task_context *context)
{
    agent_state *state = context->state;
    msconnector_event event;
    char line[8192];
    int success;
    int event_result = haproxy_modsecurity_transaction_response_event(context->transaction,
        context->command.decision, &event, &context->error);
    if (event_result == 0) { return 0; }
    if (state == NULL || !state->decision_log_lock_initialized ||
            pthread_mutex_lock(&state->decision_log_lock) != 0) {
        msconnector_error_set(&context->error, MSCONNECTOR_ERROR_IO,
            "SPOP response event sink is unavailable", "haproxy-spoe-spop");
        return 0;
    }
    success = state->decision_log_error.code == MSCONNECTOR_ERROR_NONE;
    if (success && event_result != 2 &&
            !(state->decision_log == NULL && state->config.decision_log[0] == '\0')) {
        success = msconnector_event_write_jsonl_stream(&event, state->decision_log,
            line, sizeof(line), &state->decision_log_error);
    }
    if (!success && context->error.code == MSCONNECTOR_ERROR_NONE) {
        context->error = state->decision_log_error;
    }
    (void)pthread_mutex_unlock(&state->decision_log_lock);
    return success;
}

static msconnector_transaction_error_class spop_bridge_terminal_error(
        const haproxy_spop_response_companion_owner_command *command)
{
    if (command->operation != HAPROXY_SPOP_RESPONSE_COMPANION_CANCEL) {
        return command->error_class;
    }
    if (command->connection_aborted) {
        return MSCONNECTOR_TRANSACTION_ERROR_UPSTREAM_DISCONNECT;
    }
    return MSCONNECTOR_TRANSACTION_ERROR_CLIENT_CANCEL;
}

static void run_spop_bridge_native_operation(spop_bridge_task_context *context,
        haproxy_modsecurity_decision *native_decision)
{
    const haproxy_spop_response_companion_owner_command *command =
        &context->command;
    haproxy_modsecurity_response response;

    switch (command->operation) {
    case HAPROXY_SPOP_RESPONSE_COMPANION_CLAIM:
        context->success = haproxy_modsecurity_transaction_claim_response_companion(
            context->transaction) == 0;
        break;
    case HAPROXY_SPOP_RESPONSE_COMPANION_RESPONSE_HEADERS:
        memset(&response, 0, sizeof(response));
        response.status = command->response == NULL ? 0 : command->response->status;
        response.protocol = "HTTP/1.1";
        response.headers = context->headers;
        if (command->response != NULL &&
                command->response->header_count <= SPOP_BRIDGE_MAX_HEADERS) {
            response.header_count = (unsigned int)command->response->header_count;
            context->success = haproxy_modsecurity_transaction_process_response_headers(
                context->transaction, &response, native_decision) == 0;
        }
        break;
    case HAPROXY_SPOP_RESPONSE_COMPANION_RESPONSE_BODY:
        context->success = haproxy_modsecurity_transaction_append_response_body_chunk(
            context->transaction, command->body, (unsigned int)command->body_size,
            native_decision) == 0;
        break;
    case HAPROXY_SPOP_RESPONSE_COMPANION_RESPONSE_EOS:
        context->success = haproxy_modsecurity_transaction_finish_response_body(
            context->transaction, native_decision) == 0;
        if (context->success && native_decision->disruptive == 0 &&
                native_decision->error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE) {
            context->success = spop_bridge_p4_match_events_write(context);
        }
        break;
    case HAPROXY_SPOP_RESPONSE_COMPANION_COMMIT:
        context->success = haproxy_modsecurity_transaction_set_response_commit_state(
            context->transaction, command->headers_sent, command->body_started) == 0;
        break;
    case HAPROXY_SPOP_RESPONSE_COMPANION_OUTCOME:
        context->success = haproxy_modsecurity_transaction_record_response_companion_outcome(
            context->transaction, command->action, command->transport_result,
            command->visible_http_status, command->connection_aborted) == 0;
        if (context->success) {
            context->success = spop_bridge_outcome_event_write(context);
        }
        break;
    case HAPROXY_SPOP_RESPONSE_COMPANION_RELEASE:
        context->success = haproxy_modsecurity_transaction_finish_with_decision(
            context->transaction, native_decision) == 0;
        context->transaction_consumed = 1;
        break;
    case HAPROXY_SPOP_RESPONSE_COMPANION_CANCEL:
    case HAPROXY_SPOP_RESPONSE_COMPANION_EXPIRE:
    case HAPROXY_SPOP_RESPONSE_COMPANION_FAIL:
        native_decision->error_class = spop_bridge_terminal_error(command);
        native_decision->phase = 4;
        context->success = spop_bridge_error_event_write(context, native_decision);
        haproxy_modsecurity_transaction_abort_with_error(context->transaction,
            native_decision->error_class);
        context->transaction_consumed = 1;
        break;
    default:
        break;
    }
}

static msconnector_transaction_error_class spop_bridge_operation_error(
        const spop_bridge_task_context *context,
        const haproxy_modsecurity_decision *native_decision)
{
    if (native_decision->error_class != MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        return native_decision->error_class;
    }
    if (context->transaction_consumed) {
        return MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR;
    }
    const msconnector_transaction_error_class retained_error =
        haproxy_modsecurity_transaction_error(context->transaction);
    if (retained_error == MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        return MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE;
    }
    return retained_error;
}

static msconnector_error_code spop_bridge_error_code(
        msconnector_transaction_error_class error_class)
{
    switch (error_class) {
    case MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT: return MSCONNECTOR_ERROR_BODY_TOO_LARGE;
    case MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE: return MSCONNECTOR_ERROR_MODSECURITY_FAILURE;
    case MSCONNECTOR_TRANSACTION_ERROR_ENGINE_TIMEOUT: return MSCONNECTOR_ERROR_TIMEOUT;
    case MSCONNECTOR_TRANSACTION_ERROR_ENGINE_UNAVAILABLE: return MSCONNECTOR_ERROR_RUNTIME_UNAVAILABLE;
    case MSCONNECTOR_TRANSACTION_ERROR_EVENT_LIMIT: return MSCONNECTOR_ERROR_EVENT_TOO_LARGE;
    case MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR: return MSCONNECTOR_ERROR_HOST_API_FAILURE;
    case MSCONNECTOR_TRANSACTION_ERROR_PROTOCOL: return MSCONNECTOR_ERROR_PROTOCOL;
    case MSCONNECTOR_TRANSACTION_ERROR_CORRELATION_MISSING: return MSCONNECTOR_ERROR_CORRELATION_MISSING;
    case MSCONNECTOR_TRANSACTION_ERROR_CORRELATION_EXPIRED: return MSCONNECTOR_ERROR_CORRELATION_EXPIRED;
    case MSCONNECTOR_TRANSACTION_ERROR_CORRELATION_MISMATCH: return MSCONNECTOR_ERROR_CORRELATION_MISMATCH;
    case MSCONNECTOR_TRANSACTION_ERROR_CLIENT_CANCEL:
    case MSCONNECTOR_TRANSACTION_ERROR_UPSTREAM_DISCONNECT: return MSCONNECTOR_ERROR_IO;
    case MSCONNECTOR_TRANSACTION_ERROR_CLEANUP_INCOMPLETE: return MSCONNECTOR_ERROR_INTERNAL;
    default: return MSCONNECTOR_ERROR_PHASE_SEQUENCE;
    }
}

static void record_spop_bridge_operation_failure(spop_bridge_task_context *context,
        haproxy_modsecurity_decision *native_decision)
{
    const msconnector_transaction_error_class error_class =
        spop_bridge_operation_error(context, native_decision);
    if (context->error.code == MSCONNECTOR_ERROR_NONE) {
        msconnector_error_set(&context->error, spop_bridge_error_code(error_class),
            "SPOP response companion owner operation failed", "haproxy-spoe-spop");
    }
    if (native_decision->error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        native_decision->error_class = error_class;
        native_decision->phase = context->command.operation ==
            HAPROXY_SPOP_RESPONSE_COMPANION_RESPONSE_HEADERS ? 3 : 4;
    }
    spop_bridge_error_event_write(context, native_decision);
}

static int spop_bridge_sink_ready(spop_bridge_task_context *context) {
    agent_state *state = context->state;
    if (state == NULL || !state->decision_log_lock_initialized ||
            pthread_mutex_lock(&state->decision_log_lock) != 0) {
        msconnector_error_set(&context->error, MSCONNECTOR_ERROR_INTERNAL,
            "SPOP response event sink is unavailable", "haproxy-spoe-spop");
        return 0;
    }
    context->error = state->decision_log_error;
    (void)pthread_mutex_unlock(&state->decision_log_lock);
    return context->error.code == MSCONNECTOR_ERROR_NONE;
}

static void run_spop_bridge_task(void *opaque) {
    spop_bridge_task_context *context = opaque;
    haproxy_modsecurity_decision native_decision;

    if (context == NULL || context->transaction == NULL) {
        return;
    }
    msconnector_error_init(&context->error);
    msconnector_decision_init(&context->decision);
    memset(&native_decision, 0, sizeof(native_decision));
    (void)snprintf(context->transaction_id, sizeof(context->transaction_id), "%s",
        haproxy_modsecurity_transaction_id(context->transaction));
    context->success = 0;
    if (!spop_bridge_sink_ready(context)) {
        const int operation = context->command.operation;
        if (operation == HAPROXY_SPOP_RESPONSE_COMPANION_RELEASE ||
                operation == HAPROXY_SPOP_RESPONSE_COMPANION_CANCEL ||
                operation == HAPROXY_SPOP_RESPONSE_COMPANION_EXPIRE ||
                operation == HAPROXY_SPOP_RESPONSE_COMPANION_FAIL) {
            haproxy_modsecurity_transaction_abort_with_error(context->transaction,
                MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR);
            context->transaction_consumed = 1;
        }
        return;
    }
    run_spop_bridge_native_operation(context, &native_decision);
    if (!context->success) {
        record_spop_bridge_operation_failure(context, &native_decision);
        return;
    }
    if (!set_bridge_native_decision(context, &native_decision)) {
        context->success = 0;
    }
}

static int prepare_spop_bridge_headers(
        spop_bridge_task_context *context,
        const haproxy_spop_response_companion_owner_command *command,
        msconnector_error *error)
{
    const msconnector_header *source;
    size_t count = command->response == NULL ? 0U : command->response->header_count;

    if (command->response == NULL || count > SPOP_BRIDGE_MAX_HEADERS ||
            (count > 0U && command->response->headers == NULL)) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_HEADER_TOO_LARGE,
            "SPOP response headers exceed bridge limit", "haproxy-spoe-spop");
        return -1;
    }
    source = command->response->headers;
    for (size_t i = 0; i < count; ++i) {
        size_t name_len;
        size_t value_len;
        if (source[i].name == NULL || source[i].value == NULL) {
            msconnector_error_set(error, MSCONNECTOR_ERROR_HEADER_TOO_LARGE,
                "SPOP response header field is missing a name or value",
                "haproxy-spoe-spop");
            return -1;
        }
        name_len = strnlen(source[i].name, SPOP_BRIDGE_HEADER_NAME_MAX);
        value_len = strnlen(source[i].value, SPOP_BRIDGE_HEADER_VALUE_MAX);
        if (name_len >= SPOP_BRIDGE_HEADER_NAME_MAX ||
                value_len >= SPOP_BRIDGE_HEADER_VALUE_MAX) {
            msconnector_error_set(error, MSCONNECTOR_ERROR_HEADER_TOO_LARGE,
                "SPOP response header field exceeds bridge limit",
                "haproxy-spoe-spop");
            return -1;
        }
        memcpy(context->header_names[i], source[i].name, name_len + 1U);
        memcpy(context->header_values[i], source[i].value, value_len + 1U);
        context->headers[i].name = context->header_names[i];
        context->headers[i].value = context->header_values[i];
        context->common_headers[i].name = context->header_names[i];
        context->common_headers[i].value = context->header_values[i];
    }
    context->response = *command->response;
    context->response.headers = context->common_headers;
    context->response.header_count = (unsigned int)count;
    context->command.response = &context->response;
    return 0;
}

static int prepare_spop_bridge_body(
        spop_bridge_task_context *context,
        const haproxy_spop_response_companion_owner_command *command,
        msconnector_error *error)
{
    if (command->body == NULL || command->body_size > sizeof(context->body)) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_BODY_TOO_LARGE,
            "SPOP response body chunk exceeds bridge limit", "haproxy-spoe-spop");
        return -1;
    }
    memcpy(context->body, command->body, command->body_size);
    context->command.body = context->body;
    return 0;
}

static int prepare_spop_bridge_outcome(
        spop_bridge_task_context *context,
        const haproxy_spop_response_companion_owner_command *command,
        msconnector_error *error)
{
    size_t result_len;

    if (command->transport_result == NULL) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_PROTOCOL,
            "SPOP outcome transport result is missing", "haproxy-spoe-spop");
        return -1;
    }
    result_len = strnlen(command->transport_result, sizeof(context->transport_result));
    if (result_len >= sizeof(context->transport_result)) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_EVENT_TOO_LARGE,
            "SPOP outcome transport result exceeds bridge limit",
            "haproxy-spoe-spop");
        return -1;
    }
    memcpy(context->transport_result, command->transport_result, result_len + 1U);
    context->command.transport_result = context->transport_result;
    if (!copy_spop_bridge_decision(&context->outcome_decision,
            &context->outcome_storage, command->decision, error)) { return -1; }
    context->command.decision = &context->outcome_decision;
    return 0;
}

static int prepare_spop_bridge_context(
        spop_bridge_task_context *context,
        const haproxy_spop_response_companion_owner_command *command,
        msconnector_error *error)
{
    context->command = *command;
    /* The owner task must never retain callback-owned decision storage after
     * a caller timeout.  Successful results are copied back separately while
     * the synchronous callback is still active. */
    context->command.decision_storage = &context->decision_storage;
    context->lease = command->lease;
    if (context->lease == 0U) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_CORRELATION_MISSING,
            "SPOP owner operation has no handoff lease", "haproxy-spoe-spop");
        return -1;
    }
    if (command->operation == HAPROXY_SPOP_RESPONSE_COMPANION_RESPONSE_HEADERS)
        return prepare_spop_bridge_headers(context, command, error);
    if (command->operation == HAPROXY_SPOP_RESPONSE_COMPANION_RESPONSE_BODY)
        return prepare_spop_bridge_body(context, command, error);
    if (command->operation == HAPROXY_SPOP_RESPONSE_COMPANION_OUTCOME)
        return prepare_spop_bridge_outcome(context, command, error);
    return 0;
}

static int spop_response_companion_owner_dispatch(
        void *opaque, haproxy_modsecurity_transaction *transaction,
        const haproxy_spop_response_companion_owner_command *command,
        msconnector_decision *decision, msconnector_error *error,
        int *transaction_consumed) {
    agent_state *state = opaque;
    spop_bridge_task_context *context;
    spop_bridge_task_result result;
    unsigned int timeout_ms;

    if (transaction_consumed != NULL) {
        *transaction_consumed = 0;
    }

    if (state == NULL || command == NULL || transaction == NULL ||
            !state->owner_queue.initialized) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_RUNTIME_UNAVAILABLE,
            "SPOP owner queue is unavailable", "haproxy-spoe-spop");
        return 0;
    }
    context = calloc(1U, sizeof(*context));
    if (context == NULL) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_RUNTIME_UNAVAILABLE,
            "SPOP bridge task allocation failed", "haproxy-spoe-spop");
        return 0;
    }
    context->state = state;
    context->transaction = transaction;
    context->transaction_consumed = 0;
    if (prepare_spop_bridge_context(context, command, error) != 0) {
        destroy_spop_bridge_task(context);
        return 0;
    }
    memset(&result, 0, sizeof(result));
    msconnector_decision_init(&result.decision);
    msconnector_error_init(&result.error);
    timeout_ms = state->config.spoe_timeout_ms;
    if (spop_owner_queue_submit(state, run_spop_bridge_task, context,
            destroy_spop_bridge_task, copy_spop_bridge_result, &result,
            timeout_ms) != 0) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_TIMEOUT,
            "SPOP owner operation timed out", "haproxy-spoe-spop");
        return 0;
    }
    if (transaction_consumed != NULL) {
        *transaction_consumed = result.transaction_consumed;
    }
    if (!result.success) {
        if (error != NULL) {
            *error = result.error;
        }
        return 0;
    }
    if (decision != NULL &&
            !copy_spop_bridge_decision(decision, command->decision_storage,
                    &result.decision, error)) {
        return 0;
    }
    return 1;
}
