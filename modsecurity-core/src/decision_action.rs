// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/decision_action.c` and
//! `common/include/msconnector/decision_action.h`.
//!
//! The high-level, connector-neutral action derived from a [`Decision`].
//! A missing decision and an error status are technical failures
//! ([`DecisionAction::Error`]), never a silent allow; a deny with HTTP 429
//! stays disruptive but keeps its rate-limit intent
//! ([`DecisionAction::RateLimit`]).
//!
//! Mapping decisions: a C NULL decision is `None`. The C `default` branches
//! for kind and action values outside their enums remain reachable through
//! the `_raw` functions; [`Decision::kind`] is a closed enum, so
//! [`from_decision`] never sees such a value.

use crate::decision::{Decision, DecisionKind};
use crate::status::Status;

/// `msconnector_decision_action`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum DecisionAction {
    /// `MSCONNECTOR_DECISION_ACTION_ALLOW`
    Allow = 0,
    /// `MSCONNECTOR_DECISION_ACTION_DENY`
    Deny = 1,
    /// `MSCONNECTOR_DECISION_ACTION_REDIRECT`
    Redirect = 2,
    /// `MSCONNECTOR_DECISION_ACTION_DROP`
    Drop = 3,
    /// `MSCONNECTOR_DECISION_ACTION_LOG_ONLY`
    LogOnly = 4,
    /// `MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION`
    AbortConnection = 5,
    /// `MSCONNECTOR_DECISION_ACTION_STREAM_RESET`
    StreamReset = 6,
    /// `MSCONNECTOR_DECISION_ACTION_ERROR`
    Error = 7,
    /// `MSCONNECTOR_DECISION_ACTION_UNSUPPORTED`
    Unsupported = 8,
    /// `MSCONNECTOR_DECISION_ACTION_RATE_LIMIT`: a deny with HTTP 429.
    RateLimit = 9,
}

impl DecisionAction {
    /// Maps a raw C action value to the enum; `None` outside the C enum. No
    /// C counterpart.
    #[must_use]
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Allow),
            1 => Some(Self::Deny),
            2 => Some(Self::Redirect),
            3 => Some(Self::Drop),
            4 => Some(Self::LogOnly),
            5 => Some(Self::AbortConnection),
            6 => Some(Self::StreamReset),
            7 => Some(Self::Error),
            8 => Some(Self::Unsupported),
            9 => Some(Self::RateLimit),
            _ => None,
        }
    }
}

/// `msconnector_decision_action_name`.
#[must_use]
pub const fn name(action: DecisionAction) -> &'static str {
    match action {
        DecisionAction::Allow => "allow",
        DecisionAction::Deny => "deny",
        DecisionAction::Redirect => "redirect",
        DecisionAction::Drop => "drop",
        DecisionAction::LogOnly => "log_only",
        DecisionAction::AbortConnection => "abort_connection",
        DecisionAction::StreamReset => "stream_reset",
        DecisionAction::Error => "error",
        DecisionAction::Unsupported => "unsupported",
        DecisionAction::RateLimit => "rate_limit",
    }
}

/// `msconnector_decision_action_name` over the raw C value: a value outside
/// the C enum is `"unknown"`, as in C.
#[must_use]
pub const fn name_raw(action: i32) -> &'static str {
    match DecisionAction::from_raw(action) {
        Some(action) => name(action),
        None => "unknown",
    }
}

/// `msconnector_decision_action_from_decision`: `None` and
/// [`Status::Error`] are [`DecisionAction::Error`] (the error status wins
/// over stale kind and disruptive fields); otherwise the action of the
/// decision kind, with a deny at HTTP 429 as [`DecisionAction::RateLimit`].
#[must_use]
pub fn from_decision(decision: Option<&Decision<'_>>) -> DecisionAction {
    let Some(decision) = decision else {
        return DecisionAction::Error;
    };
    if decision.status == Status::Error {
        return DecisionAction::Error;
    }
    match decision.kind {
        DecisionKind::Allow => DecisionAction::Allow,
        DecisionKind::LogOnly => DecisionAction::LogOnly,
        DecisionKind::Deny if decision.http_status == 429 => DecisionAction::RateLimit,
        DecisionKind::Deny => DecisionAction::Deny,
        DecisionKind::Redirect => DecisionAction::Redirect,
        DecisionKind::Drop => DecisionAction::Drop,
        DecisionKind::ConnectionAbort => DecisionAction::AbortConnection,
        DecisionKind::Error => DecisionAction::Error,
        DecisionKind::Unsupported => DecisionAction::Unsupported,
    }
}

/// `msconnector_decision_action_is_disruptive`: deny, rate limit, redirect,
/// drop, connection abort, stream reset and error.
#[must_use]
pub const fn is_disruptive(action: DecisionAction) -> bool {
    matches!(
        action,
        DecisionAction::Deny
            | DecisionAction::RateLimit
            | DecisionAction::Redirect
            | DecisionAction::Drop
            | DecisionAction::AbortConnection
            | DecisionAction::StreamReset
            | DecisionAction::Error
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [DecisionAction; 10] = [
        DecisionAction::Allow,
        DecisionAction::Deny,
        DecisionAction::Redirect,
        DecisionAction::Drop,
        DecisionAction::LogOnly,
        DecisionAction::AbortConnection,
        DecisionAction::StreamReset,
        DecisionAction::Error,
        DecisionAction::Unsupported,
        DecisionAction::RateLimit,
    ];

    #[test]
    fn raw_values_and_names_match_c() {
        for (raw, action) in (0..).zip(ALL) {
            assert_eq!(action as i32, raw);
            assert_eq!(DecisionAction::from_raw(raw), Some(action));
            assert_eq!(name_raw(raw), name(action));
        }
        assert_eq!(name(DecisionAction::RateLimit), "rate_limit");
        for raw in [-1, 10, i32::MAX] {
            assert_eq!(DecisionAction::from_raw(raw), None);
            assert_eq!(name_raw(raw), "unknown");
        }
    }

    #[test]
    fn missing_or_error_decisions_are_errors() {
        assert_eq!(from_decision(None), DecisionAction::Error);
        let stale = Decision {
            status: Status::Error,
            ..Decision::deny(403, Some("1"), None)
        };
        assert_eq!(from_decision(Some(&stale)), DecisionAction::Error);
    }

    #[test]
    fn deny_at_429_is_rate_limit() {
        assert_eq!(
            from_decision(Some(&Decision::deny(429, None, None))),
            DecisionAction::RateLimit
        );
        assert_eq!(
            from_decision(Some(&Decision::deny(403, None, None))),
            DecisionAction::Deny
        );
    }

    #[test]
    fn disruptive_actions() {
        let disruptive: Vec<_> = ALL.into_iter().filter(|a| is_disruptive(*a)).collect();
        assert_eq!(
            disruptive,
            [
                DecisionAction::Deny,
                DecisionAction::Redirect,
                DecisionAction::Drop,
                DecisionAction::AbortConnection,
                DecisionAction::StreamReset,
                DecisionAction::Error,
                DecisionAction::RateLimit,
            ]
        );
    }
}
