/* SPDX-License-Identifier: Apache-2.0 */
#include "metadata.h"

static const msconnector_haproxy_adapter_metadata haproxy_metadata = {
    {
        "HAProxy native HTX filter",
        "repository-owned",
        "not applicable",
        "not applicable",
        "repository source",
        "not separately declared"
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
        "native-htx-filter",
        "HAProxy",
        "The native HTX filter is compiled into a patched HAProxy host. Capability and intervention results require matching host evidence."
    },
    "haproxy",
    "HAProxy",
    "repository-local-native-htx-filter",
    "connectors/haproxy",
    "HAProxy native HTX filter linked to libModSecurity; source and build presence do not establish host runtime qualification",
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
