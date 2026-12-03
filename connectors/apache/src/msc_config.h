/*
 * SPDX-License-Identifier: Apache-2.0
 *
 * Derived from ModSecurity-apache
 * (https://github.com/owasp-modsecurity/ModSecurity-apache) and modified for
 * ModSecurity-conector. Upstream notices below are retained; see
 * licenses/apache/ORIGIN.md and connectors/apache/SOURCE_MAP.json.
 */

#ifndef _SRC_MSC_CONFIG__
#define _SRC_MSC_CONFIG__

#include "msconnector/config.h"

/* Apache can use its base directory configuration without a merge. Resolve
 * the runtime default without replacing the unset value needed by inheritance. */
static inline enum msconnector_phase4_mode msc_config_effective_phase4_mode(
    const msconnector_config *config)
{
    return config->phase4_mode == MSCONNECTOR_PHASE4_MODE_UNSET
        ? MSCONNECTOR_DEFAULT_PHASE4_MODE : config->phase4_mode;
}

void *msc_hook_create_config_directory(apr_pool_t *mp, char *path);

void *msc_hook_merge_config_directory(apr_pool_t *mp, void *parent,
    void *child);



#endif  /* _SRC_MSC_CONFIG__ */
