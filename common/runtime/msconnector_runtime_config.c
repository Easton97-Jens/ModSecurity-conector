/* SPDX-License-Identifier: Apache-2.0 */
/* Common runtime module: runtime configuration file: parser, defaults and validation. */
#include "msconnector_runtime_internal.h"

static char *trim_left(char *value) {
    while (*value != '\0' && isspace((unsigned char)*value)) {
        ++value;
    }
    return value;
}
static void trim_right(char *value) {
    size_t size = strlen(value);
    while (size > 0U && isspace((unsigned char)value[size - 1U])) {
        value[--size] = '\0';
    }
}
static int copy_config_value(
    char *destination,
    size_t destination_size,
    const char *value,
    const char *key,
    char *error,
    size_t error_len) {
    size_t size;
    if (destination == NULL || destination_size == 0U || value == NULL) {
        set_text_error(error, error_len, "invalid configuration destination");
        return 0;
    }
    size = strlen(value);
    if (size >= destination_size) {
        if (error != NULL && error_len > 0U) {
            (void)snprintf(error, error_len, "configuration value too long: %s", key);
        }
        return 0;
    }
    memcpy(destination, value, size + 1U);
    return 1;
}
static int parse_body_mode(const char *value, msconnector_body_mode *out) {
    if (value == NULL || out == NULL) {
        return 0;
    }
    if (strcmp(value, "none") == 0) {
        *out = MSCONNECTOR_BODY_MODE_NONE;
        return 1;
    }
    if (strcmp(value, "buffered") == 0) {
        *out = MSCONNECTOR_BODY_MODE_BUFFERED;
        return 1;
    }
    if (strcmp(value, "streaming") == 0) {
        *out = MSCONNECTOR_BODY_MODE_STREAMING;
        return 1;
    }
    return 0;
}
static int assign_boolean_config_value(
    msconnector_runtime *runtime,
    const char *key,
    const char *value,
    char *error,
    size_t error_len) {
    enum msconnector_bool_option *target;
    const char *message;
    enum msconnector_bool_option parsed;

    if (strcmp(key, "enabled") == 0) {
        target = &runtime->config.enable;
        message = "invalid enabled value";
    } else if (strcmp(key, "use_error_log") == 0) {
        target = &runtime->config.use_error_log;
        message = "invalid use_error_log value";
    } else {
        return -1;
    }
    if (!msconnector_parse_bool(value, &parsed)) {
        set_text_error(error, error_len, message);
        return 0;
    }
    *target = parsed;
    return 1;
}
static int assign_owned_config_value(
    msconnector_runtime *runtime,
    const char *key,
    const char *value,
    char *error,
    size_t error_len) {
    char *destination;
    size_t destination_size;
    const char **config_value = NULL;

    if (strcmp(key, "rules_inline") == 0) {
        destination = runtime->owned.rules_inline;
        destination_size = sizeof(runtime->owned.rules_inline);
        config_value = &runtime->config.rules_inline;
    } else if (strcmp(key, "rules_file") == 0) {
        destination = runtime->owned.rules_file;
        destination_size = sizeof(runtime->owned.rules_file);
        config_value = &runtime->config.rules_file;
    } else if (strcmp(key, "rules_remote_key") == 0) {
        destination = runtime->owned.rules_remote_key;
        destination_size = sizeof(runtime->owned.rules_remote_key);
        config_value = &runtime->config.rules_remote_key;
    } else if (strcmp(key, "rules_remote_url") == 0) {
        destination = runtime->owned.rules_remote_url;
        destination_size = sizeof(runtime->owned.rules_remote_url);
        config_value = &runtime->config.rules_remote_url;
    } else if (strcmp(key, "transaction_id") == 0) {
        destination = runtime->owned.transaction_id;
        destination_size = sizeof(runtime->owned.transaction_id);
        config_value = &runtime->config.transaction_id;
    } else if (strcmp(key, "transaction_id_header") == 0) {
        destination = runtime->owned.transaction_id_header;
        destination_size = sizeof(runtime->owned.transaction_id_header);
    } else if (strcmp(key, "event_path") == 0 ||
        strcmp(key, "phase4_event_log") == 0) {
        destination = runtime->owned.event_path;
        destination_size = sizeof(runtime->owned.event_path);
        config_value = &runtime->config.phase4_log_path;
    } else {
        return -1;
    }
    if (!copy_config_value(destination, destination_size, value, key, error, error_len)) {
        return 0;
    }
    if (config_value != NULL) {
        *config_value = destination;
    }
    return 1;
}
static int assign_body_mode_config_value(
    msconnector_runtime *runtime,
    const char *key,
    const char *value,
    char *error,
    size_t error_len) {
    msconnector_body_mode *target;
    msconnector_body_mode parsed;

    if (strcmp(key, "request_body_mode") == 0) {
        target = &runtime->body_policy.request_body_mode;
    } else if (strcmp(key, "response_body_mode") == 0) {
        target = &runtime->body_policy.response_body_mode;
    } else {
        return -1;
    }
    if (!parse_body_mode(value, &parsed)) {
        set_text_error(error, error_len,
            strcmp(key, "request_body_mode") == 0
                ? "request_body_mode must be none, buffered or streaming"
                : "response_body_mode must be none, buffered or streaming");
        return 0;
    }
    *target = parsed;
    return 1;
}
static int assign_limit_config_value(
    msconnector_runtime *runtime,
    const char *key,
    const char *value,
    char *error,
    size_t error_len) {
    size_t parsed;
    size_t *target;
    const char *message;

    if (strcmp(key, "max_header_count") == 0) {
        target = &runtime->limits.max_header_count;
        message = "invalid max_header_count value";
    } else if (strcmp(key, "max_header_name_size") == 0) {
        target = &runtime->limits.max_header_name_size;
        message = "invalid max_header_name_size value";
    } else if (strcmp(key, "max_header_value_size") == 0) {
        target = &runtime->limits.max_header_value_size;
        message = "invalid max_header_value_size value";
    } else if (strcmp(key, "max_total_header_bytes") == 0) {
        target = &runtime->limits.max_total_header_bytes;
        message = "invalid max_total_header_bytes value";
    } else if (strcmp(key, "max_event_json_bytes") == 0) {
        target = &runtime->limits.max_event_json_bytes;
        message = "invalid max_event_json_bytes value";
    } else {
        return -1;
    }
    if (!msconnector_parse_size(value, &parsed) || parsed == 0U) {
        set_text_error(error, error_len, message);
        return 0;
    }
    *target = parsed;
    return 1;
}
static int assign_special_config_value(
    msconnector_runtime *runtime,
    const char *key,
    const char *value,
    char *error,
    size_t error_len) {
    size_t parsed_size;
    int parsed_status;
    enum msconnector_phase4_mode parsed_phase4;

    if (strcmp(key, "phase4_mode") == 0) {
        if (!msconnector_parse_phase4_mode(value, &parsed_phase4)) {
            set_text_error(error, error_len, "invalid phase4_mode value");
            return 0;
        }
        runtime->config.phase4_mode = parsed_phase4;
    } else if (strcmp(key, "late_intervention_timeout") == 0) {
        if (!msconnector_parse_nonnegative_size(value, &parsed_size)) {
            set_text_error(error, error_len,
                "late_intervention_timeout must be a nonnegative millisecond value");
            return 0;
        }
        runtime->config.late_intervention_timeout_ms = parsed_size;
    } else if (strcmp(key, "default_block_status") == 0 ||
        strcmp(key, "default_error_status") == 0) {
        if (!msconnector_parse_http_status(value, &parsed_status)) {
            set_text_error(error, error_len,
                strcmp(key, "default_block_status") == 0
                    ? "invalid default_block_status value"
                    : "invalid default_error_status value");
            return 0;
        }
        if (strcmp(key, "default_block_status") == 0) {
            runtime->config.default_block_status = parsed_status;
        } else {
            runtime->config.default_error_status = parsed_status;
        }
    } else {
        return -1;
    }
    return 1;
}
static int assign_response_companion_config_value(
    msconnector_runtime *runtime,
    const char *key,
    const char *value,
    char *error,
    size_t error_len) {
    size_t parsed;

    if (strcmp(key, "response_companion_pending_limit") == 0 ||
        strcmp(key, "response_companion_total_limit") == 0) {
        if (!msconnector_parse_size(value, &parsed) || parsed == 0U ||
            parsed > MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_MAX_CAPACITY) {
            set_text_error(error, error_len, strcmp(key,
                    "response_companion_pending_limit") == 0 ?
                "response_companion_pending_limit must be between 1 and 1024" :
                "response_companion_total_limit must be between 1 and 1024");
            return 0;
        }
        if (strcmp(key, "response_companion_pending_limit") == 0) {
            runtime->response_companion.pending_limit = parsed;
        } else {
            runtime->response_companion.total_limit = parsed;
        }
        return 1;
    }
    if (strcmp(key, "response_companion_ttl") == 0) {
        if (!msconnector_parse_size(value, &parsed) ||
            parsed < MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_MIN_TTL_MS ||
            parsed > MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_MAX_TTL_MS) {
            set_text_error(error, error_len,
                "response_companion_ttl must be between 1000 and 600000 milliseconds");
            return 0;
        }
        runtime->response_companion.ttl_ms = (uint64_t)parsed;
        return 1;
    }
    return -1;
}
static int assign_config_value(
    msconnector_runtime *runtime,
    const char *key,
    const char *value,
    char *error,
    size_t error_len) {
    int result;

    if (strcmp(key, "request_body_limit") == 0 ||
        strcmp(key, "response_body_limit") == 0 ||
        strcmp(key, "body_limit_action") == 0) {
        if (error != NULL && error_len > 0U) {
            (void)snprintf(error, error_len,
                "unknown configuration key: %s was removed; configure native "
                "SecRequestBodyLimit/SecRequestBodyLimitAction or "
                "SecResponseBodyLimit/SecResponseBodyLimitAction in engine rules", key);
        }
        return 0;
    }
    result = assign_boolean_config_value(runtime, key, value, error, error_len);
    if (result >= 0) {
        return result;
    }
    result = assign_owned_config_value(runtime, key, value, error, error_len);
    if (result >= 0) {
        return result;
    }
    result = assign_body_mode_config_value(runtime, key, value, error, error_len);
    if (result >= 0) {
        return result;
    }
    result = assign_limit_config_value(runtime, key, value, error, error_len);
    if (result >= 0) {
        return result;
    }
    result = assign_special_config_value(runtime, key, value, error, error_len);
    if (result >= 0) {
        return result;
    }
    result = assign_response_companion_config_value(runtime, key, value, error,
        error_len);
    if (result >= 0) {
        return result;
    }
    if (error != NULL && error_len > 0U) {
        (void)snprintf(error, error_len, "unknown configuration key: %s", key);
    }
    return 0;
}
static void runtime_defaults(msconnector_runtime *runtime) {
    memset(runtime, 0, sizeof(*runtime));
    atomic_init(&runtime->transaction_counter, 0UL);
    msconnector_config_init(&runtime->config);
    msconnector_body_policy_init(&runtime->body_policy);
    msconnector_resource_limits_init(&runtime->limits);
    runtime->response_companion.pending_limit =
        MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_CAPACITY;
    runtime->response_companion.total_limit =
        MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_ACTIVE_CAPACITY;
    runtime->response_companion.ttl_ms =
        MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_DEFAULT_TTL_MS;
    runtime->body_policy.request_body_mode = MSCONNECTOR_BODY_MODE_BUFFERED;
    runtime->body_policy.response_body_mode = MSCONNECTOR_BODY_MODE_NONE;
    (void)snprintf(runtime->owned.transaction_id_header,
        sizeof(runtime->owned.transaction_id_header), "%s", "x-request-id");
}
static int validate_runtime_limits(
    const msconnector_runtime *runtime,
    char *error,
    size_t error_len) {
    if (!msconnector_resource_limits_validate(&runtime->limits)) {
        set_text_error(error, error_len, "invalid resource limits");
        return 0;
    }
    if (runtime->limits.max_event_json_bytes > SIZE_MAX - 2U) {
        set_text_error(error, error_len, "max_event_json_bytes is too large");
        return 0;
    }
    if (runtime->response_companion.pending_limit >
        runtime->response_companion.total_limit) {
        set_text_error(error, error_len,
            "response_companion_pending_limit must not exceed "
            "response_companion_total_limit");
        return 0;
    }
    return 1;
}
static int validate_runtime_body_policy(
    const msconnector_runtime *runtime,
    char *error,
    size_t error_len) {
    if (!msconnector_body_mode_is_supported(runtime->body_policy.request_body_mode) ||
        !msconnector_body_mode_is_supported(runtime->body_policy.response_body_mode)) {
        set_text_error(error, error_len, "invalid body policy");
        return 0;
    }
    return 1;
}
static int validate_runtime_rule_source(
    const msconnector_runtime *runtime,
    char *error,
    size_t error_len) {
    if (!string_is_empty(runtime->config.rules_remote_key) ||
        !string_is_empty(runtime->config.rules_remote_url)) {
        set_text_error(error, error_len,
            "remote rule loading is disabled by security policy");
        return 0;
    }
    if (runtime->config.enable == MSCONNECTOR_BOOL_ON &&
        string_is_empty(runtime->config.rules_inline) &&
        string_is_empty(runtime->config.rules_file)) {
        set_text_error(error, error_len, "enabled connector requires inline or file rules");
        return 0;
    }
    return 1;
}
static int validate_runtime_event_path(
    const msconnector_runtime *runtime,
    char *error,
    size_t error_len) {
    const char *path = runtime->config.phase4_log_path;
    if (!string_is_empty(path)) {
        const size_t path_length = strlen(path);
        if (path_length >= RUNTIME_PATH_SIZE || path[path_length - 1U] == '/') {
            set_text_error(error, error_len, "event_path must be a normalized path");
            return 0;
        }
        for (size_t index = 0U; index < path_length; ++index) {
            if (iscntrl((unsigned char)path[index]) || path[index] == '\\' ||
                (path[index] == '/' && (index + 1U == path_length || path[index + 1U] == '/'))) {
                set_text_error(error, error_len, "event_path contains an unsafe path character");
                return 0;
            }
        }
        if (msconnector_path_has_parent_reference(path) ||
            strstr(path, "/./") != NULL || strncmp(path, "./", 2U) == 0 ||
            (path_length >= 2U && strcmp(path + path_length - 2U, "/.") == 0) ||
            strcmp(path, ".") == 0 || strcmp(path, "..") == 0) {
            set_text_error(error, error_len, "event_path must not contain a parent or dot segment");
            return 0;
        }
    }
    return 1;
}
static int validate_runtime_config(
    const msconnector_runtime *runtime,
    char *error,
    size_t error_len) {
    if (!msconnector_config_validate(&runtime->config, error, error_len) ||
        !validate_runtime_limits(runtime, error, error_len) ||
        !validate_runtime_body_policy(runtime, error, error_len) ||
        !validate_runtime_rule_source(runtime, error, error_len) ||
        !validate_runtime_event_path(runtime, error, error_len)) {
        return 0;
    }
    return msconnector_directive_adapter_validate_all(error, error_len);
}
static int parse_runtime_config_line(
    msconnector_runtime *runtime,
    char *line,
    unsigned long line_number,
    int is_last_line,
    char *error,
    size_t error_len) {
    char *key;
    char *value;
    char *separator;

    if (strchr(line, '\n') == NULL && !is_last_line) {
        set_text_error(error, error_len, "configuration line is too long");
        return 0;
    }
    trim_right(line);
    key = trim_left(line);
    if (*key == '\0' || *key == '#') {
        return 1;
    }
    separator = strchr(key, '=');
    if (separator == NULL) {
        if (error != NULL && error_len > 0U) {
            (void)snprintf(error, error_len, "invalid configuration line %lu", line_number);
        }
        return 0;
    }
    *separator = '\0';
    value = trim_left(separator + 1);
    trim_right(key);
    trim_right(value);
    if (*key == '\0' || *value == '\0' ||
        !assign_config_value(runtime, key, value, error, error_len)) {
        if (error != NULL && error_len > 0U && error[0] == '\0') {
            (void)snprintf(error, error_len, "invalid configuration line %lu", line_number);
        }
        return 0;
    }
    return 1;
}
/* Read one line and return its length, or 0 at the end of the file and after a
 * read error. strlen() would stop at an embedded NUL and hide the rest of the
 * line. fgets() writes its terminator last, so the last NUL marks the end. */
static size_t read_config_line(FILE *file, char *line, size_t line_size) {
    size_t length = line_size - 1U;

    memset(line, '\n', line_size);
    if (fgets(line, (int)line_size, file) == NULL) {
        return 0U;
    }
    while (line[length] != '\0') {
        --length;
    }
    return length;
}
/* Error messages quote configuration text, so a control character could forge
 * log lines. Only a tab and the line ending are allowed. */
static int config_line_has_control_character(const char *line, size_t length) {
    while (length > 0U && (line[length - 1U] == '\n' || line[length - 1U] == '\r')) {
        --length;
    }
    for (size_t index = 0U; index < length; ++index) {
        const unsigned char value = (unsigned char)line[index];

        if ((value < 0x20U && value != '\t') || value == 0x7fU) {
            return 1;
        }
    }
    return 0;
}
int load_runtime_config(
    msconnector_runtime *runtime,
    const char *connector_name,
    const char *config_path,
    char *error,
    size_t error_len) {
    FILE *file;
    char line[RUNTIME_CONFIG_LINE_SIZE];
    unsigned long line_number = 0UL;
    size_t length;

    if (runtime == NULL || string_is_empty(connector_name) || string_is_empty(config_path)) {
        set_text_error(error, error_len, "connector name and config path are required");
        return 0;
    }
    runtime_defaults(runtime);
    if (!copy_config_value(runtime->connector_name, sizeof(runtime->connector_name),
            connector_name, "connector_name", error, error_len)) {
        return 0;
    }
    file = fopen(config_path, "r");
    if (file == NULL) {
        if (error != NULL && error_len > 0U) {
            (void)snprintf(error, error_len, "cannot open config %s: %s", config_path, strerror(errno));
        }
        return 0;
    }
    while ((length = read_config_line(file, line, sizeof(line))) > 0U) {
        ++line_number;
        if (config_line_has_control_character(line, length)) {
            if (error != NULL && error_len > 0U) {
                (void)snprintf(error, error_len,
                    "configuration line %lu contains a control character", line_number);
            }
            (void)fclose(file);
            return 0;
        }
        if (!parse_runtime_config_line(
                runtime, line, line_number, feof(file), error, error_len)) {
            (void)fclose(file);
            return 0;
        }
    }
    if (ferror(file)) {
        set_text_error(error, error_len, "failed while reading connector configuration");
        (void)fclose(file);
        return 0;
    }
    (void)fclose(file);
    msconnector_config_apply_defaults(&runtime->config);
    return validate_runtime_config(runtime, error, error_len);
}
