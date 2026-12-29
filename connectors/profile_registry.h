/* SPDX-License-Identifier: Apache-2.0 */
#ifndef MSCONNECTOR_PROFILE_REGISTRY_H
#define MSCONNECTOR_PROFILE_REGISTRY_H

#include <stddef.h>

#include "msconnector/transaction_contract.h"

#ifdef __cplusplus
extern "C" {
#endif

typedef enum msconnector_profile_id {
    MSCONNECTOR_PROFILE_UNKNOWN = 0,
    MSCONNECTOR_PROFILE_APACHE = 1,
    MSCONNECTOR_PROFILE_NGINX = 2,
    MSCONNECTOR_PROFILE_HAPROXY_HTX = 3,
    /* Value 4 is reserved for the retired transport. */
    MSCONNECTOR_PROFILE_ENVOY_EXT_AUTHZ = 5,
    MSCONNECTOR_PROFILE_ENVOY_EXT_PROC = 6,
    MSCONNECTOR_PROFILE_TRAEFIK_FORWARDAUTH = 7,
    MSCONNECTOR_PROFILE_TRAEFIK_NATIVE_UDS = 8,
    MSCONNECTOR_PROFILE_LIGHTTPD_STOCK = 9,
    MSCONNECTOR_PROFILE_LIGHTTPD_PATCHED = 10
} msconnector_profile_id;

const msconnector_transaction_profile *
msconnector_profile_registry_all(size_t *count);
const msconnector_transaction_profile *
msconnector_profile_registry_find(const char *profile_name);
const msconnector_transaction_profile *
msconnector_profile_registry_find_route(const char *connector_id,
    const char *host_adapter_id);

#ifdef __cplusplus
}
#endif

#endif
