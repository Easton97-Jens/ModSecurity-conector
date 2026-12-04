/* SPDX-License-Identifier: Apache-2.0 */
/*
 * Agent configuration defaults, keys and file loading.
 *
 * Private part of haproxy_spop_diagnostic_runtime.c, which includes its
 * parts in a fixed order as one translation unit. Include it nowhere
 * else: it uses the definitions of the parts before it.
 */

static void config_init(agent_config *config) {
    memset(config, 0, sizeof(*config));
    copy_spop_string(config->host, sizeof(config->host),
        (const unsigned char *)"127.0.0.1", sizeof("127.0.0.1") - 1U);
    copy_spop_string(config->mode, sizeof(config->mode),
        (const unsigned char *)"block", sizeof("block") - 1U);
    copy_spop_string(config->fail_mode, sizeof(config->fail_mode),
        (const unsigned char *)"closed", sizeof("closed") - 1U);
    copy_spop_string(config->runtime_mode, sizeof(config->runtime_mode),
        (const unsigned char *)"production", sizeof("production") - 1U);
    copy_spop_string(config->variant, sizeof(config->variant),
        (const unsigned char *)"-", sizeof("-") - 1U);
    copy_spop_string(config->response_companion, sizeof(config->response_companion),
        (const unsigned char *)"none", sizeof("none") - 1U);
    config->response_companion_uid = UINT_MAX;
    config->response_companion_gid = UINT_MAX;
    copy_spop_string(config->log_file, sizeof(config->log_file),
        (const unsigned char *)"-", sizeof("-") - 1U);
    config->response_body_timeout_ms = 0U;
    config->spoe_timeout_ms = 2000U;
    /* A slow or incomplete HELLO consumes one bounded peer worker only. */
    config->worker_count = 8U;
    config->max_transactions = 4096U;
}

static int parse_bounded_uint_range(const char *value, unsigned long minimum,
        unsigned long maximum, unsigned int *out) {
    char *end = 0;
    unsigned long parsed;

    if (value == 0 || out == 0 || value[0] < '0' || value[0] > '9' ||
            minimum > maximum ||
            maximum > (unsigned long)UINT_MAX) {
        return -1;
    }
    errno = 0;
    parsed = strtoul(value, &end, 10);
    if (errno != 0 || end == value || *end != '\0' ||
            parsed < minimum || parsed > maximum) {
        return -1;
    }
    *out = (unsigned int)parsed;
    return 0;
}

static int parse_bounded_uint(const char *value, unsigned long maximum,
        unsigned int *out) {
    return parse_bounded_uint_range(value, 1UL, maximum, out);
}

static int valid_fail_mode(const char *value) {
    return value != 0 && (strcmp(value, "closed") == 0 ||
        strcmp(value, "open") == 0);
}

static int valid_loopback_host(const char *value) {
    return value != 0 && strcmp(value, "127.0.0.1") == 0;
}

static int parse_listen(agent_config *config, const char *listen_value) {
    const char *colon;
    size_t host_len;
    unsigned int port;

    if (listen_value == 0 || listen_value[0] == '\0') {
        return -1;
    }
    colon = strrchr(listen_value, ':');
    if (colon == 0 || colon == listen_value || colon[1] == '\0') {
        return -1;
    }
    host_len = (size_t)(colon - listen_value);
    if (host_len >= sizeof(config->host)) {
        return -1;
    }
    if (host_len != sizeof("127.0.0.1") - 1U ||
            memcmp(listen_value, "127.0.0.1", host_len) != 0) {
        return -1;
    }
    memcpy(config->host, listen_value, host_len);
    config->host[host_len] = '\0';
    if (parse_bounded_uint_range(colon + 1, 1UL, 65535UL, &port) != 0) {
        return -1;
    }
    config->port = port;
    return 0;
}

static int config_set_string(agent_config *config, const char *key, const char *value) {
#define SET_STRING_FIELD(name, field) \
    if (strcmp(key, name) == 0) { \
        copy_spop_string(config->field, sizeof(config->field), \
            (const unsigned char *)value, safe_cstring_length(value, RUNTIME_TEXT_LIMIT)); \
        return 1; \
    }
    SET_STRING_FIELD("ready-file", ready_file)
    SET_STRING_FIELD("pid-file", pid_file)
    SET_STRING_FIELD("port-file", port_file)
    SET_STRING_FIELD("log-file", log_file)
    SET_STRING_FIELD("decision-log", decision_log)
    SET_STRING_FIELD("audit-log", audit_log)
    SET_STRING_FIELD("modsecurity-conf", modsecurity_conf)
    SET_STRING_FIELD("crs-root", crs_root)
    SET_STRING_FIELD("rules-file", rules_file)
    SET_STRING_FIELD("rules-dir", rules_dir)
    SET_STRING_FIELD("mode", mode)
    SET_STRING_FIELD("runtime-mode", runtime_mode)
    SET_STRING_FIELD("variant", variant)
    SET_STRING_FIELD("case", case_name)
    SET_STRING_FIELD("response-companion", response_companion)
    SET_STRING_FIELD("response-companion-socket", response_companion_socket)
#undef SET_STRING_FIELD
    return 0;
}

static int config_set_scalar_identity(agent_config *config, const char *key,
        const char *value) {
    if (strcmp(key, "fail-mode") == 0) {
        if (!valid_fail_mode(value)) {
            return -1;
        }
        copy_spop_string(config->fail_mode, sizeof(config->fail_mode),
            (const unsigned char *)value, strlen(value));
        return 1;
    }
    if (strcmp(key, "response-companion-uid") == 0) {
        return parse_bounded_uint_range(value, 0UL, (unsigned long)UINT_MAX,
            &config->response_companion_uid) == 0 ? 1 : -1;
    }
    if (strcmp(key, "response-companion-gid") == 0) {
        return parse_bounded_uint_range(value, 0UL, (unsigned long)UINT_MAX,
            &config->response_companion_gid) == 0 ? 1 : -1;
    }
    if (strcmp(key, "expected-status") == 0) {
        return parse_bounded_uint_range(value, 0UL, (unsigned long)UINT_MAX,
            &config->expected_status) == 0 ? 1 : -1;
    }
    return 0;
}

static int config_set_scalar_limits(agent_config *config, const char *key,
        const char *value) {
    if (strcmp(key, "response-body-timeout") == 0) {
        return parse_bounded_uint_range(value, 0UL, 60000UL,
            &config->response_body_timeout_ms) == 0 ? 1 : -1;
    }
    if (strcmp(key, "spoe-timeout") == 0) {
        return parse_bounded_uint(value, 60000UL, &config->spoe_timeout_ms) == 0 ? 1 : -1;
    }
    if (strcmp(key, "worker-count") == 0) {
        if (parse_bounded_uint(value, SPOP_MAX_WORKER_COUNT,
                &config->worker_count) != 0 ||
                config->worker_count < SPOP_MIN_WORKER_COUNT) {
            return -1;
        }
        return 1;
    }
    if (strcmp(key, "max-transactions") == 0) {
        return parse_bounded_uint(value, SPOP_MAX_TRANSACTIONS,
            &config->max_transactions) == 0 ? 1 : -1;
    }
    return 0;
}

static int config_set_scalar_flags(agent_config *config, const char *key,
        const char *value) {
    if (strcmp(key, "debug") == 0) {
        config->debug = strcmp(value, "1") == 0 || strcmp(value, "true") == 0 ||
            strcmp(value, "yes") == 0 || strcmp(value, "on") == 0;
        return 1;
    }
    if (strcmp(key, "enable-response-headers") == 0 ||
            strcmp(key, "response-phases") == 0) {
        config->response_phases_enabled = strcmp(value, "0") != 0 &&
            strcmp(value, "false") != 0 && strcmp(value, "off") != 0 &&
            strcmp(value, "no") != 0;
        return 1;
    }
    return 0;
}

static int config_set_scalar(agent_config *config, const char *key, const char *value) {
    int result = config_set_scalar_identity(config, key, value);
    if (result != 0) {
        return result;
    }
    result = config_set_scalar_limits(config, key, value);
    if (result != 0) {
        return result;
    }
    return config_set_scalar_flags(config, key, value);
}

static int config_set_endpoint(agent_config *config, const char *key, const char *value) {
    if (strcmp(key, "listen") == 0) {
        return parse_listen(config, value);
    }
    if (strcmp(key, "host") == 0) {
        if (!valid_loopback_host(value)) {
            return -1;
        }
        copy_spop_string(config->host, sizeof(config->host),
            (const unsigned char *)value, safe_cstring_length(value, RUNTIME_TEXT_LIMIT));
        return 0;
    }
    if (strcmp(key, "port") == 0) {
        return parse_bounded_uint_range(value, 1UL, 65535UL, &config->port);
    }
    return 1;
}

static int config_set(agent_config *config, const char *key, const char *value) {
    if (config == 0 || key == 0 || value == 0) {
        return -1;
    }
    if (strcmp(key, "request-body-limit") == 0 ||
            strcmp(key, "response-body-limit") == 0 ||
            strcmp(key, "body-limit-action") == 0) {
        /* Name the retired keys as constants; never echo the caller's key. */
        fprintf(stderr,
            "request-body-limit, response-body-limit and body-limit-action are removed; "
            "configure native SecRequestBodyLimit/Action or SecResponseBodyLimit/Action in the rules file\n");
        return -1;
    }
    {
        int endpoint = config_set_endpoint(config, key, value);
        if (endpoint != 1) {
            return endpoint;
        }
    }
    if (config_set_string(config, key, value) != 0) {
        return 0;
    }
    {
        int scalar = config_set_scalar(config, key, value);
        if (scalar != 0) {
            return scalar > 0 ? 0 : -1;
        }
    }
    return -1;
}

static char *trim_in_place(char *value) {
    char *end;
    size_t len;

    while (*value == ' ' || *value == '\t' || *value == '\r' || *value == '\n') {
        value++;
    }
    if (bounded_cstring_length(value, RUNTIME_TEXT_LIMIT, &len) != 0) {
        return value;
    }
    end = value + len;
    while (end > value && (end[-1] == ' ' || end[-1] == '\t' ||
            end[-1] == '\r' || end[-1] == '\n')) {
        *--end = '\0';
    }
    return value;
}

/* Read one physical configuration line without treating a NUL byte as a
 * string terminator.  `fgets()` would otherwise hide a malicious suffix after
 * an embedded NUL from all subsequent C-string validation. */
static int read_config_line(FILE *file, char *line, size_t line_capacity) {
    size_t length = 0U;
    int character;

    if (file == 0 || line == 0 || line_capacity < 2U) {
        return -1;
    }
    for (;;) {
        character = fgetc(file);
        if (character == EOF) {
            if (ferror(file)) {
                return -1;
            }
            if (length == 0U) {
                return 0;
            }
            line[length] = '\0';
            return 1;
        }
        if (character == '\0' || length + 1U >= line_capacity) {
            return -1;
        }
        if (character == '\n') {
            line[length] = '\0';
            return 1;
        }
        line[length++] = (char)character;
    }
}

static int load_config_file(agent_config *config, const char *path) {
    char line[8192];
    FILE *file;
    int line_result;

    if (path == 0 || path[0] == '\0') {
        return 0;
    }
    file = fopen(path, "r");
    if (file == 0) {
        return -1;
    }
    while ((line_result = read_config_line(file, line, sizeof(line))) > 0) {
        char *key;
        const char *value;
        char *equals;
        key = trim_in_place(line);
        if (key[0] == '\0' || key[0] == '#') {
            continue;
        }
        equals = strchr(key, '=');
        if (equals == 0) {
            fclose(file);
            return -1;
        }
        *equals = '\0';
        value = trim_in_place(equals + 1);
        key = trim_in_place(key);
        if (config_set(config, key, value) != 0) {
            fclose(file);
            return -1;
        }
    }
    if (line_result < 0) {
        fclose(file);
        return -1;
    }
    fclose(file);
    return 0;
}

static int mode_enforces(const agent_config *config) {
    return strcmp(config->mode, "detect-only") != 0;
}
