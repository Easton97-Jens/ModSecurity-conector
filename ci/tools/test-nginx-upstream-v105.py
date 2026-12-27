#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Opt-in C fixture for the v1.0.5 intake; no native host/runtime claim."""
import argparse
import os
from pathlib import Path
import re
import subprocess
import tempfile

PRELUDE = r"""
#include <assert.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>
#include <strings.h>
#define nginx_version 1031011
#define NGX_HTTP_VERSION_11 1001
#define NGX_HTTP_VERSION_20 2000
#define NGX_HTTP_SPECIAL_RESPONSE 300
#define NGX_HTTP_BAD_REQUEST 400
#define NGX_HTTP_REQUEST_ENTITY_TOO_LARGE 413
#define NGX_HTTP_INTERNAL_SERVER_ERROR 500
#define NGX_HTTP_SWITCHING_PROTOCOLS 101
#define NGX_OK 0
#define NGX_ERROR -1
#define NGX_AGAIN -2
#define NGX_DONE -4
#define NGX_DECLINED -5
#define NGX_LOG_ALERT 1
#define ngx_inline inline
#define ngx_string(s) { sizeof(s)-1, (u_char *)(s) }
#define ngx_null_string { 0, NULL }
#define ngx_strncmp(a,b,n) strncmp((const char *)(a),(const char *)(b),(n))
#define ngx_strncasecmp(a,b,n) strncasecmp((const char *)(a),(const char *)(b),(n))
#define ngx_log_error(...) ((void)0)
#define dd(...) ((void)0)
#define MSCONNECTOR_PHASE_REQUEST_BODY 2
#define MSCONNECTOR_TRANSACTION_ERROR_NONE 0
#define MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT 1
#define MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR 2
typedef unsigned char u_char;
typedef long ngx_int_t;
typedef unsigned long ngx_uint_t;
typedef struct { size_t len; u_char *data; } ngx_str_t;
typedef struct { ngx_uint_t hash; ngx_str_t key, value; } ngx_table_elt_t;
typedef struct part {
    void *elts; ngx_uint_t nelts; struct part *next;
} ngx_list_part_t;
typedef struct { ngx_list_part_t part; } ngx_list_t;
typedef struct { int error; void *log; } connection_t;
typedef struct { int rest; } body_t;
typedef struct {
    u_char *pos, *last;
    long file_pos, file_last;
    void *file;
    int memory, in_file;
} ngx_buf_t;
#define ngx_buf_in_memory(b) ((b)->memory)
typedef struct {
    int error_class;
} contract_t;
typedef struct {
    contract_t contract;
    int waiting_more_body, request_body_read_failed, body_requested;
    int request_body_processed, intervention_triggered, request_body_ingress;
    int response_headers_forwarded, no_response_body;
    int response_body_encoded, response_body_seen, response_body_truncated;
    uint64_t response_body_bytes_seen;
} ngx_http_modsecurity_ctx_t;
typedef struct { int unused; } ngx_http_modsecurity_conf_t;
typedef struct req ngx_http_request_t;
struct req {
    ngx_http_request_t *main;
    int count, internal, http_version, discard_body, expect_tested;
    int keepalive, lingering_close, header_sent, error_page, header_only;
    unsigned err_status;
    int request_body_in_single_buf, request_body_in_persistent_file;
    int request_body_in_file_only, request_body_in_clean_file;
    ngx_str_t method_name, request_line, http_protocol;
    u_char *request_start;
    body_t *request_body;
    connection_t *connection;
    void (*write_event_handler)(ngx_http_request_t *);
    struct { ngx_table_elt_t *transfer_encoding; long content_length_n; int chunked; } headers_in;
    struct { ngx_list_t headers; int status; } headers_out;
};
static ngx_http_modsecurity_ctx_t state;
static int read_result, inspect_result, inspect_count, resumed;
static int finalized, raw_appends, file_appends;
static int msconnector_transaction_contract_fail(contract_t *c, int cause, unsigned flags) {
    (void)flags; c->error_class = cause; return 0;
}
static uint64_t msconnector_transaction_counter_add(uint64_t current, size_t amount) {
    return amount > UINT64_MAX - current ? UINT64_MAX : current + amount;
}
static ngx_int_t ngx_http_modsecurity_append_accounted_response_body(
    ngx_http_modsecurity_ctx_t *ctx, const ngx_http_modsecurity_conf_t *mcf,
    u_char *data, size_t length) {
    (void)ctx; (void)mcf; (void)data; (void)length; ++raw_appends; return NGX_OK;
}
static ngx_int_t ngx_http_modsecurity_append_file_response_body(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, const ngx_http_modsecurity_conf_t *mcf,
    const ngx_buf_t *buffer) {
    (void)r; (void)ctx; (void)mcf; (void)buffer; ++file_appends; return NGX_OK;
}
static ngx_http_modsecurity_ctx_t *ngx_http_modsecurity_get_module_ctx(ngx_http_request_t *r) {
    (void)r; return &state;
}
static void ngx_http_finalize_request(ngx_http_request_t *r, ngx_int_t status) {
    (void)r; finalized = (int)status;
}
static void ngx_http_core_run_phases(ngx_http_request_t *r) { (void)r; ++resumed; }
static ngx_int_t ngx_http_modsecurity_contract_begin(ngx_http_modsecurity_ctx_t *ctx, int phase) {
    (void)ctx; (void)phase; return NGX_OK;
}
static u_char *ngx_strlchr(u_char *s, u_char *end, u_char c) {
    while (s < end) { if (*s == c) return s; ++s; } return NULL;
}
static ngx_int_t ngx_http_read_client_request_body(ngx_http_request_t *r,
    void (*post)(ngx_http_request_t *)) {
    if (read_result == NGX_OK || read_result == NGX_AGAIN) ++r->main->count;
    if (read_result == NGX_OK) post(r);
    return read_result;
}
static ngx_int_t ngx_http_modsecurity_inspect_request_body(ngx_http_request_t *r,
    ngx_http_modsecurity_ctx_t *ctx, const ngx_http_modsecurity_conf_t *mcf) {
    (void)r; (void)ctx; (void)mcf; ++inspect_count; return inspect_result;
}
static ngx_int_t ngx_http_next_header_filter(ngx_http_request_t *r) {
    r->header_sent = 1; return NGX_OK;
}
"""
TESTS = r"""
int main(void) {
    connection_t connection = {0};
    ngx_http_request_t r = {0};
    ngx_http_modsecurity_conf_t conf = {0};
    ngx_table_elt_t te = {1, ngx_string("Transfer-Encoding"), ngx_string("gzip")};
    body_t partial = {12};
    r.main = &r;
    r.connection = &connection;
    r.count = 1;
    r.http_version = NGX_HTTP_VERSION_11;
    r.method_name = (ngx_str_t)ngx_string("GET");
    r.request_line = (ngx_str_t)ngx_string("POST /old HTTP/1.1");
    r.http_protocol = (ngx_str_t)ngx_string("HTTP/1.1");
    r.request_start = r.request_line.data;
    r.internal = 1;
    ngx_str_t method = ngx_http_modsecurity_original_method(&r);
    assert(method.len == 4 && !memcmp(method.data, "POST", 4));
    r.internal = 0;
    assert(ngx_http_modsecurity_original_method(&r).len == 3);

    r.internal = 1;
    r.headers_in.transfer_encoding = &te;
    assert(ngx_http_modsecurity_body_refused(&r));
    r.http_version = NGX_HTTP_VERSION_20;
    assert(!ngx_http_modsecurity_body_refused(&r));
    r.http_version = NGX_HTTP_VERSION_11;
    r.internal = 0;
    assert(!ngx_http_modsecurity_body_refused(&r));
    r.headers_in.transfer_encoding = NULL;

    read_result = NGX_OK;
    assert(ngx_http_modsecurity_request_body_start(&r, &state, &conf) == NGX_OK);
    assert(r.count == 1 && resumed == 0);
    memset(&state, 0, sizeof(state));
    read_result = NGX_AGAIN;
    assert(ngx_http_modsecurity_request_body_start(&r, &state, &conf) == NGX_DONE);
    assert(r.count == 1 && state.waiting_more_body);
    ngx_http_modsecurity_request_read(&r);
    assert(r.count == 1 && !state.waiting_more_body && resumed == 1);
    memset(&state, 0, sizeof(state));
    read_result = NGX_HTTP_REQUEST_ENTITY_TOO_LARGE;
    assert(ngx_http_modsecurity_request_body_start(&r, &state, &conf) ==
        NGX_HTTP_REQUEST_ENTITY_TOO_LARGE && r.count == 1);

    state.body_requested = 1;
    state.waiting_more_body = 1;
    r.err_status = NGX_HTTP_REQUEST_ENTITY_TOO_LARGE;
    inspect_result = NGX_DECLINED;
    assert(ngx_http_modsecurity_process_request_body(&r, &conf) ==
        NGX_HTTP_REQUEST_ENTITY_TOO_LARGE);
    assert(!state.waiting_more_body && state.request_body_read_failed && inspect_count == 1);
    state.waiting_more_body = 1;
    inspect_result = 403;
    assert(ngx_http_modsecurity_process_request_body(&r, &conf) == 403);
    memset(&state, 0, sizeof(state));
    r.request_body = &partial;
    assert(ngx_http_modsecurity_process_request_body(&r, &conf) == NGX_HTTP_BAD_REQUEST);
    assert(inspect_count == 2);
    assert(ngx_http_modsecurity_request_terminal_status(&r, 500) == 500 && r.error_page);
    r.header_sent = 1;
    assert(ngx_http_modsecurity_request_terminal_status(&r, 500) == NGX_ERROR && connection.error);

    ngx_table_elt_t headers[] = {
        {0, ngx_string("Content-Encoding"), ngx_string("gzip")},
        {1, ngx_string("Content-Encoding"), ngx_string("identity")},
        {1, ngx_string("content-encoding"), ngx_string("identity, BR")}
    };
    ngx_list_part_t next = { &headers[2], 1, NULL };
    r.headers_out.headers.part = (ngx_list_part_t){ headers, 2, &next };
    assert(ngx_http_modsecurity_response_encoding(&r) == &headers[2]);
    headers[2].value = (ngx_str_t)ngx_string("brx");
    assert(ngx_http_modsecurity_response_encoding(&r) == NULL);
    headers[1].value = (ngx_str_t)ngx_string(" gzip , identity ");
    assert(ngx_http_modsecurity_response_encoding(&r) == &headers[1]);

    r.header_sent = 0;
    r.header_only = 1;
    assert(ngx_http_modsecurity_forward_headers(&r, &state) == NGX_OK);
    assert(state.response_headers_forwarded && state.no_response_body);
    r.header_only = 0;
    assert(ngx_http_modsecurity_forward_headers(&r, &state) == NGX_OK);
    assert(state.no_response_body);
    u_char payload[] = {1, 2, 3};
    ngx_buf_t buffer = {.pos = payload, .last = payload + 3, .memory = 1};
    state.response_body_encoded = 1;
    assert(ngx_http_modsecurity_append_response_body_buffer(&r, &state, &conf, &buffer) == NGX_OK);
    assert(state.response_body_bytes_seen == 3 && state.response_body_truncated && !raw_appends);
    buffer.last = NULL;
    assert(ngx_http_modsecurity_append_response_body_buffer(&r, &state, &conf, &buffer) == NGX_ERROR);
    buffer = (ngx_buf_t){.file_pos = 10, .file_last = 14, .in_file = 1};
    assert(ngx_http_modsecurity_append_response_body_buffer(&r, &state, &conf, &buffer) == NGX_ERROR);
    buffer.file = &buffer;
    assert(ngx_http_modsecurity_append_response_body_buffer(&r, &state, &conf, &buffer) == NGX_OK);
    assert(state.response_body_bytes_seen == 7 && !file_appends);
    buffer.file_pos = -1;
    assert(ngx_http_modsecurity_append_response_body_buffer(&r, &state, &conf, &buffer) == NGX_ERROR);
    buffer = (ngx_buf_t){.pos = payload, .last = payload + 3, .memory = 1};
    state.response_body_encoded = 0;
    assert(ngx_http_modsecurity_append_response_body_buffer(&r, &state, &conf, &buffer) == NGX_OK);
    assert(raw_appends == 1);
    assert(!finalized);
    return 0;
}
"""


def function(path, name):
    """Extract the actual production function, not a copied implementation."""
    source = path.read_text()
    match = re.search(r"(?m)^(?:static )?(?:ngx_inline )?(?:const )?\w+(?: \*)?\n"
                      + re.escape(name) + r"\(.*?^}", source, re.S | re.M)
    if not match:
        raise ValueError(f"{path}: missing function {name}")
    return match.group()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[2])
    args = parser.parse_args()
    src = args.root / "connectors/nginx/src"
    common = src / "ngx_http_modsecurity_common.h"
    access = src / "ngx_http_modsecurity_access.c"
    header = src / "ngx_http_modsecurity_header_filter.c"
    body = src / "ngx_http_modsecurity_body_filter.c"
    selected = [
        (common, "ngx_http_modsecurity_next_header"),
        (common, "ngx_http_modsecurity_original_method"),
        (access, "ngx_http_modsecurity_request_read"),
        (access, "ngx_http_modsecurity_request_terminal_status"),
        (access, "ngx_http_modsecurity_body_refused"),
        (access, "ngx_http_modsecurity_request_body_start"),
        (access, "ngx_http_modsecurity_process_request_body"),
        (header, "ngx_http_modsecurity_is_compression_coding"),
        (header, "ngx_http_modsecurity_contains_compression_coding"),
        (header, "ngx_http_modsecurity_response_encoding"),
        (header, "ngx_http_modsecurity_forward_headers"),
        (body, "ngx_http_modsecurity_append_response_body_buffer"),
    ]
    content = PRELUDE + "\n".join(function(path, name) for path, name in selected) + TESTS
    with tempfile.TemporaryDirectory(prefix="nginx-v105-") as tmp:
        fixture = Path(tmp) / "fixture.c"
        binary = Path(tmp) / "fixture"
        fixture.write_text(content)
        subprocess.run([os.environ.get("CC", "cc"), "-std=c17", "-Wall", "-Wextra",
                        "-Werror", str(fixture), "-o", str(binary)], check=True)
        subprocess.run([str(binary)], check=True)
    print("NGINX v1.0.5 C fixture passed (stubbed host, no runtime claim)")


if __name__ == "__main__":
    main()
