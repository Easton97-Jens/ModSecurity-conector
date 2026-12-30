// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/decision.c`, `common/include/msconnector/decision.h`
//! and the decision constructors of `common/src/transaction.c`.
//!
//! The connector-neutral decision model: what the connector asks the host
//! to do (allow, log only, deny, redirect, drop, abort the connection) or
//! why it cannot decide (error, unsupported). String fields are borrowed.
//!
//! Mapping decisions:
//! - The C `set_*` functions re-initialize a caller struct and fill it; here
//!   they are constructors that return a new [`Decision`]
//!   ([`Decision::new`] is `msconnector_decision_set_allow`). Their C no-op
//!   for a NULL decision has no counterpart.
//! - The predicates take `Option<&Decision>`; `None` is a C NULL decision.
//! - `disruptive`, `body_limit` and `late_intervention` stay `i32`, because
//!   C compares them exactly (`body_limit == 1`, `disruptive != 0`).
//! - `kind`, `status` and `phase` are closed enums; the C `default` branch
//!   for out-of-range kinds is reachable through [`kind_name_raw`].
//! - [`to_event`] turns a disruptive decision into its event; allow and
//!   log-only decisions have none.
//!
//! C behaviour kept as is (the decision still blocks in each case):
//! - [`from_intervention`] and [`Decision::make`] treat any present redirect
//!   URL as a redirect, even an empty one; [`Decision::redirect`] then uses
//!   302 for a non-3xx status.
//! - [`Decision::block`] keeps any non-zero status; [`Decision::deny`]
//!   normalizes it with [`block_statuses::normalize`].
//!
//! Intended deviation from C (crate NUL policy): [`is_body_limit`] treats a
//! rule id that starts with a NUL (`"\0x"`) as present, as in
//! [`crate::intervention`]; C sees an empty id. The decision is then a
//! regular deny instead of a body-limit deny; both block.

use crate::block_statuses;
use crate::decision_action::{self, DecisionAction};
use crate::event::{self, Event};
use crate::http_status;
use crate::intervention::{self, Intervention};
use crate::phase::Phase;
use crate::status::Status;

/// `msconnector_decision_kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum DecisionKind {
    /// `MSCONNECTOR_DECISION_KIND_ALLOW`
    Allow = 0,
    /// `MSCONNECTOR_DECISION_KIND_LOG_ONLY`
    LogOnly = 1,
    /// `MSCONNECTOR_DECISION_KIND_DENY`
    Deny = 2,
    /// `MSCONNECTOR_DECISION_KIND_REDIRECT`
    Redirect = 3,
    /// `MSCONNECTOR_DECISION_KIND_DROP`
    Drop = 4,
    /// `MSCONNECTOR_DECISION_KIND_CONNECTION_ABORT`
    ConnectionAbort = 5,
    /// `MSCONNECTOR_DECISION_KIND_ERROR`
    Error = 6,
    /// `MSCONNECTOR_DECISION_KIND_UNSUPPORTED`
    Unsupported = 7,
}

impl DecisionKind {
    /// Maps a raw C kind value to the enum; `None` outside the C enum. No C
    /// counterpart.
    #[must_use]
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Allow),
            1 => Some(Self::LogOnly),
            2 => Some(Self::Deny),
            3 => Some(Self::Redirect),
            4 => Some(Self::Drop),
            5 => Some(Self::ConnectionAbort),
            6 => Some(Self::Error),
            7 => Some(Self::Unsupported),
            _ => None,
        }
    }
}

/// `msconnector_decision`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decision<'a> {
    /// What the decision asks for.
    pub kind: DecisionKind,
    /// Overall status.
    pub status: Status,
    /// Phase the decision belongs to.
    pub phase: Phase,
    /// HTTP status to answer with (`0` when none).
    pub http_status: i32,
    /// Borrowed redirect target; `None` is `NULL`.
    pub redirect_url: Option<&'a str>,
    /// Borrowed rule id; `None` is `NULL`.
    pub rule_id: Option<&'a str>,
    /// Borrowed reason; `None` is `NULL`.
    pub reason: Option<&'a str>,
    /// Borrowed engine log message; `None` is `NULL`.
    pub log_message: Option<&'a str>,
    /// C `int disruptive`.
    pub disruptive: i32,
    /// C `int body_limit`: a validated body-limit rejection (no rule
    /// correlation).
    pub body_limit: i32,
    /// C `int late_intervention`.
    pub late_intervention: i32,
    /// The intervention the decision was built from.
    pub intervention: Intervention<'a>,
}

impl<'a> Decision<'a> {
    /// `msconnector_decision_init` (and `msconnector_decision_set_allow`):
    /// allow, status ok, phase connection, no strings, every flag `0`, no
    /// intervention.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            kind: DecisionKind::Allow,
            status: Status::Ok,
            phase: Phase::Connection,
            http_status: 0,
            redirect_url: None,
            rule_id: None,
            reason: None,
            log_message: None,
            disruptive: 0,
            body_limit: 0,
            late_intervention: 0,
            intervention: intervention::none(),
        }
    }

    /// `msconnector_decision_set_log_only`: log only; `reason` is also the
    /// log message.
    #[must_use]
    pub const fn log_only(reason: Option<&'a str>) -> Self {
        Self {
            kind: DecisionKind::LogOnly,
            reason,
            log_message: reason,
            ..Self::new()
        }
    }

    /// `msconnector_decision_set_deny`: blocked deny with the status
    /// normalized by [`block_statuses::normalize`] and a matching disruptive
    /// intervention (no redirect, `reason` as its log message).
    #[must_use]
    pub fn deny(http_status: i32, rule_id: Option<&'a str>, reason: Option<&'a str>) -> Self {
        let normalized = block_statuses::normalize(http_status);
        Self {
            kind: DecisionKind::Deny,
            status: Status::Blocked,
            http_status: normalized,
            rule_id,
            reason,
            disruptive: 1,
            intervention: intervention::make(1, normalized, None, reason),
            ..Self::new()
        }
    }

    /// `msconnector_decision_set_body_limit`: a [`Self::deny`] without rule
    /// id in [`Phase::RequestBody`], marked as body limit.
    #[must_use]
    pub fn request_body_limit(native_status: i32, reason: Option<&'a str>) -> Self {
        Self {
            phase: Phase::RequestBody,
            body_limit: 1,
            ..Self::deny(native_status, None, reason)
        }
    }

    /// `msconnector_decision_set_response_body_limit`: a 403 [`Self::deny`]
    /// without rule id in [`Phase::ResponseBody`], marked as body limit.
    #[must_use]
    pub fn response_body_limit(reason: Option<&'a str>) -> Self {
        Self {
            phase: Phase::ResponseBody,
            body_limit: 1,
            ..Self::deny(403, None, reason)
        }
    }

    /// `msconnector_decision_set_redirect`: blocked redirect to `url`; a
    /// status outside `300..400` becomes 302.
    #[must_use]
    pub fn redirect(
        http_status: i32,
        url: Option<&'a str>,
        rule_id: Option<&'a str>,
        reason: Option<&'a str>,
    ) -> Self {
        let status = if (300..400).contains(&http_status) {
            http_status
        } else {
            302
        };
        Self {
            kind: DecisionKind::Redirect,
            status: Status::Blocked,
            http_status: status,
            redirect_url: url,
            rule_id,
            reason,
            disruptive: 1,
            intervention: intervention::make(1, status, url, reason),
            ..Self::new()
        }
    }

    /// `msconnector_decision_set_drop`: blocked drop (no HTTP status).
    #[must_use]
    pub const fn drop(rule_id: Option<&'a str>, reason: Option<&'a str>) -> Self {
        Self {
            kind: DecisionKind::Drop,
            status: Status::Blocked,
            rule_id,
            reason,
            disruptive: 1,
            intervention: intervention::make(1, 0, None, reason),
            ..Self::new()
        }
    }

    /// `msconnector_decision_set_connection_abort`: blocked connection abort
    /// (no HTTP status).
    #[must_use]
    pub const fn connection_abort(rule_id: Option<&'a str>, reason: Option<&'a str>) -> Self {
        Self {
            kind: DecisionKind::ConnectionAbort,
            status: Status::Blocked,
            rule_id,
            reason,
            disruptive: 1,
            intervention: intervention::make(1, 0, None, reason),
            ..Self::new()
        }
    }

    /// `msconnector_decision_set_error`: technical error; status `0` becomes
    /// [`block_statuses::DEFAULT_ERROR_STATUS`]. `disruptive` is set only
    /// for an HTTP error status, but [`is_disruptive`] counts every error.
    #[must_use]
    pub fn error(http_status: i32, reason: Option<&'a str>) -> Self {
        let status = if http_status == 0 {
            block_statuses::DEFAULT_ERROR_STATUS
        } else {
            http_status
        };
        Self {
            kind: DecisionKind::Error,
            status: Status::Error,
            http_status: status,
            reason,
            disruptive: i32::from(http_status::is_error(status)),
            ..Self::new()
        }
    }

    /// `msconnector_decision_set_unsupported`: unsupported with
    /// [`block_statuses::DEFAULT_UNSUPPORTED_STATUS`], not disruptive.
    #[must_use]
    pub const fn unsupported(reason: Option<&'a str>) -> Self {
        Self {
            kind: DecisionKind::Unsupported,
            status: Status::Unsupported,
            http_status: block_statuses::DEFAULT_UNSUPPORTED_STATUS,
            reason,
            ..Self::new()
        }
    }

    /// `msconnector_decision_make` (compatibility constructor from
    /// `transaction.c`): the kind follows `status` (blocked → deny, error →
    /// error, unsupported → unsupported, ok → allow). A disruptive
    /// `intervention` overrides it: redirect when it has a redirect URL
    /// (present, even if empty), else deny, with the intervention status
    /// unchanged. A non-disruptive blocked or error status is still
    /// disruptive.
    #[must_use]
    pub fn make(
        status: Status,
        intervention: Intervention<'a>,
        rule_id: Option<&'a str>,
        reason: Option<&'a str>,
    ) -> Self {
        let mut decision = Self {
            kind: match status {
                Status::Blocked => DecisionKind::Deny,
                Status::Error => DecisionKind::Error,
                Status::Unsupported => DecisionKind::Unsupported,
                Status::Ok => DecisionKind::Allow,
            },
            status,
            rule_id,
            reason,
            log_message: intervention.log_message,
            intervention,
            ..Self::new()
        };
        if intervention::is_disruptive(Some(&intervention)) {
            decision.kind = if intervention.redirect_url.is_some() {
                DecisionKind::Redirect
            } else {
                DecisionKind::Deny
            };
            decision.disruptive = 1;
            decision.http_status = intervention.status;
            decision.redirect_url = intervention.redirect_url;
        } else if matches!(status, Status::Blocked | Status::Error) {
            decision.disruptive = 1;
        }
        decision
    }

    /// `msconnector_decision_allow` (compatibility constructor from
    /// `transaction.c`): [`Self::new`] with a rule id and a reason.
    #[must_use]
    pub const fn allow(rule_id: Option<&'a str>, reason: Option<&'a str>) -> Self {
        Self {
            rule_id,
            reason,
            ..Self::new()
        }
    }

    /// `msconnector_decision_block` (compatibility constructor from
    /// `transaction.c`): blocked deny; status `0` becomes
    /// [`block_statuses::DEFAULT_BLOCK_STATUS`], any other status is kept
    /// unchecked (unlike [`Self::deny`]).
    #[must_use]
    pub const fn block(
        http_status: i32,
        rule_id: Option<&'a str>,
        reason: Option<&'a str>,
    ) -> Self {
        let status = if http_status == 0 {
            block_statuses::DEFAULT_BLOCK_STATUS
        } else {
            http_status
        };
        Self {
            kind: DecisionKind::Deny,
            status: Status::Blocked,
            http_status: status,
            rule_id,
            reason,
            disruptive: 1,
            intervention: intervention::make(1, status, None, reason),
            ..Self::new()
        }
    }
}

impl Default for Decision<'_> {
    /// Same as [`Decision::new`].
    fn default() -> Self {
        Self::new()
    }
}

/// A [`Decision`] that owns its strings.
///
/// C points the strings of a native decision into buffers of the native
/// transaction (`msconnector_native_transaction.rule_id`, `reason`,
/// `redirect_url`) that stay valid until the next call on it. A borrowed
/// [`Decision`] cannot cross the [`crate::modsecurity_engine::Ops`]
/// boundary that way, so native engines fill this owned copy and the
/// runtime hands it to the host; [`OwnedDecision::view`] lends it out as a
/// [`Decision`] again. No C counterpart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedDecision {
    kind: DecisionKind,
    status: Status,
    phase: Phase,
    http_status: i32,
    redirect_url: Option<String>,
    rule_id: Option<String>,
    reason: Option<String>,
    log_message: Option<String>,
    disruptive: i32,
    body_limit: i32,
    late_intervention: i32,
    intervention_disruptive: i32,
    intervention_status: i32,
    intervention_redirect_url: Option<String>,
    intervention_log_message: Option<String>,
}

impl OwnedDecision {
    /// The owned [`Decision::new`] (allow).
    #[must_use]
    pub fn new() -> Self {
        Self::from_decision(&Decision::new())
    }

    /// An owned copy of `decision`.
    #[must_use]
    pub fn from_decision(decision: &Decision<'_>) -> Self {
        Self {
            kind: decision.kind,
            status: decision.status,
            phase: decision.phase,
            http_status: decision.http_status,
            redirect_url: decision.redirect_url.map(str::to_owned),
            rule_id: decision.rule_id.map(str::to_owned),
            reason: decision.reason.map(str::to_owned),
            log_message: decision.log_message.map(str::to_owned),
            disruptive: decision.disruptive,
            body_limit: decision.body_limit,
            late_intervention: decision.late_intervention,
            intervention_disruptive: decision.intervention.disruptive,
            intervention_status: decision.intervention.status,
            intervention_redirect_url: decision.intervention.redirect_url.map(str::to_owned),
            intervention_log_message: decision.intervention.log_message.map(str::to_owned),
        }
    }

    /// The decision, its strings borrowed from this copy.
    #[must_use]
    pub fn view(&self) -> Decision<'_> {
        Decision {
            kind: self.kind,
            status: self.status,
            phase: self.phase,
            http_status: self.http_status,
            redirect_url: self.redirect_url.as_deref(),
            rule_id: self.rule_id.as_deref(),
            reason: self.reason.as_deref(),
            log_message: self.log_message.as_deref(),
            disruptive: self.disruptive,
            body_limit: self.body_limit,
            late_intervention: self.late_intervention,
            intervention: Intervention {
                disruptive: self.intervention_disruptive,
                status: self.intervention_status,
                redirect_url: self.intervention_redirect_url.as_deref(),
                log_message: self.intervention_log_message.as_deref(),
            },
        }
    }
}

impl Default for OwnedDecision {
    /// Same as [`OwnedDecision::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl From<&Decision<'_>> for OwnedDecision {
    fn from(decision: &Decision<'_>) -> Self {
        Self::from_decision(decision)
    }
}

impl From<Decision<'_>> for OwnedDecision {
    fn from(decision: Decision<'_>) -> Self {
        Self::from_decision(&decision)
    }
}

/// `msconnector_decision_kind_name`.
#[must_use]
pub const fn kind_name(kind: DecisionKind) -> &'static str {
    match kind {
        DecisionKind::Allow => "allow",
        DecisionKind::LogOnly => "log_only",
        DecisionKind::Deny => "deny",
        DecisionKind::Redirect => "redirect",
        DecisionKind::Drop => "drop",
        DecisionKind::ConnectionAbort => "abort_connection",
        DecisionKind::Error => "error",
        DecisionKind::Unsupported => "unsupported",
    }
}

/// `msconnector_decision_kind_name` over the raw C value: a value outside
/// the C enum is `"unknown"`, as in C.
#[must_use]
pub const fn kind_name_raw(kind: i32) -> &'static str {
    match DecisionKind::from_raw(kind) {
        Some(kind) => kind_name(kind),
        None => "unknown",
    }
}

/// `msconnector_decision_is_disruptive`: a present decision that is marked
/// disruptive or whose action is [`DecisionAction::Error`].
#[must_use]
pub fn is_disruptive(decision: Option<&Decision<'_>>) -> bool {
    decision.is_some_and(|d| {
        d.disruptive != 0 || decision_action::from_decision(Some(d)) == DecisionAction::Error
    })
}

/// `msconnector_decision_is_deny`.
#[must_use]
pub fn is_deny(decision: Option<&Decision<'_>>) -> bool {
    decision.is_some_and(|d| d.kind == DecisionKind::Deny)
}

/// `msconnector_decision_is_redirect`.
#[must_use]
pub fn is_redirect(decision: Option<&Decision<'_>>) -> bool {
    decision.is_some_and(|d| d.kind == DecisionKind::Redirect)
}

/// `msconnector_decision_is_drop`.
#[must_use]
pub fn is_drop(decision: Option<&Decision<'_>>) -> bool {
    decision.is_some_and(|d| d.kind == DecisionKind::Drop)
}

/// `msconnector_decision_is_connection_abort`.
#[must_use]
pub fn is_connection_abort(decision: Option<&Decision<'_>>) -> bool {
    decision.is_some_and(|d| d.kind == DecisionKind::ConnectionAbort)
}

/// `msconnector_decision_is_allow`: a present decision whose action is
/// [`DecisionAction::Allow`] (an error status is never an allow).
#[must_use]
pub fn is_allow(decision: Option<&Decision<'_>>) -> bool {
    decision.is_some_and(|d| decision_action::from_decision(Some(d)) == DecisionAction::Allow)
}

/// `msconnector_decision_http_status`: `0` for `None`.
#[must_use]
pub fn http_status(decision: Option<&Decision<'_>>) -> i32 {
    decision.map_or(0, |d| d.http_status)
}

/// `msconnector_decision_is_body_limit`: the exact shape of a validated
/// body-limit deny: `body_limit == 1`, deny, blocked, request body with
/// 403 or 413 or response body with 403, no redirect URL, no (or an empty)
/// rule id, disruptive, and a disruptive intervention with the same status
/// and no redirect URL.
#[must_use]
pub fn is_body_limit(decision: Option<&Decision<'_>>) -> bool {
    decision.is_some_and(|d| {
        d.body_limit == 1
            && d.kind == DecisionKind::Deny
            && d.status == Status::Blocked
            && ((d.phase == Phase::RequestBody && (d.http_status == 403 || d.http_status == 413))
                || (d.phase == Phase::ResponseBody && d.http_status == 403))
            && d.redirect_url.is_none()
            && d.rule_id.is_none_or(str::is_empty)
            && d.disruptive != 0
            && intervention::is_disruptive(Some(&d.intervention))
            && d.intervention.status == d.http_status
            && d.intervention.redirect_url.is_none()
    })
}

/// `msconnector_decision_from_intervention`: a non-disruptive (or missing)
/// intervention gives an allow that keeps `phase`, `rule_id` and `reason`;
/// a disruptive one gives [`Decision::redirect`] when it has a redirect URL
/// (present, even if empty), else [`Decision::deny`], with `phase` and the
/// intervention's log message. The C failure for a NULL `out` has no
/// counterpart.
#[must_use]
pub fn from_intervention<'a>(
    intervention: Option<&Intervention<'a>>,
    phase: Phase,
    rule_id: Option<&'a str>,
    reason: Option<&'a str>,
) -> Decision<'a> {
    let Some(intervention) = intervention.filter(|i| intervention::is_disruptive(Some(i))) else {
        return Decision {
            phase,
            rule_id,
            reason,
            ..Decision::new()
        };
    };
    let decision = match intervention.redirect_url {
        Some(url) => Decision::redirect(intervention.status, Some(url), rule_id, reason),
        None => Decision::deny(intervention.status, rule_id, reason),
    };
    Decision {
        phase,
        log_message: intervention.log_message,
        ..decision
    }
}

/// `decision_message_id`: the event id of a decision, `None` for allow and
/// log only.
fn message_id(decision: &Decision<'_>) -> Option<&'static str> {
    let blocked = if matches!(decision.phase, Phase::ResponseHeaders | Phase::ResponseBody) {
        event::RESPONSE_BLOCKED
    } else {
        event::REQUEST_BLOCKED
    };
    if decision_action::from_decision(Some(decision)) == DecisionAction::Error {
        return Some(event::INTERNAL_ERROR);
    }
    match decision.kind {
        DecisionKind::Deny if is_body_limit(Some(decision)) => Some(event::BODY_LIMIT),
        DecisionKind::Deny
        | DecisionKind::Redirect
        | DecisionKind::Drop
        | DecisionKind::ConnectionAbort => Some(blocked),
        DecisionKind::Error => Some(event::INTERNAL_ERROR),
        DecisionKind::Unsupported => Some(event::UNSUPPORTED_CAPABILITY),
        DecisionKind::Allow | DecisionKind::LogOnly => None,
    }
}

/// `msconnector_decision_to_event`: the event of a decision. A technical
/// error (action error) becomes an internal-error event with status error,
/// action `"error"` and no rule id. The actual action stays empty: a
/// decision is a request to the host, not evidence that the host completed
/// it. `None` (C return 0) for a missing decision and for allow and log-only
/// decisions (C then re-initializes the event).
#[must_use]
pub fn to_event<'a>(
    decision: Option<&Decision<'a>>,
    connector: Option<&'a str>,
    transaction_id: Option<&'a str>,
) -> Option<Event<'a>> {
    let decision = decision?;
    let message_id = message_id(decision)?;
    let technical_error = message_id == event::INTERNAL_ERROR;
    let mut out = Event::new();
    out.meta.connector = connector;
    out.meta.transaction_id = transaction_id;
    out.decision.phase = decision.phase;
    out.decision.status = if technical_error {
        Status::Error
    } else {
        decision.status
    };
    out.decision.action = Some(if technical_error {
        "error"
    } else {
        kind_name(decision.kind)
    });
    out.decision.requested_action = out.decision.action;
    out.decision.actual_action = Some("");
    out.decision.rule_id = if technical_error {
        Some("")
    } else {
        decision.rule_id
    };
    out.decision.reason = decision.reason;
    out.http.http_status = decision.http_status;
    out.http.http_reason_phrase = Some(http_status::reason_phrase(decision.http_status));
    out.http.http_default_message = Some(http_status::default_message(decision.http_status));
    out.meta.message_id = Some(message_id);
    out.meta.message = Some(event::default_message(Some(message_id)));
    out.meta.level = Some(event::default_level(Some(message_id)));
    out.flags.late_intervention = decision.late_intervention;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_matches_c() {
        let d = Decision::new();
        assert_eq!(d.kind, DecisionKind::Allow);
        assert_eq!(d.status, Status::Ok);
        assert_eq!(d.phase, Phase::Connection);
        assert_eq!((d.http_status, d.disruptive, d.body_limit), (0, 0, 0));
        assert_eq!(d.intervention, intervention::none());
        assert_eq!(Decision::default(), d);
        assert!(is_allow(Some(&d)));
        assert!(!is_disruptive(Some(&d)));
    }

    #[test]
    fn owned_decision_round_trips() {
        assert_eq!(OwnedDecision::new().view(), Decision::new());
        assert_eq!(OwnedDecision::default(), OwnedDecision::new());
        let redirect = Decision {
            phase: Phase::RequestHeaders,
            log_message: Some("log"),
            late_intervention: 1,
            ..Decision::redirect(301, Some("/x"), Some("942100"), Some("sqli"))
        };
        let owned = OwnedDecision::from(&redirect);
        assert_eq!(owned.view(), redirect);
        let limit = Decision::request_body_limit(413, Some("limit"));
        assert_eq!(OwnedDecision::from_decision(&limit).view(), limit);
        assert!(is_body_limit(Some(&OwnedDecision::from(&limit).view())));
    }

    #[test]
    fn kind_names_match_c() {
        assert_eq!(kind_name(DecisionKind::ConnectionAbort), "abort_connection");
        assert_eq!(kind_name_raw(3), "redirect");
        assert_eq!(kind_name_raw(8), "unknown");
        assert_eq!(kind_name_raw(-1), "unknown");
        for raw in 0..8 {
            assert_eq!(DecisionKind::from_raw(raw).map(|k| k as i32), Some(raw));
        }
    }

    #[test]
    fn deny_normalizes_and_builds_the_intervention() {
        let d = Decision::deny(200, Some("942100"), Some("sqli"));
        assert_eq!(d.http_status, block_statuses::normalize(200));
        assert_eq!(
            d.intervention,
            intervention::make(1, d.http_status, None, Some("sqli"))
        );
        assert!(is_deny(Some(&d)) && is_disruptive(Some(&d)));
        assert!(!is_body_limit(Some(&d)));
    }

    #[test]
    fn body_limit_shapes() {
        for status in [403, 413] {
            assert!(is_body_limit(Some(&Decision::request_body_limit(
                status, None
            ))));
        }
        assert!(is_body_limit(Some(&Decision::response_body_limit(Some(
            "limit"
        )))));
        let with_rule = Decision {
            rule_id: Some("1"),
            ..Decision::request_body_limit(413, None)
        };
        assert!(!is_body_limit(Some(&with_rule)));
        let empty_rule = Decision {
            rule_id: Some(""),
            ..Decision::request_body_limit(413, None)
        };
        assert!(is_body_limit(Some(&empty_rule)));
        // Crate NUL policy: "\0x" counts as a rule id here.
        let nul_rule = Decision {
            rule_id: Some("\0x"),
            ..Decision::request_body_limit(413, None)
        };
        assert!(!is_body_limit(Some(&nul_rule)));
        let flag_two = Decision {
            body_limit: 2,
            ..Decision::request_body_limit(413, None)
        };
        assert!(!is_body_limit(Some(&flag_two)));
        assert!(!is_body_limit(None));
    }

    #[test]
    fn redirect_falls_back_to_302() {
        let d = Decision::redirect(200, Some("/x"), None, None);
        assert_eq!(d.http_status, 302);
        assert_eq!(
            Decision::redirect(307, Some("/x"), None, None).http_status,
            307
        );
        assert!(is_redirect(Some(&d)));
    }

    #[test]
    fn error_and_unsupported() {
        let d = Decision::error(0, Some("boom"));
        assert_eq!(d.http_status, block_statuses::DEFAULT_ERROR_STATUS);
        assert_eq!(d.disruptive, 1);
        let soft = Decision::error(200, None);
        assert_eq!(soft.disruptive, 0);
        assert!(is_disruptive(Some(&soft)), "every error is disruptive");
        assert!(!is_allow(Some(&soft)));
        let u = Decision::unsupported(None);
        assert_eq!(u.http_status, block_statuses::DEFAULT_UNSUPPORTED_STATUS);
        assert!(!is_disruptive(Some(&u)));
    }

    #[test]
    fn from_intervention_cases() {
        let none = from_intervention(None, Phase::Uri, Some("1"), Some("r"));
        assert_eq!(
            (none.kind, none.phase, none.rule_id),
            (DecisionKind::Allow, Phase::Uri, Some("1"))
        );
        let i = intervention::make(1, 302, Some("/login"), Some("log"));
        let d = from_intervention(Some(&i), Phase::RequestHeaders, None, None);
        assert_eq!(
            (d.kind, d.http_status, d.log_message),
            (DecisionKind::Redirect, 302, Some("log"))
        );
        // C keeps an empty redirect URL as a redirect (see module docs).
        let empty = intervention::make(1, 403, Some(""), None);
        let d = from_intervention(Some(&empty), Phase::Uri, None, None);
        assert_eq!(
            (d.kind, d.http_status, d.redirect_url),
            (DecisionKind::Redirect, 302, Some(""))
        );
        let deny = intervention::make(1, 401, None, None);
        let d = from_intervention(Some(&deny), Phase::Uri, None, None);
        assert_eq!(d.kind, DecisionKind::Deny);
        assert_eq!(d.http_status, block_statuses::normalize(401));
    }

    #[test]
    fn compatibility_constructors() {
        let i = intervention::make(1, 0, None, Some("log"));
        let d = Decision::make(Status::Ok, i, None, None);
        assert_eq!(
            (d.kind, d.http_status, d.disruptive),
            (DecisionKind::Deny, 0, 1)
        );
        let d = Decision::make(Status::Error, intervention::none(), None, None);
        assert_eq!((d.kind, d.disruptive), (DecisionKind::Error, 1));
        let d = Decision::make(Status::Unsupported, intervention::none(), None, None);
        assert_eq!((d.kind, d.disruptive), (DecisionKind::Unsupported, 0));
        assert_eq!(Decision::allow(Some("1"), None).rule_id, Some("1"));
        assert_eq!(Decision::block(0, None, None).http_status, 403);
        assert_eq!(Decision::block(200, None, None).http_status, 200);
        assert_eq!(http_status(None), 0);
        assert!(is_drop(Some(&Decision::drop(None, None))));
        assert!(is_connection_abort(Some(&Decision::connection_abort(
            None, None
        ))));
        assert_eq!(Decision::log_only(Some("r")).log_message, Some("r"));
    }
}
