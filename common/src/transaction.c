/* SPDX-License-Identifier: Apache-2.0 */
#include "msconnector/transaction.h"
#include "msconnector/block_statuses.h"
#include "msconnector/http_status.h"

static msconnector_decision_kind kind_from_status(enum msconnector_status status)
{
    switch (status) {
    case MSCONNECTOR_STATUS_BLOCKED:
        return MSCONNECTOR_DECISION_KIND_DENY;
    case MSCONNECTOR_STATUS_ERROR:
        return MSCONNECTOR_DECISION_KIND_ERROR;
    case MSCONNECTOR_STATUS_UNSUPPORTED:
        return MSCONNECTOR_DECISION_KIND_UNSUPPORTED;
    case MSCONNECTOR_STATUS_OK:
    default:
        return MSCONNECTOR_DECISION_KIND_ALLOW;
    }
}

static void decision_constructor_init(msconnector_decision *decision)
{
    if (decision == 0) {
        return;
    }
    decision->kind = MSCONNECTOR_DECISION_KIND_ALLOW;
    decision->status = MSCONNECTOR_STATUS_OK;
    decision->phase = MSCONNECTOR_PHASE_CONNECTION;
    decision->http_status = 0;
    decision->redirect_url = 0;
    decision->rule_id = 0;
    decision->reason = 0;
    decision->log_message = 0;
    decision->disruptive = 0;
    decision->body_limit = 0;
    decision->late_intervention = 0;
    decision->intervention = msconnector_intervention_none();
}

/* Status, kind and HTTP status of one decision never contradict each other:
 * a technical error stays an error, a disruptive intervention always blocks,
 * and every blocking outcome carries a usable HTTP status. */
static void apply_status(msconnector_decision *decision)
{
    switch (decision->status) {
    case MSCONNECTOR_STATUS_BLOCKED:
        decision->disruptive = 1;
        decision->http_status = MSCONNECTOR_DEFAULT_BLOCK_STATUS;
        break;
    case MSCONNECTOR_STATUS_ERROR:
        decision->disruptive = 1;
        decision->http_status = MSCONNECTOR_DEFAULT_ERROR_STATUS;
        break;
    case MSCONNECTOR_STATUS_UNSUPPORTED:
        decision->http_status = MSCONNECTOR_DEFAULT_UNSUPPORTED_STATUS;
        break;
    case MSCONNECTOR_STATUS_OK:
    default:
        break;
    }
}

static void apply_disruptive_intervention(msconnector_decision *decision)
{
    const char *url = decision->intervention.redirect_url;
    const int status = decision->intervention.status;

    decision->disruptive = 1;
    if (decision->status == MSCONNECTOR_STATUS_ERROR) {
        decision->http_status = msconnector_http_status_is_error(status) ?
            status : MSCONNECTOR_DEFAULT_ERROR_STATUS;
        return;
    }
    decision->status = MSCONNECTOR_STATUS_BLOCKED;
    if (msconnector_intervention_has_redirect_url(url)) {
        decision->kind = MSCONNECTOR_DECISION_KIND_REDIRECT;
        decision->http_status = msconnector_intervention_redirect_status(status);
        decision->redirect_url = url;
    } else {
        decision->kind = MSCONNECTOR_DECISION_KIND_DENY;
        decision->http_status = msconnector_block_status_normalize(status);
    }
}

msconnector_decision msconnector_decision_make(
    enum msconnector_status status,
    msconnector_intervention intervention,
    const char *rule_id,
    const char *reason)
{
    msconnector_decision decision;

    decision_constructor_init(&decision);
    decision.status = status;
    decision.kind = kind_from_status(status);
    decision.phase = MSCONNECTOR_PHASE_CONNECTION;
    decision.rule_id = rule_id;
    decision.reason = reason;
    decision.log_message = intervention.log_message;
    decision.intervention = intervention;
    if (msconnector_intervention_is_disruptive(&intervention)) {
        apply_disruptive_intervention(&decision);
    } else {
        apply_status(&decision);
    }
    return decision;
}

msconnector_decision msconnector_decision_allow(const char *rule_id, const char *reason)
{
    msconnector_decision decision;

    decision_constructor_init(&decision);
    decision.rule_id = rule_id;
    decision.reason = reason;
    return decision;
}

msconnector_decision msconnector_decision_block(int http_status, const char *rule_id, const char *reason)
{
    msconnector_decision decision;

    decision_constructor_init(&decision);
    decision.kind = MSCONNECTOR_DECISION_KIND_DENY;
    decision.status = MSCONNECTOR_STATUS_BLOCKED;
    decision.http_status = msconnector_block_status_normalize(http_status);
    decision.rule_id = rule_id;
    decision.reason = reason;
    decision.disruptive = 1;
    decision.intervention = msconnector_intervention_make(1, decision.http_status, 0, reason);
    return decision;
}
