/* SPDX-License-Identifier: Apache-2.0 */
/*
 * Holds the request body until Phase 2 is decided.
 */
#ifndef MSC_REQUEST_HOLD_H
#define MSC_REQUEST_HOLD_H

#include "mod_security3.h"

/* Register the input filter that hands the held body to the handler. */
void msc_register_request_hold(void);

/*
 * Read the whole request body through the input chain, so that Phase 2 is
 * decided before a handler runs. Returns DECLINED when the handler may run.
 * Any other value ends the request without a handler: an HTTP status, or
 * AP_FILTER_ERROR when the response was already sent.
 */
int msc_hold_request_body(const msc_t *msr, request_rec *r);

#endif /* MSC_REQUEST_HOLD_H */
