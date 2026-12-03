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

#ifndef _SRC_MSC_FILTERS__
#define _SRC_MSC_FILTERS__

#include "mod_security3.h"

apr_status_t output_filter(ap_filter_t *f, apr_bucket_brigade *bb_in);

apr_status_t phase4_terminal_guard_filter(ap_filter_t *f,
        apr_bucket_brigade *bb_in);

apr_status_t input_filter(ap_filter_t *f, apr_bucket_brigade *bb_out,
        ap_input_mode_t mode, apr_read_type_e block, apr_off_t nbytes);

#endif  /* _SRC_MSC_FILTERS__ */
