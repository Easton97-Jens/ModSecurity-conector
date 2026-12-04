/* SPDX-License-Identifier: Apache-2.0 */
/*
 * Unit test for the HAProxy SPOP payload decoders (review item B10). It
 * includes connectors/haproxy/src/haproxy_spop_diagnostic_runtime.c with its
 * main() renamed, so the static decoders run exactly as the agent runs them
 * on a received frame payload:
 *
 *   read_varint           SPOP variable-length integer
 *   parse_hello_payload   HAPROXY-HELLO key/value list
 *   parse_notify_payload  NOTIFY message and its typed arguments
 *
 * Payloads are encoded here independently of the agent's own encoder; the
 * varint encoder is anchored to hand-computed SPOP byte vectors. Each case
 * states whether the decoder accepts it. Accepted cases check the decoded
 * values; every payload is passed in an exactly sized heap copy, so the
 * sanitizer build reports any read past its end.
 */
#define main haproxy_spoa_runtime_main_unused
#include "../src/haproxy_spop_diagnostic_runtime.c"
#undef main

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define TEST_BUFFER_SIZE 16384U
#define TEST_TYPE_INT32 2U

/* Wire text: `size` bytes of `bytes`, or `size` copies of 'a' without bytes. */
typedef struct text {
    const char *bytes;
    size_t size;
} text;

#define TEXT(literal) {(literal), sizeof(literal) - 1U}
#define FILLED(count) {NULL, (count)}

typedef struct builder {
    unsigned char data[TEST_BUFFER_SIZE];
    size_t size;
    int overflow;
    size_t count_position;
    size_t arguments;
} builder;

typedef struct header_pair {
    const char *name;
    const char *value;
} header_pair;

static builder scratch;
static builder blob;

static void put_bytes(builder *out, const void *bytes, size_t size) {
    if (out->overflow || size > sizeof(out->data) - out->size) {
        out->overflow = 1;
        return;
    }
    if (size > 0U) {
        memcpy(out->data + out->size, bytes, size);
    }
    out->size += size;
}

static void put_byte(builder *out, unsigned int value) {
    const unsigned char byte = (unsigned char)(value & 0xffU);

    put_bytes(out, &byte, 1U);
}

/* SPOP varint as HAProxy encodes it (encode_varint in spoe.h). */
static void put_varint(builder *out, uint64_t value) {
    unsigned char bytes[10];
    size_t count = 0U;

    if (value < 240U) {
        bytes[count++] = (unsigned char)value;
    } else {
        bytes[count++] = (unsigned char)((value & 0xffU) | 240U);
        value = (value - 240U) >> 4;
        while (value >= 128U) {
            bytes[count++] = (unsigned char)((value & 0xffU) | 128U);
            value = (value - 128U) >> 7;
        }
        bytes[count++] = (unsigned char)value;
    }
    put_bytes(out, bytes, count);
}

static void put_text(builder *out, text value) {
    put_varint(out, value.size);
    if (value.bytes != NULL) {
        put_bytes(out, value.bytes, value.size);
        return;
    }
    if (out->overflow || value.size > sizeof(out->data) - out->size) {
        out->overflow = 1;
        return;
    }
    memset(out->data + out->size, 'a', value.size);
    out->size += value.size;
}

static void put_string(builder *out, const char *value) {
    const text wire = {value, strlen(value)};

    put_text(out, wire);
}

static void start(builder *out) {
    memset(out, 0, sizeof(*out));
}

static unsigned char *exact_copy(const builder *in) {
    unsigned char *copy = malloc(in->size == 0U ? 1U : in->size);

    if (copy == NULL) {
        (void)fprintf(stderr, "allocation failed\n");
        exit(2);
    }
    if (in->size > 0U) {
        memcpy(copy, in->data, in->size);
    }
    return copy;
}

/* ---- read_varint ------------------------------------------------------ */

typedef struct varint_case {
    const char *name;
    unsigned char bytes[12];
    size_t size;
    int accepted;
    uint64_t value;
    size_t consumed;
} varint_case;

static const varint_case varint_cases[] = {
    {"varint-zero", {0x00U}, 1U, 1, 0U, 1U},
    {"varint-largest-single-byte", {0xefU}, 1U, 1, 239U, 1U},
    {"varint-240", {0xf0U, 0x00U}, 2U, 1, 240U, 2U},
    {"varint-16380", {0xfcU, 0xf0U, 0x06U}, 3U, 1, 16380U, 3U},
    {"varint-stops-at-final-byte", {0xf0U, 0x00U, 0x7fU}, 3U, 1, 240U, 2U},
    {"varint-empty", {0x00U}, 0U, 0, 0U, 0U},
    {"varint-missing-continuation", {0xf0U}, 1U, 0, 0U, 0U},
    {"varint-truncated-continuation", {0xf0U, 0x80U}, 2U, 0, 0U, 0U},
    {"varint-eleven-bytes", {0xffU, 0xffU, 0xffU, 0xffU, 0xffU, 0xffU, 0xffU, 0xffU,
        0xffU, 0xffU, 0x01U}, 11U, 0, 0U, 0U},
    {"varint-overflowing-final-byte", {0xffU, 0xffU, 0xffU, 0xffU, 0xffU, 0xffU, 0xffU,
        0xffU, 0xffU, 0x7fU}, 10U, 0, 0U, 0U},
    /* At shift 60 only the low four bits of the final byte fit. 0x10 would
     * shift out entirely without overflowing the sum, so only the shift
     * range check rejects it; 0x00 is the accepted neighbor. */
    {"varint-final-byte-shift-60-zero", {0xf0U, 0x80U, 0x80U, 0x80U, 0x80U, 0x80U, 0x80U,
        0x80U, 0x80U, 0x00U}, 10U, 1, 1161999626690365680U, 10U},
    {"varint-final-byte-shifted-out", {0xf0U, 0x80U, 0x80U, 0x80U, 0x80U, 0x80U, 0x80U,
        0x80U, 0x80U, 0x10U}, 10U, 0, 0U, 0U},
};

static int run_varint_case(const varint_case *test) {
    builder in;
    unsigned char *copy;
    size_t pos = 0U;
    uint64_t value = 0U;
    int result;
    int ok;

    start(&in);
    put_bytes(&in, test->bytes, test->size);
    copy = exact_copy(&in);
    result = read_varint(copy, in.size, &pos, &value);
    ok = (result == 0) == test->accepted &&
        (result != 0 || (value == test->value && pos == test->consumed));
    if (!ok) {
        (void)fprintf(stderr, "case %s: result=%d value=%llu pos=%zu\n",
            test->name, result, (unsigned long long)value, pos);
    }
    free(copy);
    return ok;
}

/* The encoder above and the agent's decoder agree on boundary values. */
static int run_varint_round_trip(void) {
    static const uint64_t values[] = {
        0U, 1U, 239U, 240U, 241U, 2287U, 2288U, 16380U, 65535U, 65536U,
        UINT32_MAX, (uint64_t)UINT32_MAX + 1U, UINT64_MAX / 2U, UINT64_MAX
    };
    int ok = 1;

    for (size_t index = 0U; index < sizeof(values) / sizeof(values[0]); ++index) {
        builder in;
        unsigned char *copy;
        size_t pos = 0U;
        uint64_t decoded = 0U;

        start(&in);
        put_varint(&in, values[index]);
        copy = exact_copy(&in);
        if (read_varint(copy, in.size, &pos, &decoded) != 0 ||
            decoded != values[index] || pos != in.size) {
            (void)fprintf(stderr, "case varint-round-trip: %llu failed\n",
                (unsigned long long)values[index]);
            ok = 0;
        }
        free(copy);
    }
    return ok;
}

/* ---- parse_hello_payload --------------------------------------------- */

static void hello_str(builder *out, const char *key, const char *value) {
    put_string(out, key);
    put_byte(out, SPOP_DATA_STR);
    put_string(out, value);
}

static void hello_uint(builder *out, const char *key, uint64_t value) {
    put_string(out, key);
    put_byte(out, SPOP_DATA_UINT32);
    put_varint(out, value);
}

static void hello_bool(builder *out, const char *key, int value) {
    put_string(out, key);
    put_byte(out, SPOP_DATA_BOOL | (value ? SPOP_BOOL_TRUE : 0U));
}

static void hello_base(builder *out, uint64_t max_frame_size) {
    hello_str(out, "supported-versions", "2.0");
    hello_uint(out, "max-frame-size", max_frame_size);
    hello_str(out, "capabilities", "");
}

static void hello_complete(builder *out) { hello_base(out, 16380U); }
static void hello_healthcheck(builder *out) {
    hello_base(out, 16380U);
    hello_bool(out, "healthcheck", 1);
}
static void hello_frame_size_clamped(builder *out) { hello_base(out, 100000U); }
static void hello_frame_size_minimum(builder *out) { hello_base(out, SPOP_MIN_FRAME_SIZE); }
static void hello_frame_size_too_small(builder *out) {
    hello_base(out, SPOP_MIN_FRAME_SIZE - 1U);
}
static void hello_versions_legacy(builder *out) {
    hello_str(out, "supported-versions", "1.0");
    hello_uint(out, "max-frame-size", 16380U);
    hello_str(out, "capabilities", "pipelining");
}
static void hello_versions_unsupported(builder *out) {
    hello_str(out, "supported-versions", "3.0");
    hello_uint(out, "max-frame-size", 16380U);
    hello_str(out, "capabilities", "");
}
static void hello_missing_versions(builder *out) {
    hello_uint(out, "max-frame-size", 16380U);
    hello_str(out, "capabilities", "");
}
static void hello_missing_frame_size(builder *out) {
    hello_str(out, "supported-versions", "2.0");
    hello_str(out, "capabilities", "");
}
static void hello_missing_capabilities(builder *out) {
    hello_str(out, "supported-versions", "2.0");
    hello_uint(out, "max-frame-size", 16380U);
}
static void hello_frame_size_as_string(builder *out) {
    hello_str(out, "supported-versions", "2.0");
    hello_str(out, "max-frame-size", "16380");
    hello_str(out, "capabilities", "");
}
static void hello_unknown_key(builder *out) {
    hello_base(out, 16380U);
    hello_str(out, "engine-id", "abc");
}
static void hello_unknown_type(builder *out) {
    hello_base(out, 16380U);
    put_string(out, "engine-id");
    put_byte(out, 10U);
}
static void hello_truncated_value(builder *out) {
    hello_base(out, 16380U);
    put_string(out, "engine-id");
    put_byte(out, SPOP_DATA_STR);
    put_varint(out, 4U);
    put_bytes(out, "ab", 2U);
}

typedef struct hello_case {
    const char *name;
    void (*build)(builder *out); /* NULL: empty payload */
    int accepted;
    unsigned int max_frame_size;
    int healthcheck;
} hello_case;

static const hello_case hello_cases[] = {
    {"hello-complete", hello_complete, 1, 16380U, 0},
    {"hello-healthcheck", hello_healthcheck, 1, 16380U, 1},
    {"hello-frame-size-clamped", hello_frame_size_clamped, 1, SPOP_FRAME_MAX, 0},
    {"hello-frame-size-minimum", hello_frame_size_minimum, 1, SPOP_MIN_FRAME_SIZE, 0},
    {"hello-frame-size-too-small", hello_frame_size_too_small, 0, 0U, 0},
    {"hello-versions-legacy", hello_versions_legacy, 1, 16380U, 0},
    {"hello-versions-unsupported", hello_versions_unsupported, 0, 0U, 0},
    {"hello-missing-versions", hello_missing_versions, 0, 0U, 0},
    {"hello-missing-frame-size", hello_missing_frame_size, 0, 0U, 0},
    {"hello-missing-capabilities", hello_missing_capabilities, 0, 0U, 0},
    {"hello-frame-size-as-string", hello_frame_size_as_string, 0, 0U, 0},
    {"hello-unknown-key-skipped", hello_unknown_key, 1, 16380U, 0},
    {"hello-unknown-type", hello_unknown_type, 0, 0U, 0},
    {"hello-truncated-value", hello_truncated_value, 0, 0U, 0},
    {"hello-empty", NULL, 0, 0U, 0},
};

static int run_hello_case(const hello_case *test) {
    hello_info hello;
    unsigned char *copy;
    int result;
    int ok;

    start(&scratch);
    if (test->build != NULL) {
        test->build(&scratch);
    }
    if (scratch.overflow) {
        (void)fprintf(stderr, "case %s: payload builder overflow\n", test->name);
        return 0;
    }
    copy = exact_copy(&scratch);
    result = parse_hello_payload(copy, scratch.size, &hello);
    ok = (result == 0) == test->accepted &&
        (result != 0 || (hello.has_supported_versions && hello.has_max_frame_size &&
            hello.has_capabilities && hello.max_frame_size == test->max_frame_size &&
            hello.healthcheck == test->healthcheck));
    if (!ok) {
        (void)fprintf(stderr, "case %s: result=%d max_frame_size=%u healthcheck=%d\n",
            test->name, result, hello.max_frame_size, hello.healthcheck);
    }
    free(copy);
    return ok;
}

/* ---- parse_notify_payload -------------------------------------------- */

static void message(builder *out, const char *name) {
    start(out);
    put_string(out, name);
    out->count_position = out->size;
    put_byte(out, 0U);
}

/* Writes the argument count; `extra` declares arguments that are absent. */
static void end_message(builder *out, size_t extra) {
    if (!out->overflow && out->count_position < out->size) {
        out->data[out->count_position] = (unsigned char)((out->arguments + extra) & 0xffU);
    }
}

static void arg_typed_text(builder *out, const char *name, unsigned int type, text value) {
    put_string(out, name);
    put_byte(out, type);
    put_text(out, value);
    ++out->arguments;
}

static void arg_str(builder *out, const char *name, text value) {
    arg_typed_text(out, name, SPOP_DATA_STR, value);
}

static void arg_bin(builder *out, const char *name, text value) {
    arg_typed_text(out, name, SPOP_DATA_BIN, value);
}

static void arg_number(builder *out, const char *name, unsigned int type, uint64_t value) {
    put_string(out, name);
    put_byte(out, type);
    put_varint(out, value);
    ++out->arguments;
}

static void arg_raw(builder *out, const char *name, unsigned int type,
    const unsigned char *bytes, size_t size) {
    put_string(out, name);
    put_byte(out, type);
    put_bytes(out, bytes, size);
    ++out->arguments;
}

static void arg_text(builder *out, const char *name, const char *value) {
    const text wire = {value, strlen(value)};

    arg_str(out, name, wire);
}

static const unsigned char client_ipv4[4] = {192U, 0U, 2U, 10U};
static const unsigned char server_ipv6[16] = {
    0x20U, 0x01U, 0x0dU, 0xb8U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0x05U
};

/* Encoded headers_bin value: name/value strings, then an empty pair. */
static text headers_blob(const header_pair *headers, size_t count, int terminated,
    size_t trailing) {
    text value;

    start(&blob);
    for (size_t index = 0U; index < count; ++index) {
        put_string(&blob, headers[index].name);
        put_string(&blob, headers[index].value);
    }
    if (terminated) {
        put_varint(&blob, 0U);
        put_varint(&blob, 0U);
    }
    for (size_t index = 0U; index < trailing; ++index) {
        put_byte(&blob, 'x');
    }
    value.bytes = (const char *)blob.data;
    value.size = blob.size;
    return value;
}

static const header_pair request_headers[] = {
    {"host", "example.test"},
    {"CONTENT-TYPE", "text/plain"},
};

static void notify_request_complete(builder *out) {
    message(out, "check-request");
    arg_text(out, "request_id", "req-1");
    arg_raw(out, "client_ip", SPOP_DATA_IPV4, client_ipv4, sizeof(client_ipv4));
    arg_number(out, "client_port", SPOP_DATA_UINT32, 40000U);
    arg_raw(out, "server_ip", SPOP_DATA_IPV6, server_ipv6, sizeof(server_ipv6));
    arg_number(out, "server_port", SPOP_DATA_UINT32, 8443U);
    arg_text(out, "method", "POST");
    arg_text(out, "path", "/a");
    arg_text(out, "uri", "/a?b=1");
    arg_text(out, "host", "example.test");
    arg_text(out, "http_version", "1.1");
    arg_bin(out, "headers_bin", headers_blob(request_headers, 2U, 1, 0U));
    arg_bin(out, "body", (text)TEXT("abc"));
    arg_number(out, "body_len", SPOP_DATA_UINT32, 3U);
    end_message(out, 0U);
}

static int check_request_complete(const notify_request *request) {
    return strcmp(request->message_name, "check-request") == 0 &&
        request->has_notify && request->has_request_id &&
        strcmp(request->request_id, "req-1") == 0 &&
        request->has_client_ip && strcmp(request->client_ip, "192.0.2.10") == 0 &&
        request->has_client_port && request->client_port == 40000U &&
        request->has_server_ip && strcmp(request->server_ip, "2001:db8::5") == 0 &&
        request->has_server_port && request->server_port == 8443U &&
        request->has_method && strcmp(request->method, "POST") == 0 &&
        request->has_path && strcmp(request->path, "/a") == 0 &&
        request->has_uri && strcmp(request->uri, "/a?b=1") == 0 &&
        request->has_host && strcmp(request->host, "example.test") == 0 &&
        request->http_metadata.has_http_version &&
        strcmp(request->http_metadata.http_version, "1.1") == 0 &&
        request->has_headers_bin && !request->has_headers_text &&
        request->header_count == 2U &&
        strcmp(request->headers[0].name, "Host") == 0 &&
        strcmp(request->headers[0].value, "example.test") == 0 &&
        strcmp(request->headers[1].name, "Content-Type") == 0 &&
        strcmp(request->headers[1].value, "text/plain") == 0 &&
        request->has_body && request->body_len == 3U &&
        memcmp(request->body, "abc", 3U) == 0 &&
        request->has_body_len_arg && request->http_metadata.advertised_body_len == 3U &&
        !request->http_metadata.is_response && !request->http_metadata.is_response_body;
}

static const header_pair response_headers[] = {{"content-type", "text/html"}};

static void notify_response_complete(builder *out) {
    message(out, "check-response");
    arg_text(out, "request_id", "req-1");
    arg_number(out, "response_status", SPOP_DATA_UINT32, 403U);
    arg_text(out, "http_version", "2.0");
    arg_bin(out, "response_headers_bin", headers_blob(response_headers, 1U, 1, 0U));
    end_message(out, 0U);
}

static int check_response_complete(const notify_request *request) {
    return strcmp(request->message_name, "check-response") == 0 &&
        request->http_metadata.is_response && !request->http_metadata.is_response_body &&
        request->http_metadata.has_response_status && request->response_status == 403U &&
        strcmp(request->http_metadata.http_version, "2.0") == 0 &&
        request->header_count == 1U &&
        strcmp(request->headers[0].name, "Content-Type") == 0 &&
        strcmp(request->headers[0].value, "text/html") == 0 && !request->has_body;
}

static void notify_response_body(builder *out) {
    message(out, "check-response-body");
    arg_bin(out, "response_body", (text)TEXT("x\0z"));
    arg_number(out, "response_body_len", SPOP_DATA_UINT32, 3U);
    end_message(out, 0U);
}

static int check_response_body(const notify_request *request) {
    return request->http_metadata.is_response && request->http_metadata.is_response_body &&
        request->has_body && request->body_len == 3U &&
        memcmp(request->body, "x\0z", 3U) == 0 &&
        request->http_metadata.advertised_body_len == 3U;
}

static void notify_no_arguments(builder *out) {
    message(out, "check-request");
    end_message(out, 0U);
}

static int check_no_arguments(const notify_request *request) {
    return request->has_notify && request->header_count == 0U && !request->has_body &&
        !request->has_method && !request->http_metadata.is_response;
}

static void notify_unknown_message(builder *out) {
    message(out, "check-other");
    end_message(out, 0U);
}
static void notify_trailing_byte(builder *out) {
    notify_no_arguments(out);
    put_byte(out, 0U);
}
static void notify_missing_argument(builder *out) {
    message(out, "check-request");
    arg_text(out, "method", "GET");
    end_message(out, 1U);
}
static void notify_duplicate_argument(builder *out) {
    message(out, "check-request");
    arg_text(out, "method", "GET");
    arg_text(out, "method", "GET");
    end_message(out, 0U);
}
static void notify_request_response_status(builder *out) {
    message(out, "check-request");
    arg_number(out, "response_status", SPOP_DATA_UINT32, 200U);
    end_message(out, 0U);
}
static void notify_request_response_header(builder *out) {
    message(out, "check-request");
    arg_text(out, "response_header_server", "x");
    end_message(out, 0U);
}
static void notify_port_at_limit(builder *out) {
    message(out, "check-request");
    arg_number(out, "client_port", SPOP_DATA_UINT32, 65535U);
    end_message(out, 0U);
}
static void notify_client_port_over_limit(builder *out) {
    message(out, "check-request");
    arg_number(out, "client_port", SPOP_DATA_UINT32, 65536U);
    end_message(out, 0U);
}
static void notify_server_port_over_limit(builder *out) {
    message(out, "check-request");
    arg_number(out, "server_port", SPOP_DATA_UINT32, 65536U);
    end_message(out, 0U);
}
static void notify_client_ip_as_string(builder *out) {
    message(out, "check-request");
    arg_text(out, "client_ip", "192.0.2.10");
    end_message(out, 0U);
}
static void notify_server_ip_truncated(builder *out) {
    message(out, "check-request");
    arg_raw(out, "server_ip", SPOP_DATA_IPV6, server_ipv6, sizeof(server_ipv6) - 1U);
    end_message(out, 0U);
}

#define NOTIFY_SINGLE_STRING(function, key, value) \
    static void function(builder *out) { \
        message(out, "check-request"); \
        arg_str(out, (key), (text)value); \
        end_message(out, 0U); \
    }

NOTIFY_SINGLE_STRING(notify_request_id_empty, "request_id", TEXT(""))
NOTIFY_SINGLE_STRING(notify_request_id_nul, "request_id", TEXT("a\0b"))
NOTIFY_SINGLE_STRING(notify_request_id_control, "request_id", TEXT("a\tb"))
NOTIFY_SINGLE_STRING(notify_request_id_leading_space, "request_id", TEXT(" a"))
NOTIFY_SINGLE_STRING(notify_request_id_non_ascii, "request_id", TEXT("a\xc3\xa4"))
NOTIFY_SINGLE_STRING(notify_request_id_at_limit, "request_id",
    FILLED(MSCONNECTOR_MAX_TRANSACTION_ID_LENGTH - 1U))
NOTIFY_SINGLE_STRING(notify_request_id_over_limit, "request_id",
    FILLED(MSCONNECTOR_MAX_TRANSACTION_ID_LENGTH))
NOTIFY_SINGLE_STRING(notify_path_at_limit, "path", FILLED(MSCONNECTOR_MAX_PATH_LENGTH))
NOTIFY_SINGLE_STRING(notify_path_over_limit, "path", FILLED(MSCONNECTOR_MAX_PATH_LENGTH + 1U))
NOTIFY_SINGLE_STRING(notify_uri_embedded_nul, "uri", TEXT("/a\0b"))
NOTIFY_SINGLE_STRING(notify_http_version_unknown, "http_version", TEXT("1.2"))
NOTIFY_SINGLE_STRING(notify_body_len_as_string, "body_len", TEXT("3"))
NOTIFY_SINGLE_STRING(notify_unknown_argument, "x-extension", TEXT("ignored"))

static void notify_request_id_null(builder *out) {
    message(out, "check-request");
    arg_raw(out, "request_id", 0U, NULL, 0U);
    end_message(out, 0U);
}
static void notify_uri_as_binary(builder *out) {
    message(out, "check-request");
    arg_bin(out, "uri", (text)TEXT("/a"));
    end_message(out, 0U);
}
static void notify_http_version_as_binary(builder *out) {
    message(out, "check-request");
    arg_bin(out, "http_version", (text)TEXT("1.1"));
    end_message(out, 0U);
}

static const header_pair one_header[] = {{"Host", "a"}};
static const header_pair header_name_space[] = {{"Ho st", "a"}};
static const header_pair header_value_cr[] = {{"Host", "a\rb"}};
static header_pair many_headers[MSCONNECTOR_MAX_HEADER_COUNT + 1U];

#define NOTIFY_HEADERS_BIN(function, table, count, terminated, trailing) \
    static void function(builder *out) { \
        message(out, "check-request"); \
        arg_bin(out, "headers_bin", headers_blob((table), (count), (terminated), (trailing))); \
        end_message(out, 0U); \
    }

NOTIFY_HEADERS_BIN(notify_headers_bin_unterminated, one_header, 1U, 0, 0U)
NOTIFY_HEADERS_BIN(notify_headers_bin_after_terminator, one_header, 1U, 1, 1U)
NOTIFY_HEADERS_BIN(notify_headers_bin_name_space, header_name_space, 1U, 1, 0U)
NOTIFY_HEADERS_BIN(notify_headers_bin_value_cr, header_value_cr, 1U, 1, 0U)
NOTIFY_HEADERS_BIN(notify_headers_bin_at_limit, many_headers, MSCONNECTOR_MAX_HEADER_COUNT, 1, 0U)
NOTIFY_HEADERS_BIN(notify_headers_bin_over_limit, many_headers,
    MSCONNECTOR_MAX_HEADER_COUNT + 1U, 1, 0U)

static int check_header_limit(const notify_request *request) {
    return request->has_headers_bin && request->header_count == MSCONNECTOR_MAX_HEADER_COUNT;
}

NOTIFY_SINGLE_STRING(notify_headers_text, "headers", TEXT("Host: a\r\nX-B: \t c\r\n\r\n"))
NOTIFY_SINGLE_STRING(notify_headers_text_after_blank, "headers", TEXT("Host: a\r\n\r\nX: y"))
NOTIFY_SINGLE_STRING(notify_headers_text_unterminated, "headers", TEXT("Host: a\r\n"))
NOTIFY_SINGLE_STRING(notify_headers_text_no_colon, "headers", TEXT("Host a\r\n\r\n"))

static int check_headers_text(const notify_request *request) {
    return request->has_headers_text && !request->has_headers_bin &&
        request->header_count == 2U && strcmp(request->headers[0].name, "Host") == 0 &&
        strcmp(request->headers[0].value, "a") == 0 &&
        strcmp(request->headers[1].name, "X-B") == 0 &&
        strcmp(request->headers[1].value, "c") == 0;
}

static void notify_headers_both_equal(builder *out) {
    message(out, "check-request");
    arg_bin(out, "headers_bin", headers_blob(one_header, 1U, 1, 0U));
    arg_text(out, "headers", "host: a\r\n\r\n");
    end_message(out, 0U);
}

static int check_headers_both(const notify_request *request) {
    return request->has_headers_text && request->has_headers_bin &&
        request->header_count == 1U && strcmp(request->headers[0].value, "a") == 0;
}

static void notify_headers_both_differ(builder *out) {
    message(out, "check-request");
    arg_bin(out, "headers_bin", headers_blob(one_header, 1U, 1, 0U));
    arg_text(out, "headers", "Host: b\r\n\r\n");
    end_message(out, 0U);
}
static void notify_body_len_int32_max(builder *out) {
    message(out, "check-request");
    arg_number(out, "body_len", TEST_TYPE_INT32, INT32_MAX);
    end_message(out, 0U);
}

static int check_body_len_int32_max(const notify_request *request) {
    return request->has_body_len_arg &&
        request->http_metadata.advertised_body_len == (unsigned int)INT32_MAX;
}

static void notify_body_len_int32_over(builder *out) {
    message(out, "check-request");
    arg_number(out, "body_len", TEST_TYPE_INT32, (uint64_t)INT32_MAX + 1U);
    end_message(out, 0U);
}
static void notify_body_len_uint_over(builder *out) {
    message(out, "check-request");
    arg_number(out, "body_len", SPOP_DATA_UINT32, (uint64_t)UINT_MAX + 1U);
    end_message(out, 0U);
}
static void notify_body_as_number(builder *out) {
    message(out, "check-request");
    arg_number(out, "body", SPOP_DATA_UINT32, 3U);
    end_message(out, 0U);
}
static void notify_unknown_argument_type(builder *out) {
    message(out, "check-request");
    arg_raw(out, "x-extension", 10U, NULL, 0U);
    end_message(out, 0U);
}

static int check_accepted(const notify_request *request) {
    return request->has_notify;
}

typedef struct notify_case {
    const char *name;
    void (*build)(builder *out);
    int accepted;
    int (*check)(const notify_request *request);
} notify_case;

static const notify_case notify_cases[] = {
    {"notify-request-complete", notify_request_complete, 1, check_request_complete},
    {"notify-response-complete", notify_response_complete, 1, check_response_complete},
    {"notify-response-body", notify_response_body, 1, check_response_body},
    {"notify-no-arguments", notify_no_arguments, 1, check_no_arguments},
    {"notify-unknown-message", notify_unknown_message, 0, NULL},
    {"notify-trailing-byte", notify_trailing_byte, 0, NULL},
    {"notify-missing-argument", notify_missing_argument, 0, NULL},
    {"notify-duplicate-argument", notify_duplicate_argument, 0, NULL},
    {"notify-request-with-response-status", notify_request_response_status, 0, NULL},
    {"notify-request-with-response-header", notify_request_response_header, 0, NULL},
    {"notify-port-at-limit", notify_port_at_limit, 1, check_accepted},
    {"notify-client-port-over-limit", notify_client_port_over_limit, 0, NULL},
    {"notify-server-port-over-limit", notify_server_port_over_limit, 0, NULL},
    {"notify-client-ip-as-string", notify_client_ip_as_string, 0, NULL},
    {"notify-server-ip-truncated", notify_server_ip_truncated, 0, NULL},
    {"notify-request-id-empty", notify_request_id_empty, 0, NULL},
    {"notify-request-id-nul", notify_request_id_nul, 0, NULL},
    {"notify-request-id-control", notify_request_id_control, 0, NULL},
    {"notify-request-id-leading-space", notify_request_id_leading_space, 0, NULL},
    {"notify-request-id-non-ascii", notify_request_id_non_ascii, 0, NULL},
    {"notify-request-id-null", notify_request_id_null, 0, NULL},
    {"notify-request-id-at-limit", notify_request_id_at_limit, 1, check_accepted},
    {"notify-request-id-over-limit", notify_request_id_over_limit, 0, NULL},
    {"notify-path-at-limit", notify_path_at_limit, 1, check_accepted},
    {"notify-path-over-limit", notify_path_over_limit, 0, NULL},
    {"notify-uri-embedded-nul", notify_uri_embedded_nul, 0, NULL},
    {"notify-uri-as-binary", notify_uri_as_binary, 0, NULL},
    {"notify-http-version-unknown", notify_http_version_unknown, 0, NULL},
    {"notify-http-version-as-binary", notify_http_version_as_binary, 0, NULL},
    {"notify-headers-bin-unterminated", notify_headers_bin_unterminated, 0, NULL},
    {"notify-headers-bin-after-terminator", notify_headers_bin_after_terminator, 0, NULL},
    {"notify-headers-bin-name-space", notify_headers_bin_name_space, 0, NULL},
    {"notify-headers-bin-value-cr", notify_headers_bin_value_cr, 0, NULL},
    {"notify-headers-bin-at-limit", notify_headers_bin_at_limit, 1, check_header_limit},
    {"notify-headers-bin-over-limit", notify_headers_bin_over_limit, 0, NULL},
    {"notify-headers-text", notify_headers_text, 1, check_headers_text},
    {"notify-headers-text-after-blank-line", notify_headers_text_after_blank, 0, NULL},
    {"notify-headers-text-unterminated", notify_headers_text_unterminated, 0, NULL},
    {"notify-headers-text-no-colon", notify_headers_text_no_colon, 0, NULL},
    {"notify-headers-both-equal", notify_headers_both_equal, 1, check_headers_both},
    {"notify-headers-both-differ", notify_headers_both_differ, 0, NULL},
    {"notify-body-len-as-string", notify_body_len_as_string, 0, NULL},
    {"notify-body-len-int32-max", notify_body_len_int32_max, 1, check_body_len_int32_max},
    {"notify-body-len-int32-over", notify_body_len_int32_over, 0, NULL},
    {"notify-body-len-uint-over", notify_body_len_uint_over, 0, NULL},
    {"notify-body-as-number", notify_body_as_number, 0, NULL},
    {"notify-unknown-argument-skipped", notify_unknown_argument, 1, check_accepted},
    {"notify-unknown-argument-type", notify_unknown_argument_type, 0, NULL},
};

static int notify_request_is_clear(const notify_request *request) {
    return request->headers == NULL && request->header_count == 0U &&
        request->body == NULL && request->body_len == 0U;
}

static int run_notify_case(const notify_case *test) {
    notify_request request;
    unsigned char *copy;
    int result;
    int ok;

    test->build(&scratch);
    if (scratch.overflow) {
        (void)fprintf(stderr, "case %s: payload builder overflow\n", test->name);
        return 0;
    }
    copy = exact_copy(&scratch);
    result = parse_notify_payload(copy, scratch.size, &request);
    if (result == 0) {
        ok = test->accepted && test->check != NULL && test->check(&request);
    } else {
        ok = !test->accepted && notify_request_is_clear(&request);
    }
    if (!ok) {
        (void)fprintf(stderr, "case %s: result=%d (expected %s)\n", test->name,
            result, test->accepted ? "accepted" : "rejected");
    }
    free_notify_request(&request);
    free(copy);
    return ok;
}

static int run_notify_null_cases(void) {
    static const size_t lengths[] = {0U, 1U};
    notify_request request;
    int ok = 1;

    for (size_t index = 0U; index < sizeof(lengths) / sizeof(lengths[0]); ++index) {
        const int rejected = parse_notify_payload(NULL, lengths[index], &request) != 0;
        const int clear = notify_request_is_clear(&request);

        free_notify_request(&request);
        ok = ok && rejected && clear;
    }
    if (!ok) {
        (void)fprintf(stderr, "case notify-null-payload failed\n");
    }
    return ok;
}

int main(int argc, char **argv) {
    const size_t varint_count = sizeof(varint_cases) / sizeof(varint_cases[0]);
    const size_t hello_count = sizeof(hello_cases) / sizeof(hello_cases[0]);
    const size_t notify_count = sizeof(notify_cases) / sizeof(notify_cases[0]);
    const size_t total = varint_count + hello_count + notify_count + 2U;
    size_t failed = 0U;

    (void)argc;
    (void)argv;
    for (size_t index = 0U; index < sizeof(many_headers) / sizeof(many_headers[0]); ++index) {
        many_headers[index].name = "X-A";
        many_headers[index].value = "1";
    }
    for (size_t index = 0U; index < varint_count; ++index) {
        failed += run_varint_case(&varint_cases[index]) ? 0U : 1U;
    }
    failed += run_varint_round_trip() ? 0U : 1U;
    for (size_t index = 0U; index < hello_count; ++index) {
        failed += run_hello_case(&hello_cases[index]) ? 0U : 1U;
    }
    for (size_t index = 0U; index < notify_count; ++index) {
        failed += run_notify_case(&notify_cases[index]) ? 0U : 1U;
    }
    failed += run_notify_null_cases() ? 0U : 1U;
    (void)printf("haproxy spop payload decoders: %zu cases, %zu failed\n", total, failed);
    return failed == 0U ? 0 : 1;
}
