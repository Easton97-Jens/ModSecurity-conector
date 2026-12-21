// SPDX-License-Identifier: Apache-2.0
//! Port of `common/include/msconnector/event_protocol.h` (header-only; the
//! C functions are `static inline`).
//!
//! A metadata-only, idempotent view of an event shared by JSONL and the
//! integrity hash. It never changes byte counts, timestamps, HTTP status
//! observations, EOS, commitment or transport flags. Validate the original
//! event before writing this view so normalization cannot conceal invalid
//! or oversized source fields. Unknown application events are preserved,
//! not reclassified as WAF events.
//!
//! Mapping decisions:
//! - The in-place C helpers take `&mut Event`; [`view`] returns the view as
//!   a new event (`None` for a missing source, C return 0).
//! - String comparisons are exact. C compares with `strcmp`, which stops at
//!   a NUL byte; a value with a NUL therefore matches nothing here (crate NUL
//!   policy). Such an event is rejected by [`crate::event::write_json_ex`]
//!   anyway.

use crate::event::{self, Event};
use crate::http_status;
use crate::phase::Phase;
use crate::status::Status;

/// `MSCONN_EVENT_PHASE4_HARD_ABORT`.
pub const PHASE4_HARD_ABORT: &str = "MSCONN_EVENT_PHASE4_HARD_ABORT";
/// `MSCONN_EVENT_PHASE4_STREAM_RESET`.
pub const PHASE4_STREAM_RESET: &str = "MSCONN_EVENT_PHASE4_STREAM_RESET";
/// `MSCONN_EVENT_ENGINE_DECISION`.
pub const ENGINE_DECISION: &str = "MSCONN_EVENT_ENGINE_DECISION";
/// `MSCONNECTOR_EVENT_ACTION_ABORT`.
pub const ACTION_ABORT: &str = "abort_connection";
/// The non-disruptive rule match id (a literal in the C header).
const RULE_MATCHED: &str = "MSCONN_EVENT_RULE_MATCHED";

/// `msconnector_event_protocol_equal`: both present and equal.
#[must_use]
pub fn equal(left: Option<&str>, right: Option<&str>) -> bool {
    matches!((left, right), (Some(left), Some(right)) if left == right)
}

/// `msconnector_event_protocol_has_observation`: a transport result other
/// than missing, empty or the explicit `"not_observable"` marker.
#[must_use]
pub fn has_observation(event: &Event<'_>) -> bool {
    let result = event.http.transport_result;
    result.is_some_and(|r| !r.is_empty()) && !equal(result, Some("not_observable"))
}

/// `msconnector_event_protocol_action`: canonical action names (`pass` →
/// `allow`, `abort`/`connection_abort` → [`ACTION_ABORT`]); others unchanged.
#[must_use]
pub fn action(action: Option<&str>) -> Option<&str> {
    if equal(action, Some("pass")) {
        Some("allow")
    } else if equal(action, Some("abort")) || equal(action, Some("connection_abort")) {
        Some(ACTION_ABORT)
    } else {
        action
    }
}

/// `msconnector_event_protocol_error_name`: the event name of a technical
/// error id, `None` for other ids.
#[must_use]
pub fn error_name(id: Option<&str>) -> Option<&'static str> {
    match id? {
        event::ENGINE_TIMEOUT => Some("engine_timeout"),
        event::ENGINE_UNAVAILABLE => Some("engine_unavailable"),
        event::INVALID_ENGINE_RESPONSE => Some("invalid_engine_response"),
        event::PROTOCOL_ERROR => Some("protocol_error"),
        event::CONFIG_ERROR => Some("config_error"),
        event::RULE_PARSE_ERROR => Some("rule_parse_error"),
        event::INTERNAL_ERROR | event::CONNECTOR_ERROR => Some("connector_error"),
        event::CLIENT_CANCEL => Some("client_cancel"),
        event::UPSTREAM_DISCONNECT => Some("upstream_disconnect"),
        _ => None,
    }
}

/// `msconnector_event_protocol_rule_event`: ids of rule-driven events.
#[must_use]
pub fn rule_event(id: Option<&str>) -> bool {
    matches!(
        id,
        Some(
            event::REQUEST_BLOCKED
                | event::RESPONSE_BLOCKED
                | event::PHASE4_LATE_INTERVENTION
                | event::PHASE4_HARD_ABORT_AFTER_200
                | PHASE4_HARD_ABORT
                | PHASE4_STREAM_RESET
                | ENGINE_DECISION
        )
    )
}

/// `msconnector_event_protocol_known`: ids the view normalizes.
#[must_use]
pub fn known(id: Option<&str>, error_name: Option<&str>) -> bool {
    error_name.is_some()
        || rule_event(id)
        || matches!(
            id,
            Some(
                event::BODY_LIMIT
                    | event::UNSUPPORTED_CAPABILITY
                    | RULE_MATCHED
                    | event::CLIENT_CANCEL
                    | event::UPSTREAM_DISCONNECT
            )
        )
}

/// `msconnector_event_protocol_phase_event`: the event name of an
/// intervention in `phase`.
#[must_use]
pub fn phase_event(phase: Phase) -> &'static str {
    match phase {
        Phase::RequestHeaders => "phase1_intervention",
        Phase::RequestBody => "phase2_intervention",
        Phase::ResponseHeaders => "phase3_intervention",
        Phase::ResponseBody => "phase4_intervention",
        _ => "engine_decision",
    }
}

/// `msconnector_event_protocol_rule_view`: name a rule event by phase; an
/// unobserved one becomes an engine decision (requested action only); a
/// late phase-4 action is classified by what the host actually did.
pub fn rule_view(event: &mut Event<'_>) {
    let actual = event.decision.actual_action;
    let late = event.flags.late_intervention != 0
        || event.flags.response_committed != 0
        || event.flags.headers_sent != 0;

    event.meta.event = Some(phase_event(event.decision.phase));
    if !has_observation(event) {
        event.meta.event = Some("engine_decision");
        event.meta.message_id = Some(ENGINE_DECISION);
        event.decision.actual_action = Some("");
        event.decision.action = event.decision.requested_action;
        return;
    }
    if event.decision.phase != Phase::ResponseBody || !late {
        return;
    }
    if equal(actual, Some("log_only")) {
        event.meta.message_id = Some(event::PHASE4_LATE_INTERVENTION);
        if equal(event.flags.late_intervention_mode, Some("safe")) {
            event.decision.reason = Some("response_committed_safe");
        }
    } else if equal(actual, Some(ACTION_ABORT)) {
        event.meta.message_id = Some(if event.http.original_http_status == 200 {
            event::PHASE4_HARD_ABORT_AFTER_200
        } else {
            PHASE4_HARD_ABORT
        });
        if equal(event.flags.late_intervention_mode, Some("strict")) {
            event.decision.reason = Some("response_committed_strict");
        }
    } else if equal(actual, Some("stream_reset")) {
        event.meta.message_id = Some(PHASE4_STREAM_RESET);
    }
}

/// `msconnector_event_protocol_error_view`: a technical error named
/// `error_name`; without an observation only the requested action remains.
pub fn error_view<'a>(event: &mut Event<'a>, error_name: &'a str) {
    event.meta.event = Some(error_name);
    event.decision.status = Status::Error;
    event.decision.reason = Some(error_name);
    event.decision.requested_action = Some("error");
    event.decision.rule_id = Some("");
    if !has_observation(event) {
        event.decision.action = Some("error");
        event.decision.actual_action = Some("");
    }
}

/// `msconnector_event_protocol_decision_view`: dispatch on the error name
/// and the message id.
pub fn decision_view<'a>(event: &mut Event<'a>, error_name: Option<&'a str>) {
    let id = event.meta.message_id;

    if let Some(error_name) = error_name {
        error_view(event, error_name);
    } else if rule_event(id) {
        rule_view(event);
    } else if equal(id, Some(event::BODY_LIMIT)) {
        event.meta.event = Some("body_limit");
        event.decision.reason = Some(if event.decision.phase == Phase::ResponseBody {
            "response_body_limit_exceeded"
        } else {
            "request_body_limit_exceeded"
        });
    } else if equal(id, Some(event::UNSUPPORTED_CAPABILITY)) {
        event.meta.event = Some("unsupported_capability");
        event.decision.status = Status::Unsupported;
        event.decision.reason = event.meta.event;
    } else {
        event.meta.event = Some(if equal(id, Some(event::CLIENT_CANCEL)) {
            "client_cancel"
        } else {
            "upstream_disconnect"
        });
    }
}

/// `msconnector_event_protocol_observed_action_view`: without an
/// observation the action is the requested one; with one, a non-empty
/// actual action wins.
pub fn observed_action_view(event: &mut Event<'_>) {
    if !has_observation(event) {
        event.decision.actual_action = Some("");
        event.decision.action = event.decision.requested_action;
    } else if event.decision.actual_action.is_some_and(|a| !a.is_empty()) {
        event.decision.action = event.decision.actual_action;
    }
}

/// `msconnector_event_protocol_message_view`: message and level for the
/// (possibly reclassified) id, and the HTTP texts for a positive status.
pub fn message_view(event: &mut Event<'_>) {
    let id = event.meta.message_id;

    if equal(id, Some(ENGINE_DECISION)) {
        event.meta.message =
            Some("ModSecurity requested an intervention; host action is not observed.");
        event.meta.level = Some("warn");
    } else if equal(id, Some(PHASE4_HARD_ABORT)) {
        event.meta.message =
            Some("Phase 4 requested a connection abort after response commitment.");
        event.meta.level = Some("error");
    } else if equal(id, Some(PHASE4_STREAM_RESET)) {
        event.meta.message = Some("Phase 4 requested a stream reset after response commitment.");
        event.meta.level = Some("error");
    } else {
        event.meta.message = Some(event::default_message(id));
        event.meta.level = Some(event::default_level(id));
    }
    if event.http.http_status > 0 {
        event.http.http_reason_phrase = Some(http_status::reason_phrase(event.http.http_status));
        event.http.http_default_message =
            Some(http_status::default_message(event.http.http_status));
    }
}

/// `msconnector_event_protocol_view`: the normalized view of `source`.
/// Unknown ids are returned unchanged; a non-disruptive rule match only gets
/// its event name, message and level.
#[must_use]
pub fn view<'a>(source: Option<&Event<'a>>) -> Option<Event<'a>> {
    let mut out = *source?;
    let error = error_name(out.meta.message_id);
    if !known(out.meta.message_id, error) {
        return Some(out);
    }
    out.decision.action = action(out.decision.action);
    out.decision.requested_action = action(out.decision.requested_action);
    out.decision.actual_action = action(out.decision.actual_action);
    if equal(out.meta.message_id, Some(RULE_MATCHED)) {
        out.meta.event = Some("rule_match");
        out.meta.message = Some("Non-disruptive ModSecurity rule match observed.");
        out.meta.level = Some("info");
        return Some(out);
    }
    decision_view(&mut out, error);
    observed_action_view(&mut out);
    message_view(&mut out);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocked(phase: Phase, transport_result: Option<&str>) -> Event<'_> {
        let mut event = Event::new();
        event.meta.message_id = Some(event::RESPONSE_BLOCKED);
        event.decision.phase = phase;
        event.decision.action = Some("pass");
        event.decision.requested_action = Some("deny");
        event.decision.actual_action = Some("connection_abort");
        event.http.transport_result = transport_result;
        event
    }

    #[test]
    fn unobserved_rule_event_becomes_engine_decision() {
        let view = view(Some(&blocked(
            Phase::ResponseHeaders,
            Some("not_observable"),
        )))
        .expect("view");
        assert_eq!(view.meta.message_id, Some(ENGINE_DECISION));
        assert_eq!(view.meta.event, Some("engine_decision"));
        assert_eq!(view.decision.action, Some("deny"));
        assert_eq!(view.decision.actual_action, Some(""));
        assert_eq!(view.meta.level, Some("warn"));
    }

    #[test]
    fn late_phase4_abort_after_200_is_reclassified() {
        let mut source = blocked(Phase::ResponseBody, Some("connection_aborted"));
        source.flags.headers_sent = 1;
        source.http.original_http_status = 200;
        source.http.http_status = 403;
        source.flags.late_intervention_mode = Some("strict");
        let view = view(Some(&source)).expect("view");
        assert_eq!(
            view.meta.message_id,
            Some(event::PHASE4_HARD_ABORT_AFTER_200)
        );
        assert_eq!(view.meta.event, Some("phase4_intervention"));
        assert_eq!(view.decision.action, Some(ACTION_ABORT));
        assert_eq!(view.decision.reason, Some("response_committed_strict"));
        assert_eq!(view.meta.level, Some("error"));
        assert_eq!(
            view.http.http_reason_phrase,
            Some(http_status::reason_phrase(403))
        );
    }

    #[test]
    fn errors_unknown_ids_and_rule_matches() {
        let mut source = Event::new();
        source.meta.message_id = Some(event::INTERNAL_ERROR);
        source.decision.rule_id = Some("942100");
        let view = view(Some(&source)).expect("view");
        assert_eq!(view.meta.event, Some("connector_error"));
        assert_eq!(
            (view.decision.status, view.decision.rule_id),
            (Status::Error, Some(""))
        );
        assert_eq!(view.decision.action, Some("error"));

        source.meta.message_id = Some("APP_EVENT");
        source.decision.action = Some("pass");
        assert_eq!(super::view(Some(&source)), Some(source));

        source.meta.message_id = Some(RULE_MATCHED);
        let matched = super::view(Some(&source)).expect("view");
        assert_eq!(
            (matched.meta.event, matched.decision.action),
            (Some("rule_match"), Some("allow"))
        );
        assert_eq!(super::view(None), None);
    }

    #[test]
    fn nul_bytes_match_nothing() {
        assert!(!equal(Some("pass\0"), Some("pass")));
        assert_eq!(action(Some("pass\0")), Some("pass\0"));
        assert_eq!(error_name(Some("MSCONN_EVENT_ENGINE_TIMEOUT\0")), None);
    }
}
