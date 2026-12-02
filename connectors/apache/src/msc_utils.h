/*
 * SPDX-License-Identifier: Apache-2.0
 *
 * Derived from ModSecurity-apache
 * (https://github.com/owasp-modsecurity/ModSecurity-apache) and modified for
 * ModSecurity-conector. Upstream notices below are retained; see
 * licenses/apache/ORIGIN.md and connectors/apache/SOURCE_MAP.json.
 */

#include <modsecurity/modsecurity.h>
#include <modsecurity/rules.h>
#include <modsecurity/intervention.h>

#include "http_core.h"
#include "http_request.h"
#include "httpd.h"
#include "ap_release.h"

#include <apr_general.h>
#include <apr_optional.h>

#ifndef _SRC_MSC_UTILS__
#define _SRC_MSC_UTILS__

#include "mod_security3.h"


apr_status_t msc_cleanup_request_transaction(void *data);
void msc_discard_response_brigade(msc_t *msr);

apr_status_t send_error_bucket(const msc_t *msr, ap_filter_t *f, int status);


#endif  /* _SRC_MSC_UTILS__ */
