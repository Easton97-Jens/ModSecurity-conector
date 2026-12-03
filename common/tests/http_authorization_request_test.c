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

static int hostile_complete(void *userdata, const msconnector_request *request,
    int status, const char *response_handle, msconnector_error *error) {
    (void)userdata;
    (void)request;
    (void)status;
    (void)response_handle;
    msconnector_error_set(error, MSCONNECTOR_ERROR_INTERNAL,
        "untrusted callback message", "attacker\r\nforged=entry");
    return 0;
}

static FILE *create_error_log_capture(const char *work) {
    char path[4096];
    const int written = snprintf(path, sizeof(path), "%s/error-log-capture.XXXXXX", work);
    int descriptor;
    FILE *stream;

    if (written < 0 || (size_t)written >= sizeof(path)) {
        return NULL;
    }
    descriptor = mkstemp(path);
    if (descriptor < 0) {
        return NULL;
    }
    if (unlink(path) != 0) {
        (void)close(descriptor);
        return NULL;
    }
    stream = fdopen(descriptor, "w+");
    if (stream == NULL) {
        (void)close(descriptor);
    }
    return stream;
}

static int run_runtime_error_log_case(const char *work) {
    char config_path[4096];
    char error_text[256] = "configuration write failed";
    char captured[512];
    FILE *config;
    FILE *log;
    int saved_stderr;
    int written;
    size_t size;
    int ok;
    int read_ok;
    int close_ok;
    authorization_service service;
    authorization_response_state response;
    msconnector_error error;
    const char *const known_sources[] = {
        "runtime", "http_authorization_service", "response_companion_transport",
        "traefik_provenance"
    };

    memset(&service, 0, sizeof(service));
    memset(&response, 0, sizeof(response));
    written = snprintf(config_path, sizeof(config_path), "%s/error-log.conf", work);
    if (written < 0 || (size_t)written >= sizeof(config_path)) {
        return 0;
    }
    config = fopen(config_path, "w");
    if (config == NULL) {
        return 0;
    }
    ok = fputs("enabled=off\nuse_error_log=on\n", config) >= 0;
    if (fclose(config) != 0 || !ok ||
        !msconnector_runtime_create("common-test", config_path, &service.runtime,
            error_text, sizeof(error_text))) {
        (void)fprintf(stderr, "runtime error log fixture setup failed: %s\n", error_text);
        (void)unlink(config_path);
        return 0;
    }
    (void)unlink(config_path);
    service.profile = &test_profile;
    service.trusted_binding.complete = hostile_complete;
    if (pthread_mutex_init(&service.callback_lock, NULL) != 0) {
        msconnector_runtime_destroy(&service.runtime);
        return 0;
    }
    msconnector_error_init(&error);
    ok = authorization_complete_binding(&service, NULL, 200, "test-handle", &error) == 0;
    ok = ok && error.code == MSCONNECTOR_ERROR_INTERNAL;
    log = create_error_log_capture(work);
    saved_stderr = dup(STDERR_FILENO);
    if (log == NULL || saved_stderr < 0 || fflush(stderr) != 0 ||
        dup2(fileno(log), STDERR_FILENO) < 0) {
        (void)fprintf(stderr, "runtime error log capture setup failed: %s\n", strerror(errno));
        if (log != NULL) (void)fclose(log);
        if (saved_stderr >= 0) (void)close(saved_stderr);
        (void)pthread_mutex_destroy(&service.callback_lock);
        msconnector_runtime_destroy(&service.runtime);
        return 0;
    }
    authorization_response_set_runtime_error(&service, &error, &response);
    ok = fflush(stderr) == 0 && ok;
    ok = dup2(saved_stderr, STDERR_FILENO) >= 0 && ok;
    (void)close(saved_stderr);
    rewind(log);
    size = fread(captured, 1U, sizeof(captured) - 1U, log);
    captured[size] = '\0';
    read_ok = ferror(log) == 0;
    close_ok = fclose(log) == 0;
    ok = read_ok && close_ok && ok;
    ok = ok && strcmp(captured,
        "connector=common-test integration_mode=common-test "
        "runtime_error=internal source=unknown\n") == 0;
    ok = ok && response.status == msconnector_runtime_error_http_status(
        service.runtime, MSCONNECTOR_ERROR_INTERNAL) && response.success == 0;
    for (size_t index = 0U; index < sizeof(known_sources) / sizeof(known_sources[0]); ++index) {
        error.source = known_sources[index];
        ok = strcmp(authorization_error_source_label(&error), known_sources[index]) == 0 && ok;
    }
    ok = strcmp(authorization_error_source_label(NULL), "runtime") == 0 && ok;
    (void)pthread_mutex_destroy(&service.callback_lock);
    msconnector_runtime_destroy(&service.runtime);
    if (!ok) {
        (void)fprintf(stderr, "runtime error log did not retain safe callback classification\n");
    }
    return ok;
}

int main(int argc, char **argv) {
    const size_t count = sizeof(cases) / sizeof(cases[0]);
    size_t failed = 0U;

    for (size_t index = 0U; index < count; ++index) {
        if (!run_case(&cases[index])) {
            ++failed;
        }
    }
    if (argc != 2) {
        (void)fprintf(stderr, "runtime error log test requires external work directory\n");
        ++failed;
    } else if (!run_runtime_error_log_case(argv[1])) {
        ++failed;
    }
    (void)printf("http authorization request parser: %zu cases, %zu failed\n", count + 1U, failed);
    return failed == 0U ? 0 : 1;
}
