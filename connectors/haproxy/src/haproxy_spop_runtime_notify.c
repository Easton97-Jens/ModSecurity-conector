/* SPDX-License-Identifier: Apache-2.0 */
/*
 * NOTIFY request model and message argument parsers.
 *
 * Private part of haproxy_spop_diagnostic_runtime.c, which includes its
 * parts in a fixed order as one translation unit. Include it nowhere
 * else: it uses the definitions of the parts before it.
 */

#include "haproxy_spop_runtime_internal.h"

void free_notify_request(notify_request *request) {
    if (request == 0) {
        return;
    }
    for (unsigned int i = 0; i < request->header_count; ++i) {
        free(request->headers[i].name);
        free(request->headers[i].value);
    }
    free(request->headers);
    request->headers = 0;
    request->header_count = 0;
    free(request->body);
    request->body = 0;
    request->body_len = 0;
}

static void clear_request_headers(notify_request *request) {
    if (request == 0) {
        return;
    }
    for (unsigned int i = 0; i < request->header_count; ++i) {
        free(request->headers[i].name);
        free(request->headers[i].value);
    }
    free(request->headers);
    request->headers = 0;
    request->header_count = 0;
}

static int add_request_header(
        notify_request *request,
        const unsigned char *name,
        size_t name_len,
        const unsigned char *value,
        size_t value_len) {
    runtime_header *headers;
    char *header_name;
    char *header_value;

    if (name_len == 0 || (name == 0 && name_len > 0U) ||
            (value == 0 && value_len > 0U)) {
        return -1;
    }
    if (name_len > MSCONNECTOR_MAX_HEADER_NAME_LENGTH ||
            value_len > MSCONNECTOR_MAX_HEADER_VALUE_LENGTH ||
            request->header_count >= MSCONNECTOR_MAX_HEADER_COUNT ||
            request->header_count == UINT_MAX ||
            sizeof(*request->headers) >
                SIZE_MAX / (size_t)(request->header_count + 1U)) {
        return -1;
    }
    for (size_t index = 0U; index < name_len; ++index) {
        unsigned char ch = name[index];
        int token = (ch >= 'A' && ch <= 'Z') || (ch >= 'a' && ch <= 'z') ||
            (ch >= '0' && ch <= '9') || strchr("!#$%&'*+-.^_`|~", ch) != 0;
        if (!token) {
            return -1;
        }
    }
    for (size_t index = 0U; index < value_len; ++index) {
        unsigned char ch = value[index];
        if (ch == '\0' || ch == '\r' || ch == '\n' ||
                (ch < 0x20U && ch != '\t') || ch == 0x7fU) {
            return -1;
        }
    }
    header_name = dup_header_name(name, name_len);
    header_value = dup_bytes_as_cstring(value, value_len);
    if (header_name == 0 || header_value == 0) {
        free(header_name);
        free(header_value);
        return -1;
    }
    headers = (runtime_header *)realloc(request->headers,
        sizeof(*request->headers) * (request->header_count + 1U));
    if (headers == 0) {
        free(header_name);
        free(header_value);
        return -1;
    }
    request->headers = headers;
    request->headers[request->header_count].name = header_name;
    request->headers[request->header_count].value = header_value;
    request->header_count++;
    return 0;
}

static int parse_headers_bin(notify_request *request, const unsigned char *value, size_t value_len) {
    size_t pos = 0;

    while (pos < value_len) {
        const unsigned char *name;
        const unsigned char *header_value;
        size_t name_len;
        size_t header_value_len;

        if (read_string_ref(value, value_len, &pos, &name, &name_len) != 0 ||
                read_string_ref(value, value_len, &pos, &header_value, &header_value_len) != 0) {
            return -1;
        }
        if (name_len == 0 && header_value_len == 0) {
            if (pos != value_len) {
                return -1;
            }
            request->has_headers_bin = 1;
            return 0;
        }
        if (add_request_header(request, name, name_len, header_value, header_value_len) != 0) {
            return -1;
        }
    }
    return -1;
}

static int parse_header_text_line(notify_request *request,
        const unsigned char *value, size_t start, size_t end)
{
    size_t colon = start;
    size_t header_value_start;

    while (colon < end && value[colon] != ':') {
        colon++;
    }
    if (colon == end) {
        return -1;
    }
    header_value_start = colon + 1U;
    while (header_value_start < end &&
            (value[header_value_start] == ' ' || value[header_value_start] == '\t')) {
        header_value_start++;
    }
    return add_request_header(request, value + start, colon - start,
        value + header_value_start, end - header_value_start);
}

static int parse_headers_text(notify_request *request, const unsigned char *value, size_t value_len) {
    size_t start = 0;
    int complete = 0;

    while (start < value_len) {
        size_t end = start;
        size_t next_start;

        while (end < value_len && value[end] != '\n') {
            end++;
        }
        next_start = end < value_len ? end + 1U : end;
        if (end > start && value[end - 1U] == '\r') {
            end--;
        }
        if (end == start) {
            /* A blank line terminates the textual header block.  Do not
             * silently discard bytes after that delimiter: accepting them
             * would leave two possible interpretations of the same SPOP
             * argument for downstream consumers. */
            if (next_start < value_len) {
                return -1;
            }
            complete = 1;
            break;
        }
        if (parse_header_text_line(request, value, start, end) != 0) {
            return -1;
        }
        start = next_start;
    }
    request->has_headers_text = complete;
    return complete ? 0 : -1;
}

static int read_typed_bytes_ref(
        const unsigned char *data,
        size_t len,
        size_t *pos,
        const unsigned char **value,
        size_t *value_len,
        unsigned int *typed_type) {
    size_t value_pos = *pos;
    unsigned int type;

    if (*pos >= len) {
        return -1;
    }
    type = data[(*pos)++] & SPOP_DATA_TYPE_MASK;
    if (type == 0U) {
        *value = empty_value;
        *value_len = 0;
        if (typed_type != 0) {
            *typed_type = type;
        }
        return 0;
    }
    if (type != SPOP_DATA_STR && type != SPOP_DATA_BIN) {
        *pos = value_pos;
        return skip_typed_data(data, len, pos);
    }
    if (read_string_ref(data, len, pos, value, value_len) != 0) {
        return -1;
    }
    if (typed_type != 0) {
        *typed_type = type;
    }
    return 0;
}

/* Both fetches describe the same complete ordered header collection. */
static int store_notify_header_collection(notify_request *request,
        notify_request *parsed, int other_present)
{
    if (other_present) {
        if (parsed->header_count != request->header_count) {
            return -1;
        }
        for (unsigned int index = 0U; index < request->header_count; ++index) {
            if (strcasecmp(request->headers[index].name,
                    parsed->headers[index].name) != 0 ||
                    strcmp(request->headers[index].value,
                    parsed->headers[index].value) != 0) {
                return -1;
            }
        }
    } else {
        clear_request_headers(request);
        request->headers = parsed->headers;
        request->header_count = parsed->header_count;
        parsed->headers = 0;
        parsed->header_count = 0;
    }
    return 0;
}

static int parse_notify_headers(notify_request *request,
        const unsigned char *data, size_t len, size_t *pos,
        int is_response, int binary)
{
    const unsigned char *value = 0;
    size_t value_len = 0;
    unsigned int typed_type = 0;
    notify_request parsed;

    if (read_typed_bytes_ref(data, len, pos, &value, &value_len, &typed_type) != 0 ||
            (typed_type != SPOP_DATA_STR && typed_type != SPOP_DATA_BIN)) {
        return -1;
    }
    memset(&parsed, 0, sizeof(parsed));
    int parse_result = binary ? parse_headers_bin(&parsed, value, value_len) :
        parse_headers_text(&parsed, value, value_len);
    if (parse_result != 0 || store_notify_header_collection(request, &parsed,
            binary ? request->has_headers_text : request->has_headers_bin) != 0) {
        free_notify_request(&parsed);
        return -1;
    }
    if (binary) {
        request->has_headers_bin = 1;
    } else {
        request->has_headers_text = 1;
    }
    free_notify_request(&parsed);
    if (is_response) {
        request->http_metadata.is_response = 1;
    }
    return 0;
}

static int parse_notify_headers_bin(notify_request *request,
        const unsigned char *data, size_t len, size_t *pos, int is_response)
{
    return parse_notify_headers(request, data, len, pos, is_response, 1);
}

static int parse_notify_headers_text(notify_request *request,
        const unsigned char *data, size_t len, size_t *pos, int is_response)
{
    return parse_notify_headers(request, data, len, pos, is_response, 0);
}

/* Returns zero when a known header argument was consumed, one when the
 * argument belongs to another parser, and -1 for a malformed header value. */
static int parse_notify_header_argument(
        notify_request *request,
        const unsigned char *arg_name,
        size_t arg_name_len,
        const unsigned char *data,
        size_t len,
        size_t *pos) {
    if (KEY_EQUALS_LITERAL(arg_name, arg_name_len, "headers_bin")) {
        return parse_notify_headers_bin(request, data, len, pos, 0);
    }
    if (KEY_EQUALS_LITERAL(arg_name, arg_name_len, "response_headers_bin")) {
        return parse_notify_headers_bin(request, data, len, pos, 1);
    }
    if (KEY_EQUALS_LITERAL(arg_name, arg_name_len, "headers")) {
        return parse_notify_headers_text(request, data, len, pos, 0);
    }
    if (KEY_EQUALS_LITERAL(arg_name, arg_name_len, "response_headers")) {
        return parse_notify_headers_text(request, data, len, pos, 1);
    }
    return 1;
}

static int read_typed_string_to_buffer(
        const unsigned char *data,
        size_t len,
        size_t *pos,
        char *out,
        size_t out_len,
        int *present) {
    size_t value_pos = *pos;
    unsigned int type;
    const unsigned char *value;
    size_t value_len;

    if (*pos >= len) {
        return -1;
    }
    type = data[(*pos)++] & SPOP_DATA_TYPE_MASK;
    if (type == 0U) {
        copy_spop_string(out, out_len, (const unsigned char *)"", 0);
        *present = 1;
        return 0;
    }
    if (type != SPOP_DATA_STR) {
        *pos = value_pos;
        return skip_typed_data(data, len, pos);
    }
    if (read_string_ref(data, len, pos, &value, &value_len) != 0) {
        return -1;
    }
    if (value_len >= out_len) {
        return -1;
    }
    copy_spop_string(out, out_len, value, value_len);
    *present = 1;
    return 0;
}

/* Request targets are security-relevant length-delimited protocol data.  Do
 * not pass them through the generic truncating string helper: ModSecurity
 * must see the complete target, or the request must be rejected before a
 * transaction is started. */
static int read_typed_target_to_buffer(
        const unsigned char *data,
        size_t len,
        size_t *pos,
        char *out,
        size_t out_len,
        int *present) {
    size_t value_pos = *pos;
    unsigned int type;
    const unsigned char *value;
    size_t value_len;

    if (*pos >= len) {
        return -1;
    }
    type = data[(*pos)++] & SPOP_DATA_TYPE_MASK;
    if (type == 0U) {
        copy_spop_string(out, out_len, (const unsigned char *)"", 0U);
        *present = 1;
        return 0;
    }
    if (type != SPOP_DATA_STR ||
            read_string_ref(data, len, pos, &value, &value_len) != 0 ||
            value_len > MSCONNECTOR_MAX_PATH_LENGTH ||
            memchr(value, '\0', value_len) != 0) {
        *pos = value_pos;
        return -1;
    }
    /* out_len is the canonical limit plus its terminator at both call sites. */
    if (out_len < value_len + 1U) {
        *pos = value_pos;
        return -1;
    }
    memcpy(out, value, value_len);
    out[value_len] = '\0';
    *present = 1;
    return 0;
}

static int read_typed_ip_to_buffer(
        const unsigned char *data,
        size_t len,
        size_t *pos,
        char *out,
        size_t out_len,
        int *present) {
    size_t value_pos = *pos;
    unsigned int type;
    size_t address_len;
    int address_family;
    char formatted[INET6_ADDRSTRLEN];

    if (*pos >= len) {
        return -1;
    }
    type = data[(*pos)++] & SPOP_DATA_TYPE_MASK;
    if (type == SPOP_DATA_IPV4) {
        address_len = sizeof(struct in_addr);
        address_family = AF_INET;
    } else if (type == SPOP_DATA_IPV6) {
        address_len = sizeof(struct in6_addr);
        address_family = AF_INET6;
    } else {
        *pos = value_pos;
        return -1;
    }
    if (address_len > len - *pos ||
            inet_ntop(address_family, data + *pos, formatted, sizeof(formatted)) == NULL ||
            strlen(formatted) >= out_len) {
        *pos = value_pos;
        return -1;
    }
    *pos += address_len;
    copy_spop_string(out, out_len, (const unsigned char *)formatted, strlen(formatted));
    *present = 1;
    return 0;
}

/* Correlation identifiers are not display strings: truncating one can make
 * two independent SPOP streams address the same cache slot. Validate the
 * original length-delimited bytes before the C-string copy, so A\0X cannot
 * collapse to A and embedded NUL, empty/control/non-ASCII IDs cannot enter
 * the cache; ordinary ASCII and UUID-style IDs remain valid. */
static int read_typed_request_id(
        const unsigned char *data,
        size_t len,
        size_t *pos,
        char *out,
        size_t out_len,
        int *present) {
    size_t value_pos = *pos;
    unsigned int type;
    const unsigned char *value;
    size_t value_len;

    if (*pos >= len) {
        return -1;
    }
    type = data[(*pos)++] & SPOP_DATA_TYPE_MASK;
    if (type == 0U || type != SPOP_DATA_STR ||
            read_string_ref(data, len, pos, &value, &value_len) != 0 ||
            value_len >= out_len ||
            !msconnector_transaction_contract_validate_transaction_id_bytes(
                (const char *)value, value_len)) {
        *pos = value_pos;
        return -1;
    }
    copy_spop_string(out, out_len, value, value_len);
    *present = 1;
    return 0;
}

static int read_typed_uint32_value(
        const unsigned char *data,
        size_t len,
        size_t *pos,
        unsigned int *out,
        int *present) {
    unsigned int type;
    uint64_t value;

    if (*pos >= len) {
        return -1;
    }
    type = data[(*pos)++] & SPOP_DATA_TYPE_MASK;
    if (type != SPOP_DATA_UINT32) {
        return -1;
    }
    if (read_varint(data, len, pos, &value) != 0) {
        return -1;
    }
    if (value > UINT32_MAX) {
        return -1;
    }
    *out = (unsigned int)value;
    *present = 1;
    return 0;
}

static int read_typed_uint32_loose(
        const unsigned char *data,
        size_t len,
        size_t *pos,
        unsigned int *out,
        int *present) {
    size_t value_pos = *pos;
    unsigned int type;
    uint64_t value;

    if (*pos >= len) {
        return -1;
    }
    type = data[(*pos)++] & SPOP_DATA_TYPE_MASK;
    switch (type) {
        case 2U:
        case SPOP_DATA_UINT32:
        case 4U:
        case 5U:
            if (read_varint(data, len, pos, &value) != 0) {
                return -1;
            }
            *out = value > 0xffffffffULL ? 0xffffffffU : (unsigned int)value;
            *present = 1;
            return 0;
        case SPOP_DATA_BOOL:
            *out = (data[value_pos] & SPOP_BOOL_TRUE) != 0 ? 1U : 0U;
            *present = 1;
            return 0;
        default:
            *pos = value_pos;
            return skip_typed_data(data, len, pos);
    }
}

void parse_disconnect_payload(
        const unsigned char *data,
        size_t len,
        unsigned int *status_code,
        char *message,
        size_t message_len) {
    size_t pos = 0;
    int status_present = 0;
    int message_present = 0;

    if (status_code != 0) {
        *status_code = 0;
    }
    if (message != 0 && message_len > 0) {
        message[0] = '\0';
    }
    while (pos < len) {
        const unsigned char *key;
        size_t key_len;

        if (read_string_ref(data, len, &pos, &key, &key_len) != 0) {
            return;
        }
        if (KEY_EQUALS_LITERAL(key, key_len, "status-code") && status_code != 0) {
            if (read_typed_uint32_value(data, len, &pos, status_code, &status_present) != 0) {
                return;
            }
            continue;
        }
        if (KEY_EQUALS_LITERAL(key, key_len, "message") && message != 0) {
            if (read_typed_string_to_buffer(data, len, &pos, message,
                    message_len, &message_present) != 0) {
                return;
            }
            continue;
        }
        if (skip_typed_data(data, len, &pos) != 0) {
            return;
        }
    }
    (void)status_present;
    (void)message_present;
}

static int parse_notify_body_argument(
        notify_request *request,
        const unsigned char *data,
        size_t len,
        size_t *pos,
        int response_body) {
    const unsigned char *value = 0;
    size_t value_len = 0;
    unsigned int typed_type = 0;

    if (read_typed_bytes_ref(data, len, pos, &value, &value_len, &typed_type) != 0) {
        return -1;
    }
    if (typed_type != SPOP_DATA_STR && typed_type != SPOP_DATA_BIN) {
        return -1;
    }
    if (copy_bytes(&request->body, &request->body_len, value, value_len) != 0) {
        return -1;
    }
    request->has_body = 1;
    if (response_body) {
        request->http_metadata.is_response = 1;
        request->http_metadata.is_response_body = 1;
    }
    return 0;
}

/* Returns zero when a known body argument was consumed, one when the
 * argument belongs to another parser, and -1 for a malformed body value. */
static int parse_notify_body_key_argument(
        notify_request *request,
        const unsigned char *arg_name,
        size_t arg_name_len,
        const unsigned char *data,
        size_t len,
        size_t *pos) {
    if (KEY_EQUALS_LITERAL(arg_name, arg_name_len, "body")) {
        return parse_notify_body_argument(request, data, len, pos, 0);
    }
    if (KEY_EQUALS_LITERAL(arg_name, arg_name_len, "response_body")) {
        return parse_notify_body_argument(request, data, len, pos, 1);
    }
    return 1;
}

typedef struct notify_string_argument {
    const unsigned char *key;
    size_t key_len;
    char *value;
    size_t value_len;
    int *present;
} notify_string_argument;

typedef struct notify_uint_argument {
    const unsigned char *key;
    size_t key_len;
    unsigned int *value;
    int *present;
} notify_uint_argument;

typedef struct notify_response_header_argument {
    const unsigned char *key;
    size_t key_len;
    const unsigned char *header_name;
    size_t header_name_len;
} notify_response_header_argument;

static int parse_notify_string_argument(
        notify_request *request,
        const unsigned char *arg_name,
        size_t arg_name_len,
        const unsigned char *data,
        size_t len,
        size_t *pos) {
    notify_string_argument arguments[] = {
        {(const unsigned char *)"request_id", sizeof("request_id") - 1U, request->request_id, sizeof(request->request_id), &request->has_request_id},
        {(const unsigned char *)"client_ip", sizeof("client_ip") - 1U, request->client_ip, sizeof(request->client_ip), &request->has_client_ip},
        {(const unsigned char *)"server_ip", sizeof("server_ip") - 1U, request->server_ip, sizeof(request->server_ip), &request->has_server_ip},
        {(const unsigned char *)"method", sizeof("method") - 1U, request->method, sizeof(request->method), &request->has_method},
        {(const unsigned char *)"path", sizeof("path") - 1U, request->path, sizeof(request->path), &request->has_path},
        {(const unsigned char *)"uri", sizeof("uri") - 1U, request->uri, sizeof(request->uri), &request->has_uri},
        {(const unsigned char *)"host", sizeof("host") - 1U, request->host, sizeof(request->host), &request->has_host},
        {(const unsigned char *)"test_header", sizeof("test_header") - 1U, request->test_header, sizeof(request->test_header), &request->has_test_header},
    };

    for (size_t index = 0U; index < sizeof(arguments) / sizeof(arguments[0]); ++index) {
        if (key_equals_literal(arg_name, arg_name_len, arguments[index].key,
                arguments[index].key_len)) {
            if (index == 0U) {
                return read_typed_request_id(data, len, pos,
                    arguments[index].value, arguments[index].value_len,
                    arguments[index].present);
            }
            if (index == 1U || index == 2U) {
                return read_typed_ip_to_buffer(data, len, pos,
                    arguments[index].value, arguments[index].value_len,
                    arguments[index].present);
            }
            if (index == 4U || index == 5U) {
                return read_typed_target_to_buffer(data, len, pos,
                    arguments[index].value, arguments[index].value_len,
                    arguments[index].present);
            }
            return read_typed_string_to_buffer(data, len, pos,
                arguments[index].value, arguments[index].value_len,
                arguments[index].present);
        }
    }
    return 1;
}

static int parse_notify_uint_argument(
        notify_request *request,
        const unsigned char *arg_name,
        size_t arg_name_len,
        const unsigned char *data,
        size_t len,
        size_t *pos) {
    notify_uint_argument arguments[] = {
        {(const unsigned char *)"client_port", sizeof("client_port") - 1U, &request->client_port, &request->has_client_port},
        {(const unsigned char *)"server_port", sizeof("server_port") - 1U, &request->server_port, &request->has_server_port},
        {(const unsigned char *)"response_status", sizeof("response_status") - 1U, &request->response_status, &request->http_metadata.has_response_status},
    };

    for (size_t index = 0U; index < sizeof(arguments) / sizeof(arguments[0]); ++index) {
        if (key_equals_literal(arg_name, arg_name_len, arguments[index].key,
                arguments[index].key_len)) {
            int result = read_typed_uint32_loose(data, len, pos,
                arguments[index].value, arguments[index].present);

            if (result != 0) {
                return result;
            }
            /* Endpoint ports are later passed to a C API that takes int.
             * Reject before the unsigned-to-signed conversion so a hostile
             * uint32 value cannot acquire implementation-defined semantics. */
            if ((KEY_EQUALS_LITERAL(arg_name, arg_name_len, "client_port") ||
                    KEY_EQUALS_LITERAL(arg_name, arg_name_len, "server_port")) &&
                    *arguments[index].present && *arguments[index].value > 65535U) {
                return -1;
            }
            return 0;
        }
    }
    return 1;
}

static int parse_notify_response_header_argument(
        notify_request *request,
        const unsigned char *arg_name,
        size_t arg_name_len,
        const unsigned char *data,
        size_t len,
        size_t *pos) {
    static const notify_response_header_argument arguments[] = {
        {(const unsigned char *)"response_header_last_modified", sizeof("response_header_last_modified") - 1U, (const unsigned char *)"Last-Modified", sizeof("Last-Modified") - 1U},
        {(const unsigned char *)"response_header_content_type", sizeof("response_header_content_type") - 1U, (const unsigned char *)"Content-Type", sizeof("Content-Type") - 1U},
        {(const unsigned char *)"response_header_location", sizeof("response_header_location") - 1U, (const unsigned char *)"Location", sizeof("Location") - 1U},
        {(const unsigned char *)"response_header_set_cookie", sizeof("response_header_set_cookie") - 1U, (const unsigned char *)"Set-Cookie", sizeof("Set-Cookie") - 1U},
        {(const unsigned char *)"response_header_server", sizeof("response_header_server") - 1U, (const unsigned char *)"Server", sizeof("Server") - 1U},
    };

    for (size_t index = 0U; index < sizeof(arguments) / sizeof(arguments[0]); ++index) {
        char header_value[2048];
        int present = 0;
        size_t header_value_len = 0U;

        if (!key_equals_literal(arg_name, arg_name_len, arguments[index].key,
                arguments[index].key_len)) {
            continue;
        }
        if (read_typed_string_to_buffer(data, len, pos, header_value,
                sizeof(header_value), &present) != 0) {
            return -1;
        }
        if (present && header_value[0] != '\0' &&
                (bounded_cstring_length(header_value, sizeof(header_value),
                        &header_value_len) != 0 ||
                 add_request_header(request,
                        arguments[index].header_name,
                        arguments[index].header_name_len,
                        (const unsigned char *)header_value,
                        header_value_len) != 0)) {
            return -1;
        }
        request->http_metadata.is_response = 1;
        return 0;
    }
    return 1;
}

static int parse_notify_body_length_argument(
        notify_request *request,
        const unsigned char *arg_name,
        size_t arg_name_len,
        const unsigned char *data,
        size_t len,
        size_t *pos) {

    if (!KEY_EQUALS_LITERAL(arg_name, arg_name_len, "body_len") &&
            !KEY_EQUALS_LITERAL(arg_name, arg_name_len, "response_body_len")) {
        return 1;
    }
    /* HAProxy integer fetches are encoded as signed INT64. Accept only
     * nonnegative, representable integer types; never NULL, boolean, string,
     * or a saturated integer as evidence of a complete sample. */
    if (*pos >= len) {
        return -1;
    }
    unsigned int type = data[(*pos)++];
    uint64_t value;
    if ((type != 2U && type != SPOP_DATA_UINT32 && type != 4U && type != 5U) ||
            read_varint(data, len, pos, &value) != 0 || value > UINT_MAX ||
            (type == 2U && value > INT32_MAX)) {
        return -1;
    }
    request->http_metadata.advertised_body_len = (unsigned int)value;
    request->has_body_len_arg = 1;
    return 0;
}

/* Response-bearing arguments are valid only on response notifications.  Do
 * not let one reclassify a check-request after request-host validation. */
static int notify_argument_is_response_bearing(
        const unsigned char *arg_name,
        size_t arg_name_len) {
    return KEY_EQUALS_LITERAL(arg_name, arg_name_len, "response_headers_bin") ||
        KEY_EQUALS_LITERAL(arg_name, arg_name_len, "response_headers") ||
        KEY_EQUALS_LITERAL(arg_name, arg_name_len, "response_body") ||
        KEY_EQUALS_LITERAL(arg_name, arg_name_len, "response_body_len") ||
        KEY_EQUALS_LITERAL(arg_name, arg_name_len, "response_status") ||
        KEY_EQUALS_LITERAL(arg_name, arg_name_len,
            "response_header_last_modified") ||
        KEY_EQUALS_LITERAL(arg_name, arg_name_len,
            "response_header_content_type") ||
        KEY_EQUALS_LITERAL(arg_name, arg_name_len,
            "response_header_location") ||
        KEY_EQUALS_LITERAL(arg_name, arg_name_len,
            "response_header_set_cookie") ||
        KEY_EQUALS_LITERAL(arg_name, arg_name_len, "response_header_server");
}

static int parse_notify_http_version_argument(notify_request *request,
        const unsigned char *arg_name, size_t arg_name_len,
        const unsigned char *data, size_t len, size_t *pos)
{
    if (!KEY_EQUALS_LITERAL(arg_name, arg_name_len, "http_version")) {
        return 1;
    }
    const unsigned char *value = NULL;
    size_t value_len = 0U;
    unsigned int type = 0U;
    if (read_typed_bytes_ref(data, len, pos, &value, &value_len, &type) != 0 ||
            type != SPOP_DATA_STR || value_len != 3U ||
            (memcmp(value, "1.0", 3U) != 0 && memcmp(value, "1.1", 3U) != 0 &&
             memcmp(value, "2.0", 3U) != 0 && memcmp(value, "3.0", 3U) != 0)) {
        return -1;
    }
    memcpy(request->http_metadata.http_version, value, 3U);
    request->http_metadata.http_version[3] = '\0';
    request->http_metadata.has_http_version = 1;
    return 0;
}

static int parse_notify_argument(
        notify_request *request,
        const unsigned char *arg_name,
        size_t arg_name_len,
        const unsigned char *data,
        size_t len,
        size_t *pos) {
    int result;

    if (!request->http_metadata.is_response &&
            notify_argument_is_response_bearing(arg_name, arg_name_len)) {
        return -1;
    }

    result = parse_notify_http_version_argument(request, arg_name,
        arg_name_len, data, len, pos);
    if (result != 1) {
        return result;
    }

    result = parse_notify_header_argument(request, arg_name, arg_name_len, data, len, pos);
    if (result != 1) {
        return result;
    }
    result = parse_notify_body_key_argument(request, arg_name, arg_name_len, data, len, pos);
    if (result != 1) {
        return result;
    }
    result = parse_notify_string_argument(request, arg_name, arg_name_len, data, len, pos);
    if (result != 1) {
        return result;
    }
    result = parse_notify_uint_argument(request, arg_name, arg_name_len, data, len, pos);
    if (result != 1) {
        return result;
    }
    result = parse_notify_response_header_argument(
        request, arg_name, arg_name_len, data, len, pos);
    if (result != 1) {
        return result;
    }
    result = parse_notify_body_length_argument(
        request, arg_name, arg_name_len, data, len, pos);
    if (result != 1) {
        return result;
    }
    return skip_typed_data(data, len, pos);
}

static int parse_notify_message_header(const unsigned char *data, size_t len,
        size_t *pos, notify_request *request, unsigned int *nb_args) {
    const unsigned char *message_name;
    size_t message_name_len;
    unsigned char argument_count;

    if (data == 0 || pos == 0 || request == 0 || nb_args == 0 ||
            *pos > len) {
        return -1;
    }
    if (read_string_ref(data, len, pos, &message_name, &message_name_len) != 0) {
        return -1;
    }
    if (!KEY_EQUALS_LITERAL(message_name, message_name_len, "check-request") &&
            !KEY_EQUALS_LITERAL(message_name, message_name_len, "check-response") &&
            !KEY_EQUALS_LITERAL(message_name, message_name_len, "check-response-body")) {
        return -1;
    }
    if (read_byte(data, len, pos, &argument_count) != 0) {
        return -1;
    }
    copy_spop_string(request->message_name, sizeof(request->message_name),
        message_name, message_name_len);
    request->http_metadata.is_response =
        KEY_EQUALS_LITERAL(message_name, message_name_len, "check-response") ||
        KEY_EQUALS_LITERAL(message_name, message_name_len, "check-response-body");
    request->http_metadata.is_response_body =
        KEY_EQUALS_LITERAL(message_name, message_name_len, "check-response-body");
    *nb_args = argument_count;
    request->has_notify = 1;
    return 0;
}

static int parse_notify_arguments(const unsigned char *data, size_t len,
        size_t *pos, notify_request *request, unsigned int nb_args) {
    const unsigned char *seen_keys[256];
    size_t seen_key_lengths[256];
    size_t seen_key_count = 0U;

    for (unsigned int i = 0; i < nb_args; ++i) {
        const unsigned char *arg_name;
        size_t arg_name_len;

        if (read_string_ref(data, len, pos, &arg_name, &arg_name_len) != 0 ||
                seen_key_count >= sizeof(seen_keys) / sizeof(seen_keys[0])) {
            return -1;
        }
        for (size_t seen = 0U; seen < seen_key_count; ++seen) {
            if (seen_key_lengths[seen] == arg_name_len &&
                    memcmp(seen_keys[seen], arg_name, arg_name_len) == 0) {
                return -1;
            }
        }
        seen_keys[seen_key_count] = arg_name;
        seen_key_lengths[seen_key_count++] = arg_name_len;
        if (parse_notify_argument(request, arg_name, arg_name_len, data, len, pos) != 0) {
            return -1;
        }
    }
    return 0;
}

int parse_notify_payload(const unsigned char *data, size_t len, notify_request *request) {
    size_t pos = 0U;
    unsigned int nb_args;

    memset(request, 0, sizeof(*request));
    if ((data == 0 && len > 0U) ||
            parse_notify_message_header(data, len, &pos, request, &nb_args) != 0 ||
            parse_notify_arguments(data, len, &pos, request, nb_args) != 0 ||
            pos != len) {
        free_notify_request(request);
        return -1;
    }
    return request->has_notify ? 0 : -1;
}
