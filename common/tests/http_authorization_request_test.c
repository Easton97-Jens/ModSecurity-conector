/* SPDX-License-Identifier: Apache-2.0 */
/*
 * Unit test for the Common HTTP authorization request parser (review item
 * B10). It includes common/runtime/http_authorization_service.c, so the static
 * parser chain runs exactly as read_http_request() runs it after the socket
 * read: request line, header lines, body framing, URI selection,
 * security-header duplicates and Host. Each case states the stage that must
 * reject it, or none.
 */
#include "../runtime/http_authorization_service.c"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define TEST_HEADER_COUNT_LIMIT 4U

typedef enum parse_stage {
    STAGE_NONE = 0,
    STAGE_FRAMING,
    STAGE_REQUEST_LINE,
    STAGE_HEADERS,
    STAGE_BODY,
    STAGE_URI,
    STAGE_DUPLICATES,
    STAGE_HOST
} parse_stage;

typedef struct parser_case {
    const char *name;
    const char *input;
    parse_stage rejected_at;
    const char *error;
    const char *uri;
    const char *host;
    size_t body_size;
} parser_case;

static const char *const test_original_uri_headers[] = {
    "X-Forwarded-Uri",
    "X-Original-Uri"
};

static const msconnector_http_authorization_profile test_profile = {
    .connector_name = "common-test",
    .integration_mode = "common-test",
    .original_uri_headers = test_original_uri_headers,
    .original_uri_header_count =
        sizeof(test_original_uri_headers) / sizeof(test_original_uri_headers[0]),
};

static const parser_case cases[] = {
    {"plain-get", "GET /a?b=1 HTTP/1.1\r\nHost: example\r\n\r\n",
        STAGE_NONE, NULL, "/a?b=1", "example", 0U},
    {"header-whitespace-trimmed", "GET / HTTP/1.1\r\nHost: \t example \t\r\n\r\n",
        STAGE_NONE, NULL, "/", "example", 0U},
    {"content-length-bounds-body",
        "POST /p HTTP/1.1\r\nHost: h\r\nContent-Length: 3\r\n\r\nabcdef",
        STAGE_NONE, NULL, "/p", "h", 3U},
    {"partial-body-buffered",
        "POST /p HTTP/1.1\r\nHost: h\r\nContent-Length: 10\r\n\r\nabc",
        STAGE_NONE, NULL, "/p", "h", 3U},
    {"identity-transfer-encoding",
        "POST /p HTTP/1.1\r\nHost: h\r\nTransfer-Encoding: identity\r\n\r\n",
        STAGE_NONE, NULL, "/p", "h", 0U},
    {"forwarded-uri-overrides", "GET /auth HTTP/1.1\r\nHost: h\r\nX-Forwarded-Uri: /y\r\n\r\n",
        STAGE_NONE, NULL, "/y", "h", 0U},
    {"first-listed-uri-header-wins",
        "GET /auth HTTP/1.1\r\nHost: h\r\nX-Original-Uri: /o\r\nX-Forwarded-Uri: /f\r\n\r\n",
        STAGE_NONE, NULL, "/f", "h", 0U},
    {"missing-header-end", "GET / HTTP/1.1\r\nHost: h\r\n",
        STAGE_FRAMING, NULL, NULL, NULL, 0U},
    {"request-line-one-token", "GET\r\nHost: h\r\n\r\n",
        STAGE_REQUEST_LINE, "invalid HTTP request line", NULL, NULL, 0U},
    {"request-line-two-tokens", "GET /\r\nHost: h\r\n\r\n",
        STAGE_REQUEST_LINE, "invalid HTTP request line", NULL, NULL, 0U},
    {"method-separator", "G(T / HTTP/1.1\r\nHost: h\r\n\r\n",
        STAGE_REQUEST_LINE, "invalid HTTP method", NULL, NULL, 0U},
    {"target-control-byte", "GET /a\x7f HTTP/1.1\r\nHost: h\r\n\r\n",
        STAGE_REQUEST_LINE, "invalid HTTP request target", NULL, NULL, 0U},
    {"absolute-form-target", "GET http://h/ HTTP/1.1\r\nHost: h\r\n\r\n",
        STAGE_REQUEST_LINE, "unsupported HTTP request line", NULL, NULL, 0U},
    {"version-not-http", "GET / FTP/1.0\r\nHost: h\r\n\r\n",
        STAGE_REQUEST_LINE, "unsupported HTTP request line", NULL, NULL, 0U},
    {"version-extra-token", "GET / HTTP/1.1 x\r\nHost: h\r\n\r\n",
        STAGE_REQUEST_LINE, "unsupported HTTP request line", NULL, NULL, 0U},
    {"header-without-colon", "GET / HTTP/1.1\r\nHost h\r\n\r\n",
        STAGE_HEADERS, "invalid HTTP header", NULL, NULL, 0U},
    {"header-empty-name", "GET / HTTP/1.1\r\n: h\r\n\r\n",
        STAGE_HEADERS, "invalid HTTP header", NULL, NULL, 0U},
    {"header-name-space", "GET / HTTP/1.1\r\nHo st: h\r\n\r\n",
        STAGE_HEADERS, "invalid HTTP header syntax", NULL, NULL, 0U},
    {"header-value-control-byte", "GET / HTTP/1.1\r\nHost: h\x01\r\n\r\n",
        STAGE_HEADERS, "invalid HTTP header syntax", NULL, NULL, 0U},
    {"header-count-limit",
        "GET / HTTP/1.1\r\nHost: h\r\nA: 1\r\nB: 2\r\nC: 3\r\nD: 4\r\n\r\n",
        STAGE_HEADERS, "too many HTTP headers", NULL, NULL, 0U},
    {"chunked-request-body",
        "POST /p HTTP/1.1\r\nHost: h\r\nTransfer-Encoding: chunked\r\n\r\n",
        STAGE_BODY, "chunked request bodies are unsupported", NULL, NULL, 0U},
    {"two-transfer-encodings",
        "POST /p HTTP/1.1\r\nHost: h\r\nTransfer-Encoding: identity\r\n"
        "Transfer-Encoding: identity\r\n\r\n",
        STAGE_BODY, "chunked request bodies are unsupported", NULL, NULL, 0U},
    {"content-length-not-numeric",
        "POST /p HTTP/1.1\r\nHost: h\r\nContent-Length: 3x\r\n\r\nabc",
        STAGE_BODY, "invalid content-length header", NULL, NULL, 0U},
    {"content-length-conflict",
        "POST /p HTTP/1.1\r\nHost: h\r\nContent-Length: 3\r\nContent-Length: 4\r\n\r\nabcd",
        STAGE_BODY, "invalid content-length header", NULL, NULL, 0U},
    /* B13: a present authoritative URI header never falls back. */
    {"forwarded-uri-relative", "GET /auth HTTP/1.1\r\nHost: h\r\nX-Forwarded-Uri: y\r\n\r\n",
        STAGE_URI, NULL, NULL, NULL, 0U},
    {"forwarded-uri-empty", "GET /auth HTTP/1.1\r\nHost: h\r\nX-Forwarded-Uri:\r\n\r\n",
        STAGE_URI, NULL, NULL, NULL, 0U},
    {"duplicate-host", "GET / HTTP/1.1\r\nHost: a\r\nHost: b\r\n\r\n",
        STAGE_DUPLICATES, "duplicate Host header", NULL, NULL, 0U},
    {"duplicate-original-uri",
        "GET / HTTP/1.1\r\nHost: h\r\nX-Original-Uri: /a\r\nx-original-uri: /b\r\n\r\n",
        STAGE_DUPLICATES, "duplicate security-sensitive header: X-Original-Uri",
        NULL, NULL, 0U},
    {"missing-host", "GET / HTTP/1.1\r\nAccept: */*\r\n\r\n",
        STAGE_HOST, "missing or invalid Host header", NULL, NULL, 0U},
    {"empty-host", "GET / HTTP/1.1\r\nHost:\r\n\r\n",
        STAGE_HOST, "missing or invalid Host header", NULL, NULL, 0U},
};

/* Returns the stage that rejected `input`, or STAGE_NONE. */
static parse_stage parse(const char *input, parsed_http_request *request,
    const char **uri, char *error, size_t error_len) {
    const size_t size = strlen(input);
    const char *header_end;
    char *first_line_end;
    const char *body_start;

    memset(request, 0, sizeof(*request));
    request->header_buffer = malloc(size + 1U);
    if (request->header_buffer == NULL) {
        (void)fprintf(stderr, "allocation failed\n");
        exit(2);
    }
    memcpy(request->header_buffer, input, size + 1U);
    request->header_buffer_size = size;
    header_end = find_header_end(request->header_buffer, size);
    first_line_end = header_end == NULL ? NULL : strstr(request->header_buffer, "\r\n");
    if (first_line_end == NULL || first_line_end >= header_end) {
        return STAGE_FRAMING;
    }
    *first_line_end = '\0';
    if (!parse_request_line(request, request->header_buffer, error, error_len)) {
        return STAGE_REQUEST_LINE;
    }
    if (!parse_header_lines(request, first_line_end, header_end,
            TEST_HEADER_COUNT_LIMIT, error, error_len)) {
        return STAGE_HEADERS;
    }
    body_start = header_end + 4;
    if (!prepare_request_body(request, body_start,
            size - (size_t)(body_start - request->header_buffer), error, error_len)) {
        return STAGE_BODY;
    }
    *uri = request_uri(request, &test_profile);
    if (*uri == NULL) {
        return STAGE_URI;
    }
    if (!security_header_duplicates_are_rejected(request, &test_profile, error, error_len)) {
        return STAGE_DUPLICATES;
    }
    if (!request_hostname(request, error, error_len)) {
        return STAGE_HOST;
    }
    return STAGE_NONE;
}

static int run_case(const parser_case *test) {
    parsed_http_request request;
    const char *uri = NULL;
    char error[256] = "";
    parse_stage stage = parse(test->input, &request, &uri, error, sizeof(error));
    int ok = stage == test->rejected_at;

    if (ok && test->error != NULL) {
        ok = strcmp(error, test->error) == 0;
    }
    if (ok && stage == STAGE_NONE) {
        ok = strcmp(uri, test->uri) == 0 && strcmp(request.hostname, test->host) == 0 &&
            request.body_size == test->body_size;
    }
    if (!ok) {
        (void)fprintf(stderr, "case %s: stage=%d (expected %d) error=\"%s\"\n",
            test->name, (int)stage, (int)test->rejected_at, error);
    }
    parsed_request_destroy(&request);
    return ok;
}

int main(void) {
    const size_t count = sizeof(cases) / sizeof(cases[0]);
    size_t failed = 0U;

    for (size_t index = 0U; index < count; ++index) {
        if (!run_case(&cases[index])) {
            ++failed;
        }
    }
    (void)printf("http authorization request parser: %zu cases, %zu failed\n", count, failed);
    return failed == 0U ? 0 : 1;
}
