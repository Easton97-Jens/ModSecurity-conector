/* SPDX-License-Identifier: Apache-2.0 */
#include "msconnector/request_mapper_contract.h"
#include "msconnector/headers.h"
#include "msconnector/limits.h"

#include <stdio.h>

static void set_error(char *error, size_t error_len, const char *message) { if (error != 0 && error_len > 0U) { (void)snprintf(error, error_len, "%s", message); } }
static int valid_req(msconnector_mapper_requirement value) { return value >= MSCONNECTOR_MAPPER_REQUIRED && value <= MSCONNECTOR_MAPPER_UNSUPPORTED; }
static int missing_string(const char *value) { return value == 0 || value[0] == '\0'; }
/* A field the contract declares unsupported must stay empty, so a mapper cannot
 * hand over a value that its host never promised. */
static int unexpected_string(msconnector_mapper_requirement requirement, const char *value) {
    return requirement == MSCONNECTOR_MAPPER_UNSUPPORTED && !missing_string(value);
}

void msconnector_request_mapper_contract_init(msconnector_request_mapper_contract *contract) {
    if (contract == 0) { return; }
    contract->method = MSCONNECTOR_MAPPER_REQUIRED;
    contract->uri = MSCONNECTOR_MAPPER_REQUIRED;
    contract->http_version = MSCONNECTOR_MAPPER_OPTIONAL;
    contract->hostname = MSCONNECTOR_MAPPER_OPTIONAL;
    contract->client_endpoint = MSCONNECTOR_MAPPER_REQUIRED;
    contract->server_endpoint = MSCONNECTOR_MAPPER_REQUIRED;
    contract->headers = MSCONNECTOR_MAPPER_REQUIRED;
    contract->request_body = MSCONNECTOR_MAPPER_OPTIONAL;
    contract->max_header_count = MSCONNECTOR_MAX_HEADER_COUNT;
}

int msconnector_request_mapper_contract_validate(const msconnector_request_mapper_contract *contract, char *error, size_t error_len) {
    if (contract == 0) { set_error(error, error_len, "missing contract"); return 0; }
    if (!valid_req(contract->method) || !valid_req(contract->uri) || !valid_req(contract->http_version) || !valid_req(contract->hostname) || !valid_req(contract->client_endpoint) || !valid_req(contract->server_endpoint) || !valid_req(contract->headers) || !valid_req(contract->request_body)) { set_error(error, error_len, "invalid requirement"); return 0; }
    if (contract->method != MSCONNECTOR_MAPPER_REQUIRED) { set_error(error, error_len, "method must be required"); return 0; }
    if (contract->uri != MSCONNECTOR_MAPPER_REQUIRED) { set_error(error, error_len, "uri must be required"); return 0; }
    if (contract->headers != MSCONNECTOR_MAPPER_REQUIRED) { set_error(error, error_len, "headers must be required"); return 0; }
    return 1;
}

/* Returns the message for the first filled field that is unsupported, or 0. */
static const char *find_unsupported_field(const msconnector_request_mapper_contract *contract, const msconnector_request *request) {
    if (unexpected_string(contract->http_version, request->http_version)) { return "http_version unsupported"; }
    if (unexpected_string(contract->hostname, request->hostname)) { return "hostname unsupported"; }
    if (unexpected_string(contract->client_endpoint, request->client.address)) { return "client endpoint unsupported"; }
    if (unexpected_string(contract->server_endpoint, request->server.address)) { return "server endpoint unsupported"; }
    return 0;
}

int msconnector_request_mapper_validate_output(const msconnector_request_mapper_contract *contract, const msconnector_request *request, char *error, size_t error_len) {
    const char *unsupported;

    if (!msconnector_request_mapper_contract_validate(contract, error, error_len)) { return 0; }
    if (request == 0) { set_error(error, error_len, "missing request"); return 0; }
    if (contract->method == MSCONNECTOR_MAPPER_REQUIRED && missing_string(request->method)) { set_error(error, error_len, "missing method"); return 0; }
    if (contract->uri == MSCONNECTOR_MAPPER_REQUIRED && missing_string(request->uri)) { set_error(error, error_len, "missing uri"); return 0; }
    if (contract->http_version == MSCONNECTOR_MAPPER_REQUIRED && missing_string(request->http_version)) { set_error(error, error_len, "missing http_version"); return 0; }
    if (contract->hostname == MSCONNECTOR_MAPPER_REQUIRED && missing_string(request->hostname)) { set_error(error, error_len, "missing hostname"); return 0; }
    if (contract->client_endpoint == MSCONNECTOR_MAPPER_REQUIRED && missing_string(request->client.address)) { set_error(error, error_len, "missing client endpoint"); return 0; }
    if (contract->server_endpoint == MSCONNECTOR_MAPPER_REQUIRED && missing_string(request->server.address)) { set_error(error, error_len, "missing server endpoint"); return 0; }
    if (contract->headers == MSCONNECTOR_MAPPER_REQUIRED && request->header_count > 0U && request->headers == 0) { set_error(error, error_len, "missing headers"); return 0; }
    unsupported = find_unsupported_field(contract, request);
    if (unsupported != 0) { set_error(error, error_len, unsupported); return 0; }
    if (request->header_count > contract->max_header_count) { set_error(error, error_len, "too many headers"); return 0; }
    if (!msconnector_headers_are_nul_free(request->headers, request->header_count)) { set_error(error, error_len, "header contains a NUL byte"); return 0; }
    if (contract->request_body == MSCONNECTOR_MAPPER_UNSUPPORTED && request->body.size > 0U) { set_error(error, error_len, "body unsupported"); return 0; }
    if (request->body.size > 0U && request->body.data == 0) { set_error(error, error_len, "missing body data"); return 0; }
    return 1;
}
