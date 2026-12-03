/* SPDX-License-Identifier: Apache-2.0 */
#include "msconnector/decision_action.h"

const char *msconnector_decision_action_name(msconnector_decision_action action) {
    switch (action) {
    case MSCONNECTOR_DECISION_ACTION_ALLOW:
        return "allow";
    case MSCONNECTOR_DECISION_ACTION_DENY:
        return "deny";
    case MSCONNECTOR_DECISION_ACTION_REDIRECT:
        return "redirect";
    case MSCONNECTOR_DECISION_ACTION_DROP:
        return "drop";
    case MSCONNECTOR_DECISION_ACTION_LOG_ONLY:
        return "log_only";
    case MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION:
        return "abort_connection";
    case MSCONNECTOR_DECISION_ACTION_STREAM_RESET:
        return "stream_reset";
    case MSCONNECTOR_DECISION_ACTION_ERROR:
        return "error";
    case MSCONNECTOR_DECISION_ACTION_UNSUPPORTED:
        return "unsupported";
    case MSCONNECTOR_DECISION_ACTION_RATE_LIMIT:
        return "rate_limit";
    default:
        return "unknown";
    }
}

msconnector_decision_action msconnector_decision_action_from_decision(
    const msconnector_decision *decision) {
    /* Missing/invalid decisions are technical failures, never a successful
     * observation-only fallback. Error status takes precedence over stale
     * kind/disruptive fields left by an earlier rule decision. */
    if (decision == 0 || decision->status == MSCONNECTOR_STATUS_ERROR) {
        return MSCONNECTOR_DECISION_ACTION_ERROR;
    }
    switch (decision->kind) {
    case MSCONNECTOR_DECISION_KIND_ALLOW:
        return MSCONNECTOR_DECISION_ACTION_ALLOW;
    case MSCONNECTOR_DECISION_KIND_LOG_ONLY:
        return MSCONNECTOR_DECISION_ACTION_LOG_ONLY;
    case MSCONNECTOR_DECISION_KIND_DENY:
        return decision->http_status == 429 ? MSCONNECTOR_DECISION_ACTION_RATE_LIMIT :
            MSCONNECTOR_DECISION_ACTION_DENY;
    case MSCONNECTOR_DECISION_KIND_REDIRECT:
        return MSCONNECTOR_DECISION_ACTION_REDIRECT;
    case MSCONNECTOR_DECISION_KIND_DROP:
        return MSCONNECTOR_DECISION_ACTION_DROP;
    case MSCONNECTOR_DECISION_KIND_CONNECTION_ABORT:
        return MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION;
    case MSCONNECTOR_DECISION_KIND_ERROR:
        return MSCONNECTOR_DECISION_ACTION_ERROR;
    case MSCONNECTOR_DECISION_KIND_UNSUPPORTED:
        return MSCONNECTOR_DECISION_ACTION_UNSUPPORTED;
    default:
        return MSCONNECTOR_DECISION_ACTION_ERROR;
    }
}

int msconnector_decision_action_is_disruptive(msconnector_decision_action action) {
    return action == MSCONNECTOR_DECISION_ACTION_DENY ||
        action == MSCONNECTOR_DECISION_ACTION_RATE_LIMIT ||
        action == MSCONNECTOR_DECISION_ACTION_REDIRECT ||
        action == MSCONNECTOR_DECISION_ACTION_DROP ||
        action == MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION ||
        action == MSCONNECTOR_DECISION_ACTION_STREAM_RESET ||
        action == MSCONNECTOR_DECISION_ACTION_ERROR;
}
