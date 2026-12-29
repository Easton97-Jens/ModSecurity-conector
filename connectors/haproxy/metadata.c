/* SPDX-License-Identifier: Apache-2.0 */
#include "metadata.h"

static const msconnector_haproxy_adapter_metadata haproxy_metadata = {
    {
        "HAProxy repository native HTX filter",
        "repository-owned",
        "not applicable",
        "not applicable",
        "repository source",
        "not selected"
    },
    {
        MSCONNECTOR_CAPABILITY_CONNECTION_METADATA |
            MSCONNECTOR_CAPABILITY_REQUEST_HEADERS |
            MSCONNECTOR_CAPABILITY_REQUEST_BODY_BUFFERED |
            MSCONNECTOR_CAPABILITY_RESPONSE_HEADERS |
            MSCONNECTOR_CAPABILITY_AUDIT_LOG_ARTIFACTS |
            MSCONNECTOR_CAPABILITY_ERROR_LOG_ARTIFACTS |
            MSCONNECTOR_CAPABILITY_CUSTOM_TRANSACTION_ID,
        "haproxy",
        "haproxy-native-htx-filter",
        "HAProxy",
        "The active haproxy-htx route embeds the Rust DirectEngine/native SDK WAF. Shared C binding and HTX overlay sources remain references. Source declarations and builds do not prove current complete host acceptance."
    },
    "haproxy",
    "HAProxy",
    "haproxy-native-htx-filter",
    "connectors/haproxy",
    "Native HAProxy HTX callbacks with a Rust-owned libmodsecurity transaction; metadata and reference self-tests are non-runtime",
    "implemented_not_asserted",
    "implemented_not_asserted",
    "requires_runtime_evidence"
};

msconnector_origin msconnector_haproxy_adapter_origin(void) {
    return haproxy_metadata.origin;
}

const msconnector_capabilities *msconnector_haproxy_adapter_capabilities(void) {
    return &haproxy_metadata.capabilities;
}

const msconnector_haproxy_adapter_metadata *msconnector_haproxy_adapter_metadata_get(void) {
    return &haproxy_metadata;
}
