/* SPDX-License-Identifier: Apache-2.0 */
#include "profile_registry.h"

#include <string.h>

static const msconnector_transaction_profile profiles[] = {
    {MSCONNECTOR_PROFILE_APACHE, "apache", "apache", "native-httpd-module",
        MSCONNECTOR_TRANSACTION_PHASE_MASK_ALL, 0U, 0, 1},
    {MSCONNECTOR_PROFILE_NGINX, "nginx", "nginx", "native-nginx-http-module",
        MSCONNECTOR_TRANSACTION_PHASE_MASK_ALL, 0U, 0, 1},
    {MSCONNECTOR_PROFILE_HAPROXY_HTX, "haproxy-htx", "haproxy", "htx-filter",
        MSCONNECTOR_TRANSACTION_PHASE_MASK_ALL, 0U, 0, 1},
    {MSCONNECTOR_PROFILE_LIGHTTPD_PATCHED, "lighttpd-patched", "lighttpd",
        "patched-native-lighttpd", MSCONNECTOR_TRANSACTION_PHASE_MASK_ALL, 0U, 1, 1}
};

static int equal_text(const char *left, const char *right) {
    return left != NULL && right != NULL && strcmp(left, right) == 0;
}

const msconnector_transaction_profile *
msconnector_profile_registry_all(size_t *count) {
    if (count != NULL) {
        *count = sizeof(profiles) / sizeof(profiles[0]);
    }
    return profiles;
}

const msconnector_transaction_profile *
msconnector_profile_registry_find(const char *profile_name) {
    if (profile_name == NULL || profile_name[0] == '\0') {
        return NULL;
    }
    for (size_t index = 0U; index < sizeof(profiles) / sizeof(profiles[0]); ++index) {
        if (equal_text(profiles[index].profile_name, profile_name)) {
            return &profiles[index];
        }
    }
    return NULL;
}

const msconnector_transaction_profile *
msconnector_profile_registry_find_route(const char *connector_id,
    const char *host_adapter_id) {
    if (connector_id == NULL || connector_id[0] == '\0' ||
        host_adapter_id == NULL || host_adapter_id[0] == '\0') {
        return NULL;
    }
    for (size_t index = 0U; index < sizeof(profiles) / sizeof(profiles[0]); ++index) {
        if (equal_text(profiles[index].connector_id, connector_id) &&
            equal_text(profiles[index].host_adapter_id, host_adapter_id)) {
            return &profiles[index];
        }
    }
    return NULL;
}
