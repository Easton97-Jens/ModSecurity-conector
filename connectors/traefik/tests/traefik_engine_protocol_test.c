/* SPDX-License-Identifier: Apache-2.0 */
/*
 * Unit test for the Traefik native engine protocol decoders (review item
 * B10). It includes connectors/traefik/src/traefik_engine_service.c with its
 * main() renamed, so the static decoders run exactly as
 * traefik_engine_process_frame() runs them:
 *
 *   traefik_engine_receive_frame          12-byte frame header and payload
 *   traefik_engine_parse_begin            BEGIN payload
 *   traefik_engine_parse_response_headers RESPONSE_HEADERS payload
 *   traefik_engine_parse_outcome          OUTCOME payload
 *
 * Each case states whether the decoder accepts it. Accepted cases check the
 * mapped values; rejected cases check that no decoded state is left behind.
 * Every payload is passed in an exactly sized heap copy, so the sanitizer
 * build reports any read past its end.
 */
#define main traefik_engine_service_main_unused
#include "../src/traefik_engine_service.c"
#undef main

#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>

#define TEST_BUFFER_SIZE (TRAEFIK_ENGINE_PROTOCOL_MAX_FRAME_PAYLOAD + 64U)
#define TEST_MANY_HEADERS (TRAEFIK_ENGINE_PROTOCOL_MAX_HEADERS + 1U)

/* Wire text: `size` bytes of `bytes`, or `size` copies of 'a' without bytes. */
typedef struct text {
    const char *bytes;
    size_t size;
} text;

#define TEXT(literal) {(literal), sizeof(literal) - 1U}
#define FILLED(count) {NULL, (count)}

typedef struct header_pair {
    text name;
    text value;
} header_pair;

typedef struct builder {
    unsigned char data[TEST_BUFFER_SIZE];
    size_t size;
    int overflow;
} builder;

typedef struct begin_fields {
    text method;
    text uri;
    text http_version;
    text hostname;
    text client_address;
    uint16_t client_port;
    text server_address;
    uint16_t server_port;
    text host_request_id;
    const header_pair *headers;
    size_t header_entries;
    uint16_t header_count;
    size_t trailing;
    size_t truncate;
} begin_fields;

typedef struct response_fields {
    uint16_t status;
    text http_version;
    const header_pair *headers;
    size_t header_entries;
    uint16_t header_count;
    size_t trailing;
    size_t truncate;
} response_fields;

typedef struct begin_case {
    const char *name;
    void (*mutate)(begin_fields *fields); /* NULL: defaults unchanged */
    int accepted;
} begin_case;

typedef struct response_case {
    const char *name;
    void (*mutate)(response_fields *fields); /* NULL: defaults unchanged */
    int accepted;
} response_case;

static builder scratch;
static header_pair many_headers[TEST_MANY_HEADERS];

static const header_pair request_headers[] = {
    {TEXT("Host"), TEXT("example.test")},
    {TEXT("X-Empty"), TEXT("")},
    {TEXT("X-Tab"), TEXT("a\tb")},
};

static const header_pair response_headers[] = {
    {TEXT("Content-Type"), TEXT("text/html")},
    {TEXT("Set-Cookie"), TEXT("a=b; Path=/")},
};

static void put_bytes(builder *out, const void *bytes, size_t size) {
    if (out->overflow || size > sizeof(out->data) - out->size) {
        out->overflow = 1;
        return;
    }
    memcpy(out->data + out->size, bytes, size);
    out->size += size;
}

static void put_u16(builder *out, uint16_t value) {
    const unsigned char bytes[2] = {
        (unsigned char)(value >> 8), (unsigned char)(value & 0xffU)
    };

    put_bytes(out, bytes, sizeof(bytes));
}

static void put_text(builder *out, text value) {
    if (value.size > UINT16_MAX) {
        out->overflow = 1;
        return;
    }
    put_u16(out, (uint16_t)value.size);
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

static void put_headers(builder *out, const header_pair *headers,
    size_t entries) {
    for (size_t index = 0U; index < entries; ++index) {
        put_text(out, headers[index].name);
        put_text(out, headers[index].value);
    }
}

static void finish_payload(builder *out, size_t trailing, size_t truncate) {
    for (size_t index = 0U; index < trailing; ++index) {
        put_bytes(out, "", 1U);
    }
    if (truncate > out->size) {
        out->overflow = 1;
        return;
    }
    out->size -= truncate;
}

/* Exactly sized heap copy; a zero-length payload still gets a valid pointer. */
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

static int text_equals(const char *actual, text expected) {
    if (actual == NULL || expected.bytes == NULL) {
        return 0;
    }
    return strlen(actual) == expected.size &&
        memcmp(actual, expected.bytes, expected.size) == 0;
}

static int headers_match(const msconnector_header *headers, size_t count,
    const header_pair *expected, size_t expected_count) {
    if (count != expected_count || (count > 0U && headers == NULL)) {
        return 0;
    }
    for (size_t index = 0U; index < count; ++index) {
        if (headers[index].name_size != expected[index].name.size ||
            headers[index].value_size != expected[index].value.size ||
            (expected[index].name.bytes != NULL &&
                !text_equals(headers[index].name, expected[index].name)) ||
            (expected[index].value.bytes != NULL &&
                !text_equals(headers[index].value, expected[index].value))) {
            return 0;
        }
    }
    return 1;
}

static begin_fields begin_defaults(void) {
    begin_fields fields = {
        .method = TEXT("POST"),
        .uri = TEXT("/a?b=1"),
        .http_version = TEXT("HTTP/1.1"),
        .hostname = TEXT("example.test"),
        .client_address = TEXT("192.0.2.10"),
        .client_port = 40000U,
        .server_address = TEXT("198.51.100.5"),
        .server_port = 8080U,
        .host_request_id = TEXT("req-1"),
        .headers = request_headers,
        .header_entries = sizeof(request_headers) / sizeof(request_headers[0]),
        .header_count = (uint16_t)(sizeof(request_headers) / sizeof(request_headers[0])),
        .trailing = 0U,
        .truncate = 0U,
    };

    return fields;
}

static void build_begin(builder *out, const begin_fields *fields) {
    memset(out, 0, sizeof(*out));
    put_text(out, fields->method);
    put_text(out, fields->uri);
    put_text(out, fields->http_version);
    put_text(out, fields->hostname);
    put_text(out, fields->client_address);
    put_u16(out, fields->client_port);
    put_text(out, fields->server_address);
    put_u16(out, fields->server_port);
    put_text(out, fields->host_request_id);
    put_u16(out, fields->header_count);
    put_headers(out, fields->headers, fields->header_entries);
    finish_payload(out, fields->trailing, fields->truncate);
}

static void begin_optional_empty(begin_fields *fields) {
    fields->hostname = (text)TEXT("");
    fields->client_address = (text)TEXT("");
    fields->server_address = (text)TEXT("");
    fields->host_request_id = (text)TEXT("");
    fields->header_entries = 0U;
    fields->header_count = 0U;
}
static void begin_method_empty(begin_fields *fields) { fields->method = (text)TEXT(""); }
static void begin_uri_empty(begin_fields *fields) { fields->uri = (text)TEXT(""); }
static void begin_version_empty(begin_fields *fields) { fields->http_version = (text)TEXT(""); }
static void begin_method_at_limit(begin_fields *fields) {
    fields->method = (text)FILLED(TRAEFIK_ENGINE_PROTOCOL_MAX_METHOD);
}
static void begin_method_over_limit(begin_fields *fields) {
    fields->method = (text)FILLED(TRAEFIK_ENGINE_PROTOCOL_MAX_METHOD + 1U);
}
static void begin_uri_at_limit(begin_fields *fields) {
    fields->uri = (text)FILLED(TRAEFIK_ENGINE_PROTOCOL_MAX_URI);
}
static void begin_uri_over_limit(begin_fields *fields) {
    fields->uri = (text)FILLED(TRAEFIK_ENGINE_PROTOCOL_MAX_URI + 1U);
}
static void begin_version_over_limit(begin_fields *fields) {
    fields->http_version = (text)FILLED(TRAEFIK_ENGINE_PROTOCOL_MAX_HTTP_VERSION + 1U);
}
static void begin_hostname_over_limit(begin_fields *fields) {
    fields->hostname = (text)FILLED(TRAEFIK_ENGINE_PROTOCOL_MAX_HOSTNAME + 1U);
}
static void begin_address_over_limit(begin_fields *fields) {
    fields->client_address = (text)FILLED(TRAEFIK_ENGINE_PROTOCOL_MAX_ADDRESS + 1U);
}
static void begin_request_id_over_limit(begin_fields *fields) {
    fields->host_request_id = (text)FILLED(TRAEFIK_ENGINE_PROTOCOL_MAX_HOST_REQUEST_ID + 1U);
}
static void begin_uri_embedded_nul(begin_fields *fields) { fields->uri = (text)TEXT("/a\0b"); }
static void begin_headers_at_limit(begin_fields *fields) {
    fields->headers = many_headers;
    fields->header_entries = TRAEFIK_ENGINE_PROTOCOL_MAX_HEADERS;
    fields->header_count = (uint16_t)TRAEFIK_ENGINE_PROTOCOL_MAX_HEADERS;
}
static void begin_headers_over_limit(begin_fields *fields) {
    fields->headers = many_headers;
    fields->header_entries = TEST_MANY_HEADERS;
    fields->header_count = (uint16_t)TEST_MANY_HEADERS;
}
static void begin_headers_missing_entry(begin_fields *fields) {
    fields->header_count = (uint16_t)(fields->header_entries + 1U);
}
static void begin_headers_extra_entry(begin_fields *fields) {
    fields->header_count = (uint16_t)(fields->header_entries - 1U);
}

static const header_pair header_name_empty[] = {{TEXT(""), TEXT("v")}};
static const header_pair header_name_space[] = {{TEXT("X A"), TEXT("v")}};
static const header_pair header_name_colon[] = {{TEXT("X:A"), TEXT("v")}};
static const header_pair header_name_over_limit[] = {
    {FILLED(TRAEFIK_ENGINE_PROTOCOL_MAX_HEADER_NAME + 1U), TEXT("v")}
};
static const header_pair header_value_cr[] = {{TEXT("X-A"), TEXT("a\rb")}};
static const header_pair header_value_lf[] = {{TEXT("X-A"), TEXT("a\nb")}};
static const header_pair header_value_del[] = {{TEXT("X-A"), TEXT("a\x7f")}};
static const header_pair header_value_nul[] = {{TEXT("X-A"), TEXT("a\0b")}};
static const header_pair header_value_at_limit[] = {
    {TEXT("X-A"), FILLED(TRAEFIK_ENGINE_PROTOCOL_MAX_HEADER_VALUE)}
};
static const header_pair header_value_over_limit[] = {
    {TEXT("X-A"), FILLED(TRAEFIK_ENGINE_PROTOCOL_MAX_HEADER_VALUE + 1U)}
};

#define BEGIN_SINGLE_HEADER(function, table) \
    static void function(begin_fields *fields) { \
        fields->headers = (table); \
        fields->header_entries = 1U; \
        fields->header_count = 1U; \
    }

BEGIN_SINGLE_HEADER(begin_header_name_empty, header_name_empty)
BEGIN_SINGLE_HEADER(begin_header_name_space, header_name_space)
BEGIN_SINGLE_HEADER(begin_header_name_colon, header_name_colon)
BEGIN_SINGLE_HEADER(begin_header_name_over_limit, header_name_over_limit)
BEGIN_SINGLE_HEADER(begin_header_value_cr, header_value_cr)
BEGIN_SINGLE_HEADER(begin_header_value_lf, header_value_lf)
BEGIN_SINGLE_HEADER(begin_header_value_del, header_value_del)
BEGIN_SINGLE_HEADER(begin_header_value_nul, header_value_nul)
BEGIN_SINGLE_HEADER(begin_header_value_at_limit, header_value_at_limit)
BEGIN_SINGLE_HEADER(begin_header_value_over_limit, header_value_over_limit)

static void begin_trailing_byte(begin_fields *fields) { fields->trailing = 1U; }
static void begin_truncated(begin_fields *fields) { fields->truncate = 1U; }

static const begin_case begin_cases[] = {
    {"begin-complete", NULL, 1},
    {"begin-optional-fields-empty", begin_optional_empty, 1},
    {"begin-method-empty", begin_method_empty, 0},
    {"begin-uri-empty", begin_uri_empty, 0},
    {"begin-version-empty", begin_version_empty, 0},
    {"begin-method-at-limit", begin_method_at_limit, 1},
    {"begin-method-over-limit", begin_method_over_limit, 0},
    {"begin-uri-at-limit", begin_uri_at_limit, 1},
    {"begin-uri-over-limit", begin_uri_over_limit, 0},
    {"begin-version-over-limit", begin_version_over_limit, 0},
    {"begin-hostname-over-limit", begin_hostname_over_limit, 0},
    {"begin-address-over-limit", begin_address_over_limit, 0},
    {"begin-host-request-id-over-limit", begin_request_id_over_limit, 0},
    {"begin-uri-embedded-nul", begin_uri_embedded_nul, 0},
    {"begin-headers-at-limit", begin_headers_at_limit, 1},
    {"begin-headers-over-limit", begin_headers_over_limit, 0},
    {"begin-headers-count-exceeds-entries", begin_headers_missing_entry, 0},
    {"begin-headers-entries-exceed-count", begin_headers_extra_entry, 0},
    {"begin-header-name-empty", begin_header_name_empty, 0},
    {"begin-header-name-space", begin_header_name_space, 0},
    {"begin-header-name-colon", begin_header_name_colon, 0},
    {"begin-header-name-over-limit", begin_header_name_over_limit, 0},
    {"begin-header-value-cr", begin_header_value_cr, 0},
    {"begin-header-value-lf", begin_header_value_lf, 0},
    {"begin-header-value-del", begin_header_value_del, 0},
    {"begin-header-value-nul", begin_header_value_nul, 0},
    {"begin-header-value-at-limit", begin_header_value_at_limit, 1},
    {"begin-header-value-over-limit", begin_header_value_over_limit, 0},
    {"begin-trailing-byte", begin_trailing_byte, 0},
    {"begin-truncated", begin_truncated, 0},
};

static int request_input_is_clear(const traefik_engine_request_input *input) {
    return input->method == NULL && input->uri == NULL &&
        input->http_version == NULL && input->hostname == NULL &&
        input->client_address == NULL && input->server_address == NULL &&
        input->host_request_id == NULL && input->headers.items == NULL &&
        input->headers.names == NULL && input->headers.values == NULL &&
        input->headers.count == 0U && input->request.method == NULL &&
        input->request.headers == NULL && input->request.header_count == 0U;
}

static int request_input_matches(const traefik_engine_request_input *input,
    const begin_fields *fields) {
    const msconnector_request *request = &input->request;

    return request->method == input->method && request->uri == input->uri &&
        request->http_version == input->http_version &&
        request->hostname == input->hostname &&
        request->client.address == input->client_address &&
        request->server.address == input->server_address &&
        (fields->method.bytes == NULL ||
            text_equals(request->method, fields->method)) &&
        (fields->uri.bytes == NULL || text_equals(request->uri, fields->uri)) &&
        text_equals(request->http_version, fields->http_version) &&
        text_equals(request->hostname, fields->hostname) &&
        text_equals(request->client.address, fields->client_address) &&
        request->client.port == (int)fields->client_port &&
        text_equals(request->server.address, fields->server_address) &&
        request->server.port == (int)fields->server_port &&
        text_equals(input->host_request_id, fields->host_request_id) &&
        headers_match(request->headers, request->header_count,
            fields->headers, fields->header_entries) &&
        request->body.data == NULL && request->body.size == 0U;
}

static int run_begin_case(const begin_case *test) {
    begin_fields fields = begin_defaults();
    traefik_engine_request_input input;
    unsigned char *payload;
    int accepted;
    int ok;

    if (test->mutate != NULL) {
        test->mutate(&fields);
    }
    build_begin(&scratch, &fields);
    if (scratch.overflow) {
        (void)fprintf(stderr, "case %s: payload builder overflow\n", test->name);
        return 0;
    }
    payload = exact_copy(&scratch);
    memset(&input, 0x5a, sizeof(input));
    accepted = traefik_engine_parse_begin(payload, scratch.size, &input);
    ok = accepted == test->accepted &&
        (accepted ? request_input_matches(&input, &fields)
                  : request_input_is_clear(&input));
    if (!ok) {
        (void)fprintf(stderr, "case %s: accepted=%d (expected %d)\n",
            test->name, accepted, test->accepted);
    }
    traefik_engine_request_input_free(&input);
    free(payload);
    return ok;
}

static response_fields response_defaults(void) {
    response_fields fields = {
        .status = 200U,
        .http_version = TEXT("HTTP/1.1"),
        .headers = response_headers,
        .header_entries = sizeof(response_headers) / sizeof(response_headers[0]),
        .header_count = (uint16_t)(sizeof(response_headers) / sizeof(response_headers[0])),
        .trailing = 0U,
        .truncate = 0U,
    };

    return fields;
}

static void build_response(builder *out, const response_fields *fields) {
    memset(out, 0, sizeof(*out));
    put_u16(out, fields->status);
    put_text(out, fields->http_version);
    put_u16(out, fields->header_count);
    put_headers(out, fields->headers, fields->header_entries);
    finish_payload(out, fields->trailing, fields->truncate);
}

static void response_no_headers(response_fields *fields) {
    fields->header_entries = 0U;
    fields->header_count = 0U;
}
static void response_status_99(response_fields *fields) { fields->status = 99U; }
static void response_status_100(response_fields *fields) { fields->status = 100U; }
static void response_status_999(response_fields *fields) { fields->status = 999U; }
static void response_status_1000(response_fields *fields) { fields->status = 1000U; }
static void response_version_empty(response_fields *fields) {
    fields->http_version = (text)TEXT("");
}
static void response_version_over_limit(response_fields *fields) {
    fields->http_version = (text)FILLED(TRAEFIK_ENGINE_PROTOCOL_MAX_HTTP_VERSION + 1U);
}
static void response_headers_over_limit(response_fields *fields) {
    fields->headers = many_headers;
    fields->header_entries = TEST_MANY_HEADERS;
    fields->header_count = (uint16_t)TEST_MANY_HEADERS;
}
static void response_header_name_space(response_fields *fields) {
    fields->headers = header_name_space;
    fields->header_entries = 1U;
    fields->header_count = 1U;
}
static void response_header_value_lf(response_fields *fields) {
    fields->headers = header_value_lf;
    fields->header_entries = 1U;
    fields->header_count = 1U;
}
static void response_trailing_byte(response_fields *fields) { fields->trailing = 1U; }
static void response_truncated(response_fields *fields) { fields->truncate = 1U; }

static const response_case response_cases[] = {
    {"response-complete", NULL, 1},
    {"response-no-headers", response_no_headers, 1},
    {"response-status-99", response_status_99, 0},
    {"response-status-100", response_status_100, 1},
    {"response-status-999", response_status_999, 1},
    {"response-status-1000", response_status_1000, 0},
    {"response-version-empty", response_version_empty, 0},
    {"response-version-over-limit", response_version_over_limit, 0},
    {"response-headers-over-limit", response_headers_over_limit, 0},
    {"response-header-name-space", response_header_name_space, 0},
    {"response-header-value-lf", response_header_value_lf, 0},
    {"response-trailing-byte", response_trailing_byte, 0},
    {"response-truncated", response_truncated, 0},
};

static int run_response_case(const response_case *test) {
    response_fields fields = response_defaults();
    traefik_engine_response_input input;
    unsigned char *payload;
    int accepted;
    int ok;

    if (test->mutate != NULL) {
        test->mutate(&fields);
    }
    build_response(&scratch, &fields);
    if (scratch.overflow) {
        (void)fprintf(stderr, "case %s: payload builder overflow\n", test->name);
        return 0;
    }
    payload = exact_copy(&scratch);
    memset(&input, 0x5a, sizeof(input));
    accepted = traefik_engine_parse_response_headers(payload, scratch.size, &input);
    if (accepted) {
        ok = test->accepted && input.response.status == (int)fields.status &&
            input.response.http_version == input.http_version &&
            text_equals(input.response.http_version, fields.http_version) &&
            headers_match(input.response.headers, input.response.header_count,
                fields.headers, fields.header_entries) &&
            input.response.body.data == NULL && input.response.body.size == 0U;
    } else {
        ok = !test->accepted && input.http_version == NULL &&
            input.headers.items == NULL && input.headers.count == 0U &&
            input.response.headers == NULL;
    }
    if (!ok) {
        (void)fprintf(stderr, "case %s: accepted=%d (expected %d)\n",
            test->name, accepted, test->accepted);
    }
    traefik_engine_response_input_free(&input);
    free(payload);
    return ok;
}

/* Size and NULL guards that a payload builder cannot express. */
static int run_payload_guard_cases(void) {
    traefik_engine_request_input request;
    traefik_engine_response_input response;
    unsigned char *oversized = calloc(TRAEFIK_ENGINE_PROTOCOL_MAX_FRAME_PAYLOAD + 1U, 1U);
    int ok = oversized != NULL;

    if (ok) {
        ok = !traefik_engine_parse_begin(oversized,
                TRAEFIK_ENGINE_PROTOCOL_MAX_FRAME_PAYLOAD + 1U, &request) &&
            !traefik_engine_parse_response_headers(oversized,
                TRAEFIK_ENGINE_PROTOCOL_MAX_FRAME_PAYLOAD + 1U, &response);
    }
    ok = ok && !traefik_engine_parse_begin(NULL, 0U, &request) &&
        !traefik_engine_parse_begin(oversized, 0U, NULL) &&
        !traefik_engine_parse_response_headers(NULL, 0U, &response) &&
        !traefik_engine_parse_response_headers(oversized, 0U, NULL);
    free(oversized);
    if (!ok) {
        (void)fprintf(stderr, "case payload-guards failed\n");
    }
    return ok;
}

typedef struct outcome_case {
    const char *name;
    unsigned char payload[6];
    size_t size;
    int accepted;
    uint8_t action;
    uint8_t flags;
    uint16_t visible_status;
} outcome_case;

static const outcome_case outcome_cases[] = {
    {"outcome-deny-applied", {MSCONNECTOR_DECISION_KIND_DENY, 1U, 0x01U, 0x93U},
        4U, 1, MSCONNECTOR_DECISION_KIND_DENY, 1U, 403U},
    {"outcome-log-only-clear", {MSCONNECTOR_DECISION_KIND_LOG_ONLY, 0U, 0x00U, 0xc8U},
        4U, 1, MSCONNECTOR_DECISION_KIND_LOG_ONLY, 0U, 200U},
    {"outcome-highest-action", {MSCONNECTOR_DECISION_KIND_UNSUPPORTED, 0U, 0x01U, 0xf4U},
        4U, 1, MSCONNECTOR_DECISION_KIND_UNSUPPORTED, 0U, 500U},
    {"outcome-unknown-action", {MSCONNECTOR_DECISION_KIND_UNSUPPORTED + 1U, 0U, 0x01U, 0xf4U},
        4U, 0, 0U, 0U, 0U},
    {"outcome-unknown-flag", {MSCONNECTOR_DECISION_KIND_DENY, 2U, 0x01U, 0x93U},
        4U, 0, 0U, 0U, 0U},
    {"outcome-short", {MSCONNECTOR_DECISION_KIND_DENY, 1U, 0x01U},
        3U, 0, 0U, 0U, 0U},
    {"outcome-long", {MSCONNECTOR_DECISION_KIND_DENY, 1U, 0x01U, 0x93U, 0U},
        5U, 0, 0U, 0U, 0U},
};

static int run_outcome_case(const outcome_case *test) {
    traefik_engine_frame frame;
    uint8_t action = 0U;
    uint8_t flags = 0U;
    uint16_t visible_status = 0U;
    int accepted;
    int ok;

    memset(&frame, 0, sizeof(frame));
    frame.opcode = TRAEFIK_ENGINE_PROTOCOL_OUTCOME;
    frame.payload = malloc(test->size);
    if (frame.payload == NULL) {
        (void)fprintf(stderr, "allocation failed\n");
        exit(2);
    }
    memcpy(frame.payload, test->payload, test->size);
    frame.payload_size = test->size;
    accepted = traefik_engine_parse_outcome(&frame, &action, &flags, &visible_status);
    ok = accepted == test->accepted &&
        (!accepted || (action == test->action && flags == test->flags &&
            visible_status == test->visible_status));
    if (!ok) {
        (void)fprintf(stderr, "case %s: accepted=%d (expected %d)\n",
            test->name, accepted, test->accepted);
    }
    traefik_engine_frame_reset(&frame);
    return ok;
}

typedef enum frame_end {
    FRAME_KEEP_OPEN = 0,
    FRAME_CLOSE_WRITER
} frame_end;

typedef struct frame_case {
    const char *name;
    unsigned char bytes[20];
    size_t size;
    frame_end end;
    int result;
    int error;
    uint8_t opcode;
    size_t payload_size;
} frame_case;

#define FRAME_HEADER(version, opcode, flag6, flag7, length) \
    'M', 'S', 'E', '1', (version), (opcode), (flag6), (flag7), \
    (unsigned char)(((length) >> 24) & 0xffU), (unsigned char)(((length) >> 16) & 0xffU), \
    (unsigned char)(((length) >> 8) & 0xffU), (unsigned char)((length) & 0xffU)

static const frame_case frame_cases[] = {
    {"frame-with-payload", {FRAME_HEADER(1U, TRAEFIK_ENGINE_PROTOCOL_BEGIN, 0U, 0U, 3U), 'a', 'b', 'c'},
        15U, FRAME_KEEP_OPEN, 1, 0, TRAEFIK_ENGINE_PROTOCOL_BEGIN, 3U},
    {"frame-empty-payload", {FRAME_HEADER(1U, TRAEFIK_ENGINE_PROTOCOL_FINISH, 0U, 0U, 0U)},
        12U, FRAME_KEEP_OPEN, 1, 0, TRAEFIK_ENGINE_PROTOCOL_FINISH, 0U},
    {"frame-bad-magic", {'M', 'S', 'E', '2', 1U, TRAEFIK_ENGINE_PROTOCOL_FINISH, 0U, 0U, 0U, 0U, 0U, 0U},
        12U, FRAME_KEEP_OPEN, -1, EPROTO, 0U, 0U},
    {"frame-bad-version", {FRAME_HEADER(2U, TRAEFIK_ENGINE_PROTOCOL_FINISH, 0U, 0U, 0U)},
        12U, FRAME_KEEP_OPEN, -1, EPROTO, 0U, 0U},
    {"frame-reserved-flag-6", {FRAME_HEADER(1U, TRAEFIK_ENGINE_PROTOCOL_FINISH, 1U, 0U, 0U)},
        12U, FRAME_KEEP_OPEN, -1, EPROTO, 0U, 0U},
    {"frame-reserved-flag-7", {FRAME_HEADER(1U, TRAEFIK_ENGINE_PROTOCOL_FINISH, 0U, 0x80U, 0U)},
        12U, FRAME_KEEP_OPEN, -1, EPROTO, 0U, 0U},
    {"frame-payload-over-limit",
        {FRAME_HEADER(1U, TRAEFIK_ENGINE_PROTOCOL_BEGIN, 0U, 0U,
            TRAEFIK_ENGINE_PROTOCOL_MAX_FRAME_PAYLOAD + 1U)},
        12U, FRAME_KEEP_OPEN, -1, EPROTO, 0U, 0U},
    {"frame-eof-before-header", {0U}, 0U, FRAME_CLOSE_WRITER, 0, 0, 0U, 0U},
};

/* Writes the case bytes to one end of a socket pair and receives them from
 * the other, exactly as the service reads a client connection. */
static int run_frame_case(const frame_case *test) {
    int sockets[2];
    traefik_engine_frame frame;
    int result;
    int saved_errno;
    int ok;

    if (socketpair(AF_UNIX, SOCK_STREAM, 0, sockets) != 0) {
        (void)fprintf(stderr, "case %s: socketpair failed: %s\n", test->name, strerror(errno));
        return 0;
    }
    ok = test->size == 0U ||
        write(sockets[0], test->bytes, test->size) == (ssize_t)test->size;
    if (ok && test->end == FRAME_CLOSE_WRITER) {
        ok = shutdown(sockets[0], SHUT_WR) == 0;
    }
    memset(&frame, 0, sizeof(frame));
    errno = 0;
    result = ok ? traefik_engine_receive_frame(sockets[1], &frame) : -2;
    saved_errno = errno;
    ok = ok && result == test->result;
    if (ok && result == 1) {
        ok = frame.opcode == test->opcode && frame.payload_size == test->payload_size &&
            (test->payload_size == 0U ? frame.payload == NULL :
                frame.payload != NULL &&
                memcmp(frame.payload, test->bytes + TRAEFIK_ENGINE_PROTOCOL_HEADER_SIZE,
                    test->payload_size) == 0);
    } else if (ok) {
        ok = frame.payload == NULL && frame.payload_size == 0U &&
            (test->error == 0 || saved_errno == test->error);
    }
    if (!ok) {
        (void)fprintf(stderr, "case %s: result=%d (expected %d) errno=%d\n",
            test->name, result, test->result, saved_errno);
    }
    traefik_engine_frame_reset(&frame);
    (void)close(sockets[0]);
    (void)close(sockets[1]);
    return ok;
}

/* A peer that closes inside a frame never yields a frame or a retained payload. */
static int run_truncated_frame_cases(void) {
    static const unsigned char partial_header[] = {'M', 'S', 'E', '1', 1U};
    static const unsigned char partial_payload[] = {
        FRAME_HEADER(1U, TRAEFIK_ENGINE_PROTOCOL_BEGIN, 0U, 0U, 8U), 'a', 'b'
    };
    const struct {
        const char *name;
        const unsigned char *bytes;
        size_t size;
    } cases[] = {
        {"frame-truncated-header", partial_header, sizeof(partial_header)},
        {"frame-truncated-payload", partial_payload, sizeof(partial_payload)},
    };
    int ok = 1;

    for (size_t index = 0U; index < sizeof(cases) / sizeof(cases[0]); ++index) {
        int sockets[2];
        traefik_engine_frame frame;
        int result = -2;

        if (socketpair(AF_UNIX, SOCK_STREAM, 0, sockets) != 0) {
            (void)fprintf(stderr, "case %s: socketpair failed\n", cases[index].name);
            ok = 0;
            continue;
        }
        memset(&frame, 0, sizeof(frame));
        if (write(sockets[0], cases[index].bytes, cases[index].size) ==
                (ssize_t)cases[index].size &&
            shutdown(sockets[0], SHUT_WR) == 0) {
            result = traefik_engine_receive_frame(sockets[1], &frame);
        }
        if (result == 1 || result == -2 || frame.payload != NULL ||
            frame.payload_size != 0U) {
            (void)fprintf(stderr, "case %s: result=%d payload_size=%zu\n",
                cases[index].name, result, frame.payload_size);
            ok = 0;
        }
        traefik_engine_frame_reset(&frame);
        (void)close(sockets[0]);
        (void)close(sockets[1]);
    }
    return ok;
}

/* Actual transport Close is performed by the adapter. These guards prevent a
 * wrong protocol/mode/lifecycle/status from promoting its OUTCOME to an ACK. */
static size_t run_late_outcome_guards(size_t *total) {
    const struct {
        const char *name;
        enum msconnector_phase4_mode mode;
        int http1;
        int begun;
        int pending;
        enum msconnector_phase phase;
        int committed;
        int finished;
        int destroyed;
        uint8_t action;
        uint8_t flags;
        uint16_t status;
        int accepted;
    } cases[] = {
        {"strict-h1-abort", MSCONNECTOR_PHASE4_MODE_STRICT, 1,1,1,MSCONNECTOR_PHASE_RESPONSE_BODY,1,0,0, MSCONNECTOR_DECISION_KIND_CONNECTION_ABORT,TRAEFIK_ENGINE_PROTOCOL_OUTCOME_HOST_ACTION_APPLIED,200,1},
        {"off-cannot-abort", MSCONNECTOR_PHASE4_MODE_OFF, 1,1,1,MSCONNECTOR_PHASE_RESPONSE_BODY,1,0,0, MSCONNECTOR_DECISION_KIND_CONNECTION_ABORT,TRAEFIK_ENGINE_PROTOCOL_OUTCOME_HOST_ACTION_APPLIED,200,0},
        {"safe-cannot-abort", MSCONNECTOR_PHASE4_MODE_SAFE, 1,1,1,MSCONNECTOR_PHASE_RESPONSE_BODY,1,0,0, MSCONNECTOR_DECISION_KIND_CONNECTION_ABORT,TRAEFIK_ENGINE_PROTOCOL_OUTCOME_HOST_ACTION_APPLIED,200,0},
        {"h2-cannot-connection-abort", MSCONNECTOR_PHASE4_MODE_STRICT, 0,1,1,MSCONNECTOR_PHASE_RESPONSE_BODY,1,0,0, MSCONNECTOR_DECISION_KIND_CONNECTION_ABORT,TRAEFIK_ENGINE_PROTOCOL_OUTCOME_HOST_ACTION_APPLIED,200,0},
        {"missing-begin", MSCONNECTOR_PHASE4_MODE_STRICT, 1,0,1,MSCONNECTOR_PHASE_RESPONSE_BODY,1,0,0, MSCONNECTOR_DECISION_KIND_CONNECTION_ABORT,TRAEFIK_ENGINE_PROTOCOL_OUTCOME_HOST_ACTION_APPLIED,200,0},
        {"missing-or-duplicate-decision", MSCONNECTOR_PHASE4_MODE_STRICT, 1,1,0,MSCONNECTOR_PHASE_RESPONSE_BODY,1,0,0, MSCONNECTOR_DECISION_KIND_CONNECTION_ABORT,TRAEFIK_ENGINE_PROTOCOL_OUTCOME_HOST_ACTION_APPLIED,200,0},
        {"wrong-phase", MSCONNECTOR_PHASE4_MODE_STRICT, 1,1,1,MSCONNECTOR_PHASE_RESPONSE_HEADERS,1,0,0, MSCONNECTOR_DECISION_KIND_CONNECTION_ABORT,TRAEFIK_ENGINE_PROTOCOL_OUTCOME_HOST_ACTION_APPLIED,200,0},
        {"uncommitted", MSCONNECTOR_PHASE4_MODE_STRICT, 1,1,1,MSCONNECTOR_PHASE_RESPONSE_BODY,0,0,0, MSCONNECTOR_DECISION_KIND_CONNECTION_ABORT,TRAEFIK_ENGINE_PROTOCOL_OUTCOME_HOST_ACTION_APPLIED,200,0},
        {"finished", MSCONNECTOR_PHASE4_MODE_STRICT, 1,1,1,MSCONNECTOR_PHASE_RESPONSE_BODY,1,1,0, MSCONNECTOR_DECISION_KIND_CONNECTION_ABORT,TRAEFIK_ENGINE_PROTOCOL_OUTCOME_HOST_ACTION_APPLIED,200,0},
        {"destroyed", MSCONNECTOR_PHASE4_MODE_STRICT, 1,1,1,MSCONNECTOR_PHASE_RESPONSE_BODY,1,0,1, MSCONNECTOR_DECISION_KIND_CONNECTION_ABORT,TRAEFIK_ENGINE_PROTOCOL_OUTCOME_HOST_ACTION_APPLIED,200,0},
        {"missing-applied", MSCONNECTOR_PHASE4_MODE_STRICT, 1,1,1,MSCONNECTOR_PHASE_RESPONSE_BODY,1,0,0, MSCONNECTOR_DECISION_KIND_CONNECTION_ABORT,0U,200,0},
        {"unknown-flags", MSCONNECTOR_PHASE4_MODE_STRICT, 1,1,1,MSCONNECTOR_PHASE_RESPONSE_BODY,1,0,0, MSCONNECTOR_DECISION_KIND_CONNECTION_ABORT,TRAEFIK_ENGINE_PROTOCOL_OUTCOME_HOST_ACTION_APPLIED | 2U,200,0},
        {"wrong-status", MSCONNECTOR_PHASE4_MODE_STRICT, 1,1,1,MSCONNECTOR_PHASE_RESPONSE_BODY,1,0,0, MSCONNECTOR_DECISION_KIND_CONNECTION_ABORT,TRAEFIK_ENGINE_PROTOCOL_OUTCOME_HOST_ACTION_APPLIED,403,0},
        {"wrong-action", MSCONNECTOR_PHASE4_MODE_STRICT, 1,1,1,MSCONNECTOR_PHASE_RESPONSE_BODY,1,0,0, MSCONNECTOR_DECISION_KIND_DENY,TRAEFIK_ENGINE_PROTOCOL_OUTCOME_HOST_ACTION_APPLIED,200,0},
        {"strict-cannot-log-only", MSCONNECTOR_PHASE4_MODE_STRICT, 1,1,1,MSCONNECTOR_PHASE_RESPONSE_BODY,1,0,0, MSCONNECTOR_DECISION_KIND_LOG_ONLY,0U,200,0},
        {"off-log-only", MSCONNECTOR_PHASE4_MODE_OFF, 1,1,1,MSCONNECTOR_PHASE_RESPONSE_BODY,1,0,0, MSCONNECTOR_DECISION_KIND_LOG_ONLY,0U,200,1},
        {"safe-log-only", MSCONNECTOR_PHASE4_MODE_SAFE, 1,1,1,MSCONNECTOR_PHASE_RESPONSE_BODY,1,0,0, MSCONNECTOR_DECISION_KIND_LOG_ONLY,0U,200,1},
    };
    size_t failed = 0U;
    *total += sizeof(cases) / sizeof(cases[0]);
    for (size_t index = 0U; index < sizeof(cases) / sizeof(cases[0]); ++index) {
        traefik_engine_session session;
        memset(&session, 0, sizeof(session));
        session.request_is_http1 = cases[index].http1;
        session.begun = cases[index].begun;
        session.pending_result.pending_disruptive = cases[index].pending;
        session.pending_result.pending_phase = (uint8_t)cases[index].phase;
        session.response_headers_sent = cases[index].committed;
        session.finished = cases[index].finished;
        session.destroyed = cases[index].destroyed;
        session.response_status = 200;
        if (traefik_engine_valid_late_outcome(&session, cases[index].mode,
                cases[index].action, cases[index].flags, cases[index].status) !=
            cases[index].accepted) {
            (void)fprintf(stderr, "late outcome guard %s failed\n", cases[index].name);
            ++failed;
        }
    }
    return failed;
}

/* The receipt uses actual Runtime values and only the validated operator run
 * token. A malformed identity, truncation or output failure cannot emit a
 * successful config receipt. The unit runner supplies a private work root. */
static int run_runtime_config_receipt_cases(const char *directory) {
    traefik_engine_service service;
    char path[4096];
    char output_path[4096];
    char buffer[2048];
    char captured[2048];
    char error[256];
    char expected_pid[64];
    FILE *stream;
    int length;
    int ok = 1;
    size_t read_size;

    if (directory == NULL || directory[0] != '/') {
        return 0;
    }
    length = snprintf(path, sizeof(path), "%s/runtime-receipt.conf", directory);
    if (length <= 0 || (size_t)length >= sizeof(path)) {
        return 0;
    }
    stream = fopen(path, "w");
    if (stream == NULL) {
        return 0;
    }
    ok = fputs("enabled=off\nphase4_mode=safe\nmax_header_count=17\n", stream) >= 0;
    if (fclose(stream) != 0 || !ok) {
        return 0;
    }
    memset(&service, 0, sizeof(service));
    memcpy(service.run_id, "receipt-unit-run", sizeof("receipt-unit-run"));
    if (!msconnector_runtime_create("traefik", path, &service.runtime, error,
            sizeof(error))) {
        return 0;
    }
    length = traefik_engine_format_runtime_config_receipt(&service, buffer, sizeof(buffer));
    (void)snprintf(expected_pid, sizeof(expected_pid), "\"pid\":%ld", (long)getpid());
    ok = length > 0 && (size_t)length < sizeof(buffer) &&
        strstr(buffer, "\"run_id\":\"receipt-unit-run\"") != NULL &&
        strstr(buffer, expected_pid) != NULL &&
        strstr(buffer, "\"enabled\":0") != NULL &&
        strstr(buffer, "\"max_header_count\":17") != NULL &&
        strstr(buffer, "\"rules_loaded_attested\":false") != NULL &&
        strstr(buffer, "\"full_effective_config_attested\":false") != NULL &&
        strstr(buffer, "\"include_closure_attested\":false") != NULL &&
        strstr(buffer, path) == NULL;
    length = snprintf(output_path, sizeof(output_path), "%s/runtime-receipt.out", directory);
    if (length <= 0 || (size_t)length >= sizeof(output_path)) {
        msconnector_runtime_destroy(&service.runtime);
        return 0;
    }
    length = traefik_engine_format_runtime_config_receipt(&service, buffer, sizeof(buffer));
    stream = fopen(output_path, "w+");
    if (stream == NULL) {
        msconnector_runtime_destroy(&service.runtime);
        return 0;
    }
    ok = traefik_engine_write_runtime_config_receipt(&service, stream) && ok;
    rewind(stream);
    read_size = fread(captured, 1U, sizeof(captured) - 1U, stream);
    captured[read_size] = '\0';
    ok = length > 0 && read_size == (size_t)length && strcmp(captured, buffer) == 0 && ok;
    ok = fclose(stream) == 0 && ok;
    buffer[0] = 'x';
    ok = !traefik_engine_format_runtime_config_receipt(&service, buffer, 1U) &&
        buffer[0] == '\0' && ok;
    memcpy(service.run_id, "bad\nrun", sizeof("bad\nrun"));
    ok = !traefik_engine_format_runtime_config_receipt(&service, buffer, sizeof(buffer)) && ok;
    memcpy(service.run_id, "receipt-unit-run", sizeof("receipt-unit-run"));
    stream = fopen(path, "r");
    if (stream == NULL) {
        msconnector_runtime_destroy(&service.runtime);
        return 0;
    }
    ok = !traefik_engine_write_runtime_config_receipt(&service, stream) && ok;
    ok = fclose(stream) == 0 && ok;
    msconnector_runtime_destroy(&service.runtime);
    ok = !traefik_engine_format_runtime_config_receipt(&service, buffer, sizeof(buffer)) && ok;
    ok = !traefik_engine_write_runtime_config_receipt(NULL, stdout) && ok;
    ok = unlink(path) == 0 && ok;
    ok = unlink(output_path) == 0 && ok;
    return ok;
}

int main(int argc, char **argv) {
    const size_t begin_count = sizeof(begin_cases) / sizeof(begin_cases[0]);
    const size_t response_count = sizeof(response_cases) / sizeof(response_cases[0]);
    const size_t outcome_count = sizeof(outcome_cases) / sizeof(outcome_cases[0]);
    const size_t frame_count = sizeof(frame_cases) / sizeof(frame_cases[0]);
    size_t total = begin_count + response_count + outcome_count + frame_count + 2U;
    size_t failed = 0U;

    for (size_t index = 0U; index < TEST_MANY_HEADERS; ++index) {
        many_headers[index].name = (text)TEXT("X-A");
        many_headers[index].value = (text)TEXT("1");
    }
    for (size_t index = 0U; index < begin_count; ++index) {
        failed += run_begin_case(&begin_cases[index]) ? 0U : 1U;
    }
    for (size_t index = 0U; index < response_count; ++index) {
        failed += run_response_case(&response_cases[index]) ? 0U : 1U;
    }
    for (size_t index = 0U; index < outcome_count; ++index) {
        failed += run_outcome_case(&outcome_cases[index]) ? 0U : 1U;
    }
    for (size_t index = 0U; index < frame_count; ++index) {
        failed += run_frame_case(&frame_cases[index]) ? 0U : 1U;
    }
    ++total;
    const char *runtime_config_path = argc == 2 ? argv[1] : NULL;
    failed += run_runtime_config_receipt_cases(runtime_config_path) ? 0U : 1U;
    failed += run_late_outcome_guards(&total);
    failed += run_payload_guard_cases() ? 0U : 1U;
    failed += run_truncated_frame_cases() ? 0U : 1U;
    (void)printf("traefik engine protocol decoders: %zu cases, %zu failed\n", total, failed);
    return failed == 0U ? 0 : 1;
}
