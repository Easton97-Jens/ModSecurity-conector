/* SPDX-License-Identifier: Apache-2.0 */
#include "metadata.h"

static const msconnector_lighttpd_adapter_metadata lighttpd_metadata = {
    {
        "lighttpd native ModSecurity connector module",
        "repository-owned",
        "not applicable",
        "not applicable",
        "native module source",
        "not separately declared"
    },
    {
        MSCONNECTOR_CAPABILITY_CONNECTION_METADATA |
            MSCONNECTOR_CAPABILITY_REQUEST_HEADERS |
            MSCONNECTOR_CAPABILITY_RESPONSE_HEADERS |
            MSCONNECTOR_CAPABILITY_CUSTOM_TRANSACTION_ID,
        "lighttpd",
        "patched-native-lighttpd",
        "lighttpd",
        "The patched lighttpd core and native module expose request and HTTP/1 identity response entity hooks. Matching host evidence is required before runtime qualification."
    },
    "lighttpd",
    "lighttpd",
    "repository-local-native-module",
    "connectors/lighttpd",
    "native lighttpd module compiled with the matched patched host and linked to libModSecurity; runtime capabilities require matching host evidence",
    "link_verified",
    "minimal_runtime_smoke",
    "partial_runtime_path"
};

msconnector_origin msconnector_lighttpd_adapter_origin(void) {
    return lighttpd_metadata.origin;
}

const msconnector_lighttpd_adapter_metadata *msconnector_lighttpd_adapter_metadata_get(void) {
    return &lighttpd_metadata;
}
