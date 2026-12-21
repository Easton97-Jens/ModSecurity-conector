// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/body_policy.c` and its header.
//!
//! Connector-neutral body support model; it does not imply that a particular
//! connector supports every mode.
//!
//! The C functions accept any integer in their enum parameters. The `_raw`
//! functions take that integer and reproduce the C result for values the
//! Rust enums cannot hold (`"unknown"`, not supported).

/// `msconnector_body_mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum BodyMode {
    /// `MSCONNECTOR_BODY_MODE_NONE`
    None = 0,
    /// `MSCONNECTOR_BODY_MODE_BUFFERED`
    Buffered = 1,
    /// `MSCONNECTOR_BODY_MODE_STREAMING`
    Streaming = 2,
}

impl BodyMode {
    /// Maps a raw C `msconnector_body_mode` value to the enum; `None` for a
    /// value outside the C enum. No C counterpart.
    #[must_use]
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::None),
            1 => Some(Self::Buffered),
            2 => Some(Self::Streaming),
            _ => None,
        }
    }
}

/// `msconnector_body_limit_outcome`: canonical, payload-free limit
/// observation names. The discriminants are pinned to the C enum order
/// (`NONE = 0`, sequential assignment).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum BodyLimitOutcome {
    /// `MSCONNECTOR_BODY_LIMIT_OUTCOME_NONE`
    None = 0,
    /// `MSCONNECTOR_BODY_LIMIT_OUTCOME_AT_LIMIT`
    AtLimit = 1,
    /// `MSCONNECTOR_BODY_LIMIT_OUTCOME_OVER_LIMIT`
    OverLimit = 2,
    /// `MSCONNECTOR_BODY_LIMIT_OUTCOME_PROCESS_PARTIAL`
    ProcessPartial = 3,
    /// `MSCONNECTOR_BODY_LIMIT_OUTCOME_REJECT`
    Reject = 4,
}

impl BodyLimitOutcome {
    /// Maps a raw C `msconnector_body_limit_outcome` value to the enum;
    /// `None` for a value outside the C enum. No C counterpart.
    #[must_use]
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::None),
            1 => Some(Self::AtLimit),
            2 => Some(Self::OverLimit),
            3 => Some(Self::ProcessPartial),
            4 => Some(Self::Reject),
            _ => None,
        }
    }
}

/// `msconnector_body_policy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BodyPolicy {
    /// Request body handling mode.
    pub request_body_mode: BodyMode,
    /// Response body handling mode.
    pub response_body_mode: BodyMode,
}

impl BodyPolicy {
    /// `msconnector_body_policy_init`: both modes [`BodyMode::None`]. The C
    /// no-op for a `NULL` policy pointer has no counterpart.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            request_body_mode: BodyMode::None,
            response_body_mode: BodyMode::None,
        }
    }
}

impl Default for BodyPolicy {
    /// Same as [`BodyPolicy::new`].
    fn default() -> Self {
        Self::new()
    }
}

/// `msconnector_body_mode_name`.
#[must_use]
pub const fn mode_name(mode: BodyMode) -> &'static str {
    match mode {
        BodyMode::None => "none",
        BodyMode::Buffered => "buffered",
        BodyMode::Streaming => "streaming",
    }
}

/// `msconnector_body_mode_name` over the raw C value: a value outside the C
/// enum is `"unknown"`, as in C.
#[must_use]
pub const fn mode_name_raw(mode: i32) -> &'static str {
    match BodyMode::from_raw(mode) {
        Some(mode) => mode_name(mode),
        None => "unknown",
    }
}

/// `msconnector_body_mode_is_supported`.
///
/// Takes the raw C value because the check is a range check: every
/// [`BodyMode`] is supported, any other integer is not.
#[must_use]
pub const fn mode_is_supported(mode: i32) -> bool {
    BodyMode::from_raw(mode).is_some()
}

/// `msconnector_body_limit_outcome_name`. [`BodyLimitOutcome::None`] is the
/// empty string so serializers can omit an inapplicable optional field.
#[must_use]
pub const fn limit_outcome_name(outcome: BodyLimitOutcome) -> &'static str {
    match outcome {
        BodyLimitOutcome::None => "",
        BodyLimitOutcome::AtLimit => "at_limit",
        BodyLimitOutcome::OverLimit => "over_limit",
        BodyLimitOutcome::ProcessPartial => "process_partial",
        BodyLimitOutcome::Reject => "reject",
    }
}

/// `msconnector_body_limit_outcome_name` over the raw C value: a value
/// outside the C enum is `"unknown"`, as in C.
#[must_use]
pub const fn limit_outcome_name_raw(outcome: i32) -> &'static str {
    match BodyLimitOutcome::from_raw(outcome) {
        Some(outcome) => limit_outcome_name(outcome),
        None => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discriminants_match_c() {
        assert_eq!(BodyMode::None as i32, 0);
        assert_eq!(BodyMode::Buffered as i32, 1);
        assert_eq!(BodyMode::Streaming as i32, 2);
        assert_eq!(BodyLimitOutcome::None as i32, 0);
        assert_eq!(BodyLimitOutcome::AtLimit as i32, 1);
        assert_eq!(BodyLimitOutcome::OverLimit as i32, 2);
        assert_eq!(BodyLimitOutcome::ProcessPartial as i32, 3);
        assert_eq!(BodyLimitOutcome::Reject as i32, 4);
    }

    #[test]
    fn policy_init_matches_c() {
        let policy = BodyPolicy::new();
        assert_eq!(policy.request_body_mode, BodyMode::None);
        assert_eq!(policy.response_body_mode, BodyMode::None);
        assert_eq!(BodyPolicy::default(), policy);
    }

    #[test]
    fn mode_names_match_c() {
        assert_eq!(mode_name(BodyMode::None), "none");
        assert_eq!(mode_name(BodyMode::Buffered), "buffered");
        assert_eq!(mode_name(BodyMode::Streaming), "streaming");
        assert_eq!(mode_name_raw(0), "none");
        assert_eq!(mode_name_raw(2), "streaming");
        assert_eq!(mode_name_raw(3), "unknown");
        assert_eq!(mode_name_raw(-1), "unknown");
        assert_eq!(mode_name_raw(i32::MAX), "unknown");
        assert_eq!(mode_name_raw(i32::MIN), "unknown");
    }

    #[test]
    fn mode_support_is_a_range_check() {
        assert!(mode_is_supported(0));
        assert!(mode_is_supported(1));
        assert!(mode_is_supported(2));
        assert!(!mode_is_supported(3));
        assert!(!mode_is_supported(-1));
        assert!(!mode_is_supported(i32::MAX));
    }

    #[test]
    fn limit_outcome_names_match_c() {
        assert_eq!(limit_outcome_name(BodyLimitOutcome::None), "");
        assert_eq!(limit_outcome_name(BodyLimitOutcome::AtLimit), "at_limit");
        assert_eq!(
            limit_outcome_name(BodyLimitOutcome::OverLimit),
            "over_limit"
        );
        assert_eq!(
            limit_outcome_name(BodyLimitOutcome::ProcessPartial),
            "process_partial"
        );
        assert_eq!(limit_outcome_name(BodyLimitOutcome::Reject), "reject");
        assert_eq!(limit_outcome_name_raw(0), "");
        assert_eq!(limit_outcome_name_raw(4), "reject");
        assert_eq!(limit_outcome_name_raw(5), "unknown");
        assert_eq!(limit_outcome_name_raw(-1), "unknown");
    }
}
