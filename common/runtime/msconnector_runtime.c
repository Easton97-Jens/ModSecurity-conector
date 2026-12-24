/* SPDX-License-Identifier: Apache-2.0 */
/*
 * Common runtime: private directory check and the helpers that the modules share.
 *
 * This file and the modules below compile separately and share
 * msconnector_runtime_internal.h. Modules, in source order:
 *
 *   msconnector_runtime_config.c         runtime configuration file: parser, defaults and validation
 *   msconnector_runtime_engine.c         ModSecurity engine callbacks and the runtime lifecycle
 *   msconnector_runtime_events.c         event metadata and the JSONL decision, terminal and cleanup events
 *   msconnector_runtime_transaction.c    transaction begin, contract phases and the request body
 *   msconnector_runtime_response.c       response headers, response body and commit state
 *   msconnector_runtime_host_action.c    host actions, cancel, timeout and failure
 *   msconnector_runtime_companion.c      response companion registry and opaque-handle sessions
 *   msconnector_runtime_completion.c     body progress, snapshots, finish and destroy
 */
#include "msconnector_runtime_internal.h"

/*
 * The service or trusted UID 0 must own every ancestor: a foreign directory
 * owner can change permissions before replacing a child.  Shared UDS users
 * also require sticky protection for the service-owned child.  Non-POSIX
 * platforms have no equivalent ownership check and therefore fail closed.
 */
int msconnector_runtime_private_directory_ancestors_are_safe(const char *path)
{
#if defined(_WIN32)
    (void)path;
    return 0;
#else
    char *canonical_path;
    char child_path[RUNTIME_PATH_SIZE];
    char *separator;
    struct stat child_stat;
    struct stat parent_stat;
    size_t path_size;

    if (path == NULL || path[0] != '/') {
        return 0;
    }
    path_size = strlen(path);
    if (path_size == 0U || path_size >= sizeof(child_path)) {
        return 0;
    }
    canonical_path = realpath(path, NULL);
    if (canonical_path == NULL || strcmp(path, canonical_path) != 0) {
        free(canonical_path);
        return 0;
    }
    free(canonical_path);
    memcpy(child_path, path, path_size + 1U);
    if (lstat(child_path, &child_stat) != 0 || !S_ISDIR(child_stat.st_mode)) {
        return 0;
    }
    while (strcmp(child_path, "/") != 0) {
        separator = strrchr(child_path, '/');
        if (separator == NULL) {
            return 0;
        }
        if (separator == child_path) {
            child_path[1] = '\0';
        } else {
            *separator = '\0';
        }
        if (lstat(child_path, &parent_stat) != 0 ||
            !S_ISDIR(parent_stat.st_mode) ||
            (parent_stat.st_uid != geteuid() && parent_stat.st_uid != 0)) {
            return 0;
        }
        if ((parent_stat.st_mode & (S_IWGRP | S_IWOTH)) != 0 &&
            ((parent_stat.st_mode & S_ISVTX) == 0 ||
                child_stat.st_uid != geteuid())) {
            return 0;
        }
        child_stat = parent_stat;
    }
    return 1;
#endif
}

void set_text_error(char *error, size_t error_len, const char *message) {
    if (error != NULL && error_len > 0U) {
        (void)snprintf(error, error_len, "%s", message == NULL ? "unknown error" : message);
    }
}
int runtime_error(
    msconnector_error *error,
    msconnector_error_code code,
    const char *message,
    const char *source) {
    msconnector_error_set(error, code, message, source);
    return 0;
}
int replay_event_write_failure(
    const msconnector_runtime_transaction *transaction,
    msconnector_error *error) {
    return runtime_error(error, transaction->event_write_failed,
        msconnector_error_default_message(transaction->event_write_failed),
        "runtime");
}
/* The final event-file descriptor policy is shared with native hosts.  Keep
 * FILE ownership local to the runtime after the Common helper establishes the
 * no-follow, regular-file, owner, and private-mode invariant. */
FILE *open_event_file_secure(const char *path) {
    int fd = -1;
    FILE *file;

    if (!msconnector_open_private_event_file(path, &fd)) {
        return NULL;
    }
    file = fdopen(fd, "a");
    if (file == NULL) {
        const int saved_errno = errno;
        (void)close(fd);
        errno = saved_errno;
    }
    return file;
}
uint64_t transaction_now_ms(void) {
    struct timespec now;

    if (clock_gettime(CLOCK_MONOTONIC, &now) != 0 || now.tv_sec < 0) {
        return 0U;
    }
    return (uint64_t)now.tv_sec * UINT64_C(1000) +
        (uint64_t)now.tv_nsec / UINT64_C(1000000);
}
int contract_error(
    msconnector_error *error,
    int transition,
    const char *message) {
    return runtime_error(error, MSCONNECTOR_ERROR_PHASE_SEQUENCE,
        message == NULL ? msconnector_transaction_transition_name(transition) : message,
        "transaction_contract");
}
int string_is_empty(const char *value) {
    return value == NULL || value[0] == '\0';
}
int runtime_event_lock(msconnector_runtime *runtime,
    msconnector_error *error) {
    if (pthread_mutex_lock(&runtime->event_lock) != 0) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "event synchronization failed", "runtime");
    }
    return 1;
}
void runtime_event_unlock(msconnector_runtime *runtime) {
    (void)pthread_mutex_unlock(&runtime->event_lock);
}
msconnector_runtime *transaction_mutable_runtime(
    msconnector_runtime_transaction *transaction) {
    return transaction == NULL ? NULL : transaction->runtime;
}
int append_request_body_to_engine(
    msconnector_runtime_transaction *transaction,
    const unsigned char *data,
    size_t append_size,
    msconnector_error *error) {
    int appended;

    appended = msconnector_modsecurity_append_request_body(
        &transaction->modsecurity, data, append_size, error);
    if (appended) {
        msconnector_native_transaction *native = transaction->modsecurity.native_transaction;
        const size_t retained = msc_get_request_body_length(native->transaction);
        if (retained > transaction->request_body.bytes_seen) {
            (void)msconnector_transaction_contract_fail(&transaction->contract,
                MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, transaction_now_ms());
            transaction->contract.error_phase = MSCONNECTOR_PHASE_REQUEST_BODY;
            transaction->request_blocked = 1;
            appended = runtime_error(error, MSCONNECTOR_ERROR_MODSECURITY_FAILURE,
                "native request body length exceeds offered bytes", "libmodsecurity");
        } else {
            transaction->request_body.bytes_retained = retained;
            transaction->request_body.truncated = retained < transaction->request_body.bytes_seen;
            if (native->request_partial_observed) {
                transaction->request_body.limit_outcome = MSCONNECTOR_BODY_LIMIT_OUTCOME_PROCESS_PARTIAL;
            }
        }
    }
    return appended;
}
int finish_request_body_in_engine(
    msconnector_runtime_transaction *transaction,
    msconnector_decision *decision,
    msconnector_error *error) {
    int finished;

    finished = msconnector_modsecurity_finish_request_body(
        &transaction->modsecurity, decision, error);
    return finished;
}
int valid_host_action(msconnector_decision_action action) {
    switch (action) {
      case MSCONNECTOR_DECISION_ACTION_DENY:
      case MSCONNECTOR_DECISION_ACTION_REDIRECT:
      case MSCONNECTOR_DECISION_ACTION_DROP:
      case MSCONNECTOR_DECISION_ACTION_RATE_LIMIT:
      case MSCONNECTOR_DECISION_ACTION_LOG_ONLY:
      case MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION:
      case MSCONNECTOR_DECISION_ACTION_STREAM_RESET:
      case MSCONNECTOR_DECISION_ACTION_ERROR:
      case MSCONNECTOR_DECISION_ACTION_UNSUPPORTED:
        return 1;
      default:
        return 0;
    }
}
int valid_host_transport_result(const char *value) {
    return value != NULL && (
        strcmp(value, "completed") == 0 ||
        strcmp(value, "http_status") == 0 ||
        strcmp(value, "log_only") == 0 ||
        strcmp(value, "connection_aborted") == 0 ||
        strcmp(value, "stream_reset") == 0 ||
        strcmp(value, "client_cancelled") == 0 ||
        strcmp(value, "client_disconnected") == 0 ||
        strcmp(value, "upstream_reset") == 0 ||
        strcmp(value, "upstream_disconnected") == 0 ||
        strcmp(value, "timeout") == 0 ||
        strcmp(value, "short_write") == 0 ||
        strcmp(value, "write_would_block") == 0 ||
        strcmp(value, "engine_error") == 0 ||
        strcmp(value, "host_error") == 0 ||
        strcmp(value, "not_observable") == 0
    );
}
const char *phase4_mode_name(enum msconnector_phase4_mode mode) {
    switch (mode) {
      case MSCONNECTOR_PHASE4_MODE_OFF:
        return "off";
      case MSCONNECTOR_PHASE4_MODE_SAFE:
        return "safe";
      case MSCONNECTOR_PHASE4_MODE_STRICT:
        return "strict";
      case MSCONNECTOR_PHASE4_MODE_UNSET:
      default:
        return NULL;
    }
}
int bounded_c_string(
    const char *value,
    size_t capacity,
    int required) {
    if (value == NULL) {
        return required == 0;
    }
    for (size_t index = 0U; index < capacity; ++index) {
        if (value[index] == '\0') {
            return required == 0 || index > 0U;
        }
    }
    return 0;
}
int validate_request_input(
    const msconnector_request *request,
    msconnector_error *error) {
    if (!bounded_c_string(request->method, RUNTIME_METHOD_SIZE, 1) ||
        !bounded_c_string(request->uri, RUNTIME_URI_SIZE, 1) ||
        !bounded_c_string(request->http_version, RUNTIME_HTTP_VERSION_SIZE, 0) ||
        !bounded_c_string(request->hostname, RUNTIME_ADDRESS_SIZE, 0) ||
        !bounded_c_string(request->client.address, RUNTIME_ADDRESS_SIZE, 1) ||
        !bounded_c_string(request->server.address, RUNTIME_ADDRESS_SIZE, 1)) {
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "request string metadata is missing or not bounded", "runtime");
    }
    if (request->client.port < 0 || request->client.port > 65535 ||
        request->server.port < 0 || request->server.port > 65535) {
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "request endpoint port is outside the valid range", "runtime");
    }
    if (request->header_count > 0U && request->headers == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "request headers are required when header_count is nonzero", "runtime");
    }
    if (!msconnector_headers_are_nul_free(request->headers, request->header_count)) {
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "request header contains a NUL byte", "runtime");
    }
    if (request->body.size > 0U && request->body.data == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "request body data is required when body size is nonzero", "runtime");
    }
    return 1;
}
int validate_response_input(
    const msconnector_response *response,
    msconnector_error *error) {
    if (!msconnector_http_status_is_valid(response->status) ||
        !bounded_c_string(response->http_version, RUNTIME_HTTP_VERSION_SIZE, 0)) {
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "response status or HTTP version is invalid", "runtime");
    }
    if (response->header_count > 0U && response->headers == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "response headers are required when header_count is nonzero", "runtime");
    }
    if (!msconnector_headers_are_nul_free(response->headers, response->header_count)) {
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "response header contains a NUL byte", "runtime");
    }
    if (response->body.size > 0U && response->body.data == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_HOST_API_FAILURE,
            "response body data is required when body size is nonzero", "runtime");
    }
    return 1;
}
size_t header_bytes(const msconnector_header *headers, size_t header_count) {
    size_t total = 0U;

    for (size_t index = 0U; index < header_count; ++index) {
        if (headers[index].name_size > SIZE_MAX - total) {
            return SIZE_MAX;
        }
        total += headers[index].name_size;
        if (headers[index].value_size > SIZE_MAX - total) {
            return SIZE_MAX;
        }
        total += headers[index].value_size;
    }
    return total;
}
/* Host instance IDs leave the runtime in response-companion correlation and
 * (for the request-only compatibility service) an HTTP response header.  Do
 * not copy arbitrary host metadata into that boundary. */
static int safe_host_instance_component(const char *value) {
    if (string_is_empty(value)) {
        return 0;
    }
    for (size_t index = 0U; value[index] != '\0'; ++index) {
        const unsigned char character = (unsigned char)value[index];
        if (!(isalnum(character) || character == '.' || character == ':' ||
              character == '-' || character == '_' || character == '[' ||
              character == ']')) {
            return 0;
        }
    }
    return 1;
}
int contract_host_id_for_request(
    const msconnector_runtime *runtime,
    const msconnector_transaction_profile *profile,
    const msconnector_request *request,
    char out[MSCONNECTOR_TRANSACTION_CONTRACT_HOST_ID_SIZE]) {
    const char *adapter_id;
    int written;

    if (runtime == NULL || request == NULL || out == NULL) {
        return 0;
    }
    if (profile != NULL) {
        adapter_id = profile->host_adapter_id;
    } else if (string_is_empty(runtime->integration_mode)) {
        adapter_id = "runtime";
    } else {
        adapter_id = runtime->integration_mode;
    }
    if (!safe_host_instance_component(adapter_id)) {
        return 0;
    }
    if (string_is_empty(request->server.address)) {
        written = snprintf(out, MSCONNECTOR_TRANSACTION_CONTRACT_HOST_ID_SIZE,
            "%s", adapter_id);
    } else if (!safe_host_instance_component(request->server.address)) {
        return 0;
    } else {
        written = snprintf(out, MSCONNECTOR_TRANSACTION_CONTRACT_HOST_ID_SIZE,
            "%s@%s:%d", adapter_id, request->server.address,
            request->server.port);
    }
    return written >= 0 && (size_t)written <
        MSCONNECTOR_TRANSACTION_CONTRACT_HOST_ID_SIZE;
}
