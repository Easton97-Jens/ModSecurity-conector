/* SPDX-License-Identifier: Apache-2.0 */
#include "connectors/lighttpd/src/lighttpd_bridge.h"

#include <string.h>

const char *msconnector_lighttpd_bridge_starter_kind(void) {
    return "decision-service-bridge-starter";
}

msconnector_capabilities msconnector_lighttpd_bridge_starter_capabilities(void) {
    msconnector_capabilities capabilities;
    capabilities.flags = MSCONNECTOR_CAPABILITY_NONE;
    capabilities.connector_name = "lighttpd bridge starter";
    capabilities.connector_version = "legacy-bridge-starter";
    capabilities.server_family = "lighttpd";
    capabilities.notes = "local decision-service bridge starter only; no lighttpd traffic, FastCGI/SCGI protocol, or libmodsecurity runtime integration";
    return capabilities;
}

msconnector_request msconnector_lighttpd_bridge_make_probe_request(
    const char *method,
    const char *uri) {
    msconnector_request request;
    memset(&request, 0, sizeof(request));
    request.method = method;
    request.uri = uri;
    request.http_version = "HTTP/1.1";
    request.hostname = "localhost";
    return request;
}

msconnector_lighttpd_bridge_decision msconnector_lighttpd_bridge_evaluate_probe(
    const msconnector_request *request) {
    msconnector_lighttpd_bridge_decision decision;

    if (request == 0 || request->method == 0 || request->uri == 0) {
        return msconnector_decision_make(
            MSCONNECTOR_STATUS_ERROR,
            msconnector_intervention_none(),
            0,
            "invalid local probe request");
    }

    decision = msconnector_decision_make(
        MSCONNECTOR_STATUS_BLOCKED,
        msconnector_intervention_none(),
        0,
        "blocked: bridge starter has no lighttpd runtime hook, FastCGI/SCGI protocol adapter, or libmodsecurity integration");
    return decision;
}
