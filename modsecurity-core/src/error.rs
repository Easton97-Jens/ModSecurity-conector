// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/error.c` and `common/include/msconnector/error.h`.
//!
//! The error-code table, name/default-message lookups, status mapping, HTTP
//! status mapping and fatality classification are ported verbatim, as is
//! the conversion of an error into an event ([`to_event`]).

use crate::block_statuses;
use crate::event::{self, Event};
use crate::http_status as http;
use crate::status::Status;

/// `msconnector_error_code`. The discriminants are pinned to the C enum
/// order (`NONE = 0`, sequential assignment).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ErrorCode {
    /// `MSCONNECTOR_ERROR_NONE`
    None = 0,
    /// `MSCONNECTOR_ERROR_INVALID_CONFIG`
    InvalidConfig,
    /// `MSCONNECTOR_ERROR_RULE_PARSE_FAILED`
    RuleParseFailed,
    /// `MSCONNECTOR_ERROR_RULE_LOAD_FAILED`
    RuleLoadFailed,
    /// `MSCONNECTOR_ERROR_RUNTIME_UNAVAILABLE`
    RuntimeUnavailable,
    /// `MSCONNECTOR_ERROR_UNSUPPORTED_PHASE`
    UnsupportedPhase,
    /// `MSCONNECTOR_ERROR_UNSUPPORTED_CAPABILITY`
    UnsupportedCapability,
    /// `MSCONNECTOR_ERROR_BODY_TOO_LARGE`
    BodyTooLarge,
    /// `MSCONNECTOR_ERROR_HEADER_TOO_LARGE`
    HeaderTooLarge,
    /// `MSCONNECTOR_ERROR_EVENT_TOO_LARGE`
    EventTooLarge,
    /// `MSCONNECTOR_ERROR_LOG_MESSAGE_TOO_LARGE`
    LogMessageTooLarge,
    /// `MSCONNECTOR_ERROR_HOST_API_FAILURE`
    HostApiFailure,
    /// `MSCONNECTOR_ERROR_MODSECURITY_FAILURE`
    ModsecurityFailure,
    /// `MSCONNECTOR_ERROR_TIMEOUT`
    Timeout,
    /// `MSCONNECTOR_ERROR_IO`
    Io,
    /// `MSCONNECTOR_ERROR_PROTOCOL`
    Protocol,
    /// `MSCONNECTOR_ERROR_PHASE_SEQUENCE`
    PhaseSequence,
    /// `MSCONNECTOR_ERROR_CORRELATION_MISSING`
    CorrelationMissing,
    /// `MSCONNECTOR_ERROR_CORRELATION_EXPIRED`
    CorrelationExpired,
    /// `MSCONNECTOR_ERROR_CORRELATION_MISMATCH`
    CorrelationMismatch,
    /// `MSCONNECTOR_ERROR_INTERNAL`
    Internal,
}

impl ErrorCode {
    /// Maps a raw C code value to the enum; `None` outside the C enum. No C
    /// counterpart (C casts the integer).
    #[must_use]
    pub const fn from_raw(raw: i32) -> Option<Self> {
        Some(match raw {
            0 => Self::None,
            1 => Self::InvalidConfig,
            2 => Self::RuleParseFailed,
            3 => Self::RuleLoadFailed,
            4 => Self::RuntimeUnavailable,
            5 => Self::UnsupportedPhase,
            6 => Self::UnsupportedCapability,
            7 => Self::BodyTooLarge,
            8 => Self::HeaderTooLarge,
            9 => Self::EventTooLarge,
            10 => Self::LogMessageTooLarge,
            11 => Self::HostApiFailure,
            12 => Self::ModsecurityFailure,
            13 => Self::Timeout,
            14 => Self::Io,
            15 => Self::Protocol,
            16 => Self::PhaseSequence,
            17 => Self::CorrelationMissing,
            18 => Self::CorrelationExpired,
            19 => Self::CorrelationMismatch,
            20 => Self::Internal,
            _ => return None,
        })
    }
}

/// `msconnector_error`: code plus optional message and source, mirroring the
/// C struct's nullable `message`/`source` pointers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// The error code (`msconnector_error.code`).
    pub code: ErrorCode,
    /// Human-readable message when one was set (`msconnector_error.message`).
    pub message: Option<String>,
    /// Source module name when one was set (`msconnector_error.source`).
    pub source: Option<String>,
}

impl Error {
    /// `msconnector_error_init`: neutral error with no message or source.
    #[must_use]
    pub const fn new(code: ErrorCode) -> Self {
        Self {
            code,
            message: None,
            source: None,
        }
    }

    /// `msconnector_error_set`.
    pub fn set(&mut self, code: ErrorCode, message: Option<String>, source: Option<String>) {
        self.code = code;
        self.message = message;
        self.source = source;
    }

    /// Convenience builder matching the C `msconnector_error_set(code,
    /// message, source)` call sites.
    #[must_use]
    pub fn with(code: ErrorCode, message: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            code,
            message: Some(message.into()),
            source: Some(source.into()),
        }
    }
}

/// Error descriptions in C table order: `(code, name, default_message)`.
const DESCRIPTIONS: [(ErrorCode, &str, &str); 21] = [
    (ErrorCode::None, "none", "No error"),
    (
        ErrorCode::InvalidConfig,
        "invalid_config",
        "Invalid connector configuration",
    ),
    (
        ErrorCode::RuleParseFailed,
        "rule_parse_failed",
        "ModSecurity rule parsing failed",
    ),
    (
        ErrorCode::RuleLoadFailed,
        "rule_load_failed",
        "ModSecurity rule loading failed",
    ),
    (
        ErrorCode::RuntimeUnavailable,
        "runtime_unavailable",
        "Runtime is unavailable",
    ),
    (
        ErrorCode::UnsupportedPhase,
        "unsupported_phase",
        "Unsupported transaction phase",
    ),
    (
        ErrorCode::UnsupportedCapability,
        "unsupported_capability",
        "Requested capability is not implemented",
    ),
    (
        ErrorCode::BodyTooLarge,
        "body_too_large",
        "Body is too large",
    ),
    (
        ErrorCode::HeaderTooLarge,
        "header_too_large",
        "Header data is too large",
    ),
    (
        ErrorCode::EventTooLarge,
        "event_too_large",
        "Event JSON is too large",
    ),
    (
        ErrorCode::LogMessageTooLarge,
        "log_message_too_large",
        "Log message is too large",
    ),
    (
        ErrorCode::HostApiFailure,
        "host_api_failure",
        "Host API failure",
    ),
    (
        ErrorCode::ModsecurityFailure,
        "modsecurity_failure",
        "ModSecurity failure",
    ),
    (ErrorCode::Timeout, "timeout", "Operation timed out"),
    (ErrorCode::Io, "io", "I/O error"),
    (ErrorCode::Protocol, "protocol", "Connector protocol error"),
    (
        ErrorCode::PhaseSequence,
        "phase_sequence",
        "Invalid transaction phase sequence",
    ),
    (
        ErrorCode::CorrelationMissing,
        "correlation_missing",
        "Response companion correlation is missing",
    ),
    (
        ErrorCode::CorrelationExpired,
        "correlation_expired",
        "Response companion correlation expired",
    ),
    (
        ErrorCode::CorrelationMismatch,
        "correlation_mismatch",
        "Response companion correlation does not match",
    ),
    (ErrorCode::Internal, "internal", "Internal connector error"),
];

fn description_for_code(
    code: ErrorCode,
) -> Option<&'static (ErrorCode, &'static str, &'static str)> {
    DESCRIPTIONS.iter().find(|entry| entry.0 == code)
}

/// `msconnector_error_code_name`. The C fallback `"internal"` covers
/// out-of-table codes; the Rust enum is closed, so the table is exhaustive.
#[must_use]
pub fn code_name(code: ErrorCode) -> &'static str {
    description_for_code(code).map_or("internal", |entry| entry.1)
}

/// `msconnector_error_default_message`.
#[must_use]
pub fn default_message(code: ErrorCode) -> &'static str {
    description_for_code(code).map_or("Internal connector error", |entry| entry.2)
}

/// `msconnector_error_status`.
#[must_use]
pub fn status_of(code: ErrorCode) -> Status {
    if code == ErrorCode::None {
        return Status::Ok;
    }
    if code == ErrorCode::UnsupportedPhase || code == ErrorCode::UnsupportedCapability {
        return Status::Unsupported;
    }
    Status::Error
}

/// `msconnector_error_http_status`.
#[must_use]
pub fn http_status(code: ErrorCode) -> i32 {
    match code {
        ErrorCode::None => 0,
        ErrorCode::RuntimeUnavailable => 503,
        ErrorCode::UnsupportedPhase | ErrorCode::UnsupportedCapability => {
            block_statuses::DEFAULT_UNSUPPORTED_STATUS
        }
        ErrorCode::BodyTooLarge
        | ErrorCode::HeaderTooLarge
        | ErrorCode::EventTooLarge
        | ErrorCode::LogMessageTooLarge => 413,
        ErrorCode::Timeout => 504,
        ErrorCode::CorrelationExpired => 504,
        ErrorCode::CorrelationMissing | ErrorCode::CorrelationMismatch => 502,
        ErrorCode::Protocol => 502,
        ErrorCode::PhaseSequence => block_statuses::DEFAULT_ERROR_STATUS,
        _ => block_statuses::DEFAULT_ERROR_STATUS,
    }
}

/// `msconnector_error_is_fatal`.
#[must_use]
pub fn is_fatal(code: ErrorCode) -> bool {
    matches!(
        code,
        ErrorCode::InvalidConfig
            | ErrorCode::RuleParseFailed
            | ErrorCode::RuleLoadFailed
            | ErrorCode::RuntimeUnavailable
            | ErrorCode::HostApiFailure
            | ErrorCode::ModsecurityFailure
            | ErrorCode::Timeout
            | ErrorCode::Io
            | ErrorCode::Protocol
            | ErrorCode::PhaseSequence
            | ErrorCode::CorrelationMissing
            | ErrorCode::CorrelationExpired
            | ErrorCode::CorrelationMismatch
            | ErrorCode::Internal
    )
}

/// `msconnector_error_to_event`: the event of a set error. The message id
/// is the rule-parse or config error for those codes, the unsupported
/// capability for unsupported codes and the internal error otherwise; the
/// message is the error's own or the code's default. `None` (C return 0) for
/// a missing error or [`ErrorCode::None`]. The event borrows the message.
#[must_use]
pub fn to_event<'a>(
    error: Option<&'a Error>,
    connector: Option<&'a str>,
    transaction_id: Option<&'a str>,
) -> Option<Event<'a>> {
    let error = error.filter(|e| e.code != ErrorCode::None)?;
    let code = error.code;
    let status = http_status(code);
    let mut out = Event::new();
    out.meta.connector = connector;
    out.meta.transaction_id = transaction_id;
    out.meta.message_id = Some(match code {
        ErrorCode::RuleParseFailed => event::RULE_PARSE_ERROR,
        ErrorCode::InvalidConfig => event::CONFIG_ERROR,
        _ if status_of(code) == Status::Unsupported => event::UNSUPPORTED_CAPABILITY,
        _ => event::INTERNAL_ERROR,
    });
    out.meta.message = Some(error.message.as_deref().unwrap_or(default_message(code)));
    out.meta.level = Some(event::default_level(out.meta.message_id));
    out.decision.status = status_of(code);
    out.decision.action = Some("error");
    out.decision.reason = out.meta.message;
    out.http.http_status = status;
    out.http.http_reason_phrase = Some(http::reason_phrase(status));
    out.http.http_default_message = Some(http::default_message(status));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_defaults_match_c_table() {
        assert_eq!(code_name(ErrorCode::None), "none");
        assert_eq!(code_name(ErrorCode::InvalidConfig), "invalid_config");
        assert_eq!(
            code_name(ErrorCode::CorrelationMismatch),
            "correlation_mismatch"
        );
        assert_eq!(code_name(ErrorCode::Internal), "internal");

        assert_eq!(default_message(ErrorCode::None), "No error");
        assert_eq!(
            default_message(ErrorCode::InvalidConfig),
            "Invalid connector configuration"
        );
        assert_eq!(
            default_message(ErrorCode::RuleLoadFailed),
            "ModSecurity rule loading failed"
        );
        assert_eq!(
            default_message(ErrorCode::Internal),
            "Internal connector error"
        );
    }

    #[test]
    fn enum_discriminants_match_c_order() {
        assert_eq!(ErrorCode::None as i32, 0);
        assert_eq!(ErrorCode::InvalidConfig as i32, 1);
        assert_eq!(ErrorCode::Internal as i32, 20);
    }

    #[test]
    fn status_mapping_matches_c() {
        assert_eq!(status_of(ErrorCode::None), Status::Ok);
        assert_eq!(status_of(ErrorCode::UnsupportedPhase), Status::Unsupported);
        assert_eq!(
            status_of(ErrorCode::UnsupportedCapability),
            Status::Unsupported
        );
        assert_eq!(status_of(ErrorCode::InvalidConfig), Status::Error);
        assert_eq!(status_of(ErrorCode::Internal), Status::Error);
    }

    #[test]
    fn http_status_mapping_matches_c() {
        assert_eq!(http_status(ErrorCode::None), 0);
        assert_eq!(http_status(ErrorCode::RuntimeUnavailable), 503);
        assert_eq!(http_status(ErrorCode::UnsupportedPhase), 501);
        assert_eq!(http_status(ErrorCode::UnsupportedCapability), 501);
        assert_eq!(http_status(ErrorCode::BodyTooLarge), 413);
        assert_eq!(http_status(ErrorCode::HeaderTooLarge), 413);
        assert_eq!(http_status(ErrorCode::EventTooLarge), 413);
        assert_eq!(http_status(ErrorCode::LogMessageTooLarge), 413);
        assert_eq!(http_status(ErrorCode::Timeout), 504);
        assert_eq!(http_status(ErrorCode::CorrelationExpired), 504);
        assert_eq!(http_status(ErrorCode::CorrelationMissing), 502);
        assert_eq!(http_status(ErrorCode::CorrelationMismatch), 502);
        assert_eq!(http_status(ErrorCode::Protocol), 502);
        assert_eq!(http_status(ErrorCode::PhaseSequence), 500);
        assert_eq!(http_status(ErrorCode::Internal), 500);
        assert_eq!(http_status(ErrorCode::InvalidConfig), 500);
        assert_eq!(http_status(ErrorCode::Io), 500);
    }

    #[test]
    fn fatality_matches_c_list() {
        assert!(is_fatal(ErrorCode::InvalidConfig));
        assert!(is_fatal(ErrorCode::RuleParseFailed));
        assert!(is_fatal(ErrorCode::RuleLoadFailed));
        assert!(is_fatal(ErrorCode::RuntimeUnavailable));
        assert!(is_fatal(ErrorCode::HostApiFailure));
        assert!(is_fatal(ErrorCode::ModsecurityFailure));
        assert!(is_fatal(ErrorCode::Timeout));
        assert!(is_fatal(ErrorCode::Io));
        assert!(is_fatal(ErrorCode::Protocol));
        assert!(is_fatal(ErrorCode::PhaseSequence));
        assert!(is_fatal(ErrorCode::CorrelationMissing));
        assert!(is_fatal(ErrorCode::CorrelationExpired));
        assert!(is_fatal(ErrorCode::CorrelationMismatch));
        assert!(is_fatal(ErrorCode::Internal));

        assert!(!is_fatal(ErrorCode::None));
        assert!(!is_fatal(ErrorCode::UnsupportedPhase));
        assert!(!is_fatal(ErrorCode::UnsupportedCapability));
        assert!(!is_fatal(ErrorCode::BodyTooLarge));
        assert!(!is_fatal(ErrorCode::HeaderTooLarge));
        assert!(!is_fatal(ErrorCode::EventTooLarge));
        assert!(!is_fatal(ErrorCode::LogMessageTooLarge));
    }

    #[test]
    fn error_struct_transitions() {
        let mut error = Error::new(ErrorCode::None);
        assert_eq!(error.code, ErrorCode::None);
        error.set(
            ErrorCode::RuleLoadFailed,
            Some("missing rules file".to_string()),
            Some("engine".to_string()),
        );
        assert_eq!(error.code, ErrorCode::RuleLoadFailed);
        assert_eq!(error.message.as_deref(), Some("missing rules file"));
        assert_eq!(error.source.as_deref(), Some("engine"));

        let built = Error::with(ErrorCode::Timeout, "host timed out", "haproxy");
        assert_eq!(built.code, ErrorCode::Timeout);
        assert_eq!(built.message.as_deref(), Some("host timed out"));
    }

    #[test]
    fn from_raw_matches_the_c_enum_order() {
        for raw in 0..=20 {
            let code = ErrorCode::from_raw(raw).expect("inside the C enum");
            assert_eq!(code as i32, raw);
        }
        assert_eq!(ErrorCode::from_raw(-1), None);
        assert_eq!(ErrorCode::from_raw(21), None);
    }
}
