/* SPDX-License-Identifier: Apache-2.0 */
#ifndef MSCONNECTOR_INTERVENTION_H
#define MSCONNECTOR_INTERVENTION_H

#include "msconnector/phase.h"

#ifdef __cplusplus
extern "C" {
#endif

/* libModSecurity identifies SecRequestBodyLimitAction Reject with this exact
 * P2 intervention shape.  Keep the signature shared so native host adapters
 * do not mistake this valid, rule-ID-free limit result for an invalid engine
 * response. */
#define MSCONNECTOR_REQUEST_BODY_LIMIT_REJECTION_LOG \
    "Request body limit is marked to reject the request"

#define MSCONNECTOR_RESPONSE_BODY_LIMIT_REJECTION_LOG \
    "Response body limit is marked to reject the request"

typedef struct msconnector_intervention {
    int disruptive;
    int status;
    const char *redirect_url;
    const char *log_message;
} msconnector_intervention;

msconnector_intervention msconnector_intervention_make(
    int disruptive,
    int status,
    const char *redirect_url,
    const char *log_message);
msconnector_intervention msconnector_intervention_none(void);
int msconnector_intervention_is_disruptive(const msconnector_intervention *intervention);

/* A native redirect is meaningful only with a nonempty URL.  Keep this
 * distinction shared so adapters do not turn an empty engine-owned buffer
 * into a host redirect. */
int msconnector_intervention_has_redirect_url(const char *redirect_url);

/* Status for a redirect with a target. 300, 304, 305 and 306 do not make a
 * client follow Location, so they become 302 like any status outside 3xx. */
static inline int msconnector_intervention_redirect_status(int status)
{
    const int follows_location = status >= 301 && status <= 399 &&
        !(status >= 304 && status <= 306);

    return follows_location ? status : 302;
}

/* Both body-limit predicates match one exact native shape: a normalized
 * disruptive flag of 1 and no URL pointer at all. An empty URL is not part of
 * that shape and leaves the intervention to ordinary rule validation. */

/* Returns true only for libModSecurity's exact P2 request-body-limit reject
 * signature.  This deliberately does not broaden ordinary rule-ID validation
 * for other disruptive interventions. */
int msconnector_intervention_is_request_body_limit_rejection(
    enum msconnector_phase phase,
    const msconnector_intervention *intervention);

/* Supported native response appends do not evaluate response rules. A native
 * Reject is therefore identifiable only at that explicit append boundary,
 * before EOS, with its rule-ID-free disruptive 403 shape. Log prose is not
 * part of this contract. Other interventions retain normal rule validation. */
int msconnector_intervention_is_response_body_limit_rejection(
    enum msconnector_phase phase,
    const msconnector_intervention *intervention,
    const char *rule_id,
    int response_append_active,
    int response_body_eos);

/* Map one disruptive native intervention onto the canonical host status.
 * Redirects retain a status that follows Location or use 302; status-only interventions
 * retain an allowed blocking status or use the selected default block status.
 * URL syntax/ownership remains the adapter's responsibility. */
int msconnector_intervention_normalize_status(const char *redirect_url,
    int requested_status, int default_block_status);

#ifdef __cplusplus
}
#endif

#endif
