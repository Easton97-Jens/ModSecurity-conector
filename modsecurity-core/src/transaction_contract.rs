//! Port of `common/include/msconnector/transaction_contract.h` together with
//! the name, routing and identifier helpers that C defines in
//! `common/src/transaction_state.c`.
//!
//! The canonical P1–P4 transaction contract: its bounds, status and error
//! vocabularies, transition codes, decision kinds and the per-profile phase
//! routing.
//!
//! Mapping decisions:
//! - The C enums become `#[repr(i32)]` enums with the C discriminants. The
//!   name functions are exhaustive; C's `default: return "unknown"` branch
//!   for a value outside an enum is not reachable. [`transition_name`] keeps
//!   the C `int` parameter (transition codes are returned as plain `int`), so
//!   its `"unknown"` answer stays reachable.
//! - [`validate_transaction_id_bytes`] takes the exact bytes (`None` is C
//!   `NULL`). C's `isspace` is evaluated in the C locale; every other byte it
//!   could match is already rejected as non-printable.
//!
//! Not ported yet (follow-up parts of `transaction_state`): the contract
//! record and its lifecycle, the decision policy table, the correlation
//! registry and the legacy phase-flag state.

use crate::decision::{self, Decision};
use crate::limits::{MAX_HEADER_VALUE_LENGTH, MAX_TRANSACTION_ID_LENGTH};
use crate::phase::Phase;
use crate::status::Status;

/// `MSCONNECTOR_TRANSACTION_CONTRACT_CONNECTOR_ID_SIZE`.
pub const CONNECTOR_ID_SIZE: usize = 48;
/// `MSCONNECTOR_TRANSACTION_CONTRACT_HOST_ID_SIZE`.
pub const HOST_ID_SIZE: usize = 96;
/// `MSCONNECTOR_TRANSACTION_CONTRACT_METHOD_SIZE`.
pub const METHOD_SIZE: usize = 32;
/// `MSCONNECTOR_TRANSACTION_CONTRACT_URI_SIZE`.
pub const URI_SIZE: usize = 16384;
/// `MSCONNECTOR_TRANSACTION_CONTRACT_CONTENT_TYPE_SIZE`: the header value
/// limit plus the C terminator.
pub const CONTENT_TYPE_SIZE: usize = MAX_HEADER_VALUE_LENGTH + 1;
/// `MSCONNECTOR_TRANSACTION_CANONICAL_ID_SIZE`.
pub const CANONICAL_ID_SIZE: usize = 64;
/// `MSCONNECTOR_TRANSACTION_CORRELATION_CAPACITY`.
pub const CORRELATION_CAPACITY: usize = 64;

/// `MSCONNECTOR_TRANSACTION_PHASE_P1`: request headers.
pub const PHASE_P1: Phase = Phase::RequestHeaders;
/// `MSCONNECTOR_TRANSACTION_PHASE_P2`: request body.
pub const PHASE_P2: Phase = Phase::RequestBody;
/// `MSCONNECTOR_TRANSACTION_PHASE_P3`: response headers.
pub const PHASE_P3: Phase = Phase::ResponseHeaders;
/// `MSCONNECTOR_TRANSACTION_PHASE_P4`: response body.
pub const PHASE_P4: Phase = Phase::ResponseBody;

/// `MSCONNECTOR_TRANSACTION_PHASE_MASK_P1`.
pub const PHASE_MASK_P1: u32 = 1 << 0;
/// `MSCONNECTOR_TRANSACTION_PHASE_MASK_P2`.
pub const PHASE_MASK_P2: u32 = 1 << 1;
/// `MSCONNECTOR_TRANSACTION_PHASE_MASK_P3`.
pub const PHASE_MASK_P3: u32 = 1 << 2;
/// `MSCONNECTOR_TRANSACTION_PHASE_MASK_P4`.
pub const PHASE_MASK_P4: u32 = 1 << 3;
/// `MSCONNECTOR_TRANSACTION_PHASE_MASK_ALL`.
pub const PHASE_MASK_ALL: u32 = PHASE_MASK_P1 | PHASE_MASK_P2 | PHASE_MASK_P3 | PHASE_MASK_P4;

/// `msconnector_transaction_counter_add` (header `static inline`): add a
/// host size to an observation counter, saturating at `u64::MAX` (an
/// exhausted counter must not impose a body limit).
#[must_use]
pub fn counter_add(current: u64, amount: usize) -> u64 {
    u64::try_from(amount).map_or(u64::MAX, |amount| current.saturating_add(amount))
}

/// `msconnector_transaction_contract_status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ContractStatus {
    /// `MSCONNECTOR_TRANSACTION_STATUS_NEW`
    New = 0,
    /// `MSCONNECTOR_TRANSACTION_STATUS_PHASE_ACTIVE`
    PhaseActive = 1,
    /// `MSCONNECTOR_TRANSACTION_STATUS_WAITING_FOR_NEXT_PHASE`
    WaitingForNextPhase = 2,
    /// `MSCONNECTOR_TRANSACTION_STATUS_COMPLETED`
    Completed = 3,
    /// `MSCONNECTOR_TRANSACTION_STATUS_HANDED_OFF`: a request-only component
    /// handed P3/P4 to its response companion.
    HandedOff = 4,
    /// `MSCONNECTOR_TRANSACTION_STATUS_TERMINAL`
    Terminal = 5,
    /// `MSCONNECTOR_TRANSACTION_STATUS_CLEANED`
    Cleaned = 6,
}

/// `msconnector_transaction_mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Mode {
    /// `MSCONNECTOR_TRANSACTION_MODE_SAFE`
    Safe = 0,
    /// `MSCONNECTOR_TRANSACTION_MODE_STRICT`
    Strict = 1,
}

/// `msconnector_transaction_error_class`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ErrorClass {
    /// `MSCONNECTOR_TRANSACTION_ERROR_NONE`
    None = 0,
    /// `MSCONNECTOR_TRANSACTION_ERROR_PHASE_SEQUENCE`
    PhaseSequence = 1,
    /// `MSCONNECTOR_TRANSACTION_ERROR_BODY_LIMIT`
    BodyLimit = 2,
    /// `MSCONNECTOR_TRANSACTION_ERROR_EVENT_LIMIT`
    EventLimit = 3,
    /// `MSCONNECTOR_TRANSACTION_ERROR_ENGINE_TIMEOUT`
    EngineTimeout = 4,
    /// `MSCONNECTOR_TRANSACTION_ERROR_ENGINE_UNAVAILABLE`
    EngineUnavailable = 5,
    /// `MSCONNECTOR_TRANSACTION_ERROR_INVALID_ENGINE_RESPONSE`
    InvalidEngineResponse = 6,
    /// `MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR`
    Connector = 7,
    /// `MSCONNECTOR_TRANSACTION_ERROR_PROTOCOL`
    Protocol = 8,
    /// `MSCONNECTOR_TRANSACTION_ERROR_CLIENT_CANCEL`
    ClientCancel = 9,
    /// `MSCONNECTOR_TRANSACTION_ERROR_UPSTREAM_DISCONNECT`
    UpstreamDisconnect = 10,
    /// `MSCONNECTOR_TRANSACTION_ERROR_CORRELATION_MISSING`
    CorrelationMissing = 11,
    /// `MSCONNECTOR_TRANSACTION_ERROR_CORRELATION_EXPIRED`
    CorrelationExpired = 12,
    /// `MSCONNECTOR_TRANSACTION_ERROR_CORRELATION_MISMATCH`
    CorrelationMismatch = 13,
    /// `MSCONNECTOR_TRANSACTION_ERROR_CLEANUP_INCOMPLETE`
    CleanupIncomplete = 14,
}

/// `msconnector_transaction_transition`: result codes of the lifecycle
/// calls (`0` is success, failures are negative).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Transition {
    /// `MSCONNECTOR_TRANSACTION_TRANSITION_OK`
    Ok = 0,
    /// `MSCONNECTOR_TRANSACTION_TRANSITION_INVALID`
    Invalid = -1,
    /// `MSCONNECTOR_TRANSACTION_TRANSITION_DUPLICATE_PHASE`
    DuplicatePhase = -2,
    /// `MSCONNECTOR_TRANSACTION_TRANSITION_SKIPPED_PHASE`
    SkippedPhase = -3,
    /// `MSCONNECTOR_TRANSACTION_TRANSITION_LATE_PHASE`
    LatePhase = -4,
    /// `MSCONNECTOR_TRANSACTION_TRANSITION_AFTER_TERMINAL`
    AfterTerminal = -5,
    /// `MSCONNECTOR_TRANSACTION_TRANSITION_AFTER_CLEANUP`
    AfterCleanup = -6,
    /// `MSCONNECTOR_TRANSACTION_TRANSITION_PHASE_ACTIVE`
    PhaseActive = -7,
    /// `MSCONNECTOR_TRANSACTION_TRANSITION_PREMATURE_CLEANUP`
    PrematureCleanup = -8,
    /// `MSCONNECTOR_TRANSACTION_TRANSITION_CAPACITY`
    Capacity = -9,
    /// `MSCONNECTOR_TRANSACTION_TRANSITION_CORRELATION_MISSING`
    CorrelationMissing = -10,
    /// `MSCONNECTOR_TRANSACTION_TRANSITION_CORRELATION_EXPIRED`
    CorrelationExpired = -11,
    /// `MSCONNECTOR_TRANSACTION_TRANSITION_CORRELATION_MISMATCH`
    CorrelationMismatch = -12,
    /// `MSCONNECTOR_TRANSACTION_TRANSITION_UNSUPPORTED_PHASE`
    UnsupportedPhase = -13,
}

/// `msconnector_transaction_decision_kind`: the canonical outcome of a
/// phase (distinct from the engine-level [`decision::DecisionKind`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum DecisionKind {
    /// `MSCONNECTOR_TRANSACTION_DECISION_ALLOW`
    Allow = 0,
    /// `MSCONNECTOR_TRANSACTION_DECISION_BLOCK`
    Block = 1,
    /// `MSCONNECTOR_TRANSACTION_DECISION_REDIRECT`
    Redirect = 2,
    /// `MSCONNECTOR_TRANSACTION_DECISION_RATE_LIMIT`
    RateLimit = 3,
    /// `MSCONNECTOR_TRANSACTION_DECISION_LOG_ONLY`
    LogOnly = 4,
    /// `MSCONNECTOR_TRANSACTION_DECISION_ENFORCE`
    Enforce = 5,
    /// `MSCONNECTOR_TRANSACTION_DECISION_ENGINE_TIMEOUT`
    EngineTimeout = 6,
    /// `MSCONNECTOR_TRANSACTION_DECISION_ENGINE_UNAVAILABLE`
    EngineUnavailable = 7,
    /// `MSCONNECTOR_TRANSACTION_DECISION_INVALID_ENGINE_RESPONSE`
    InvalidEngineResponse = 8,
    /// `MSCONNECTOR_TRANSACTION_DECISION_CONNECTOR_ERROR`
    ConnectorError = 9,
    /// `MSCONNECTOR_TRANSACTION_DECISION_PROTOCOL_ERROR`
    ProtocolError = 10,
    /// `MSCONNECTOR_TRANSACTION_DECISION_CLIENT_CANCEL`
    ClientCancel = 11,
    /// `MSCONNECTOR_TRANSACTION_DECISION_UPSTREAM_DISCONNECT`
    UpstreamDisconnect = 12,
}

/// `msconnector_transaction_fail_policy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum FailPolicy {
    /// `MSCONNECTOR_TRANSACTION_FAIL_NONE`
    None = 0,
    /// `MSCONNECTOR_TRANSACTION_FAIL_OPEN`
    Open = 1,
    /// `MSCONNECTOR_TRANSACTION_FAIL_CLOSED`
    Closed = 2,
    /// `MSCONNECTOR_TRANSACTION_FAIL_STOP_IO`
    StopIo = 3,
}

/// `msconnector_transaction_phase_route`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum PhaseRoute {
    /// `MSCONNECTOR_TRANSACTION_PHASE_ROUTE_DIRECT`
    Direct = 0,
    /// `MSCONNECTOR_TRANSACTION_PHASE_ROUTE_COMPANION_REQUIRED`
    CompanionRequired = 1,
    /// `MSCONNECTOR_TRANSACTION_PHASE_ROUTE_UNSUPPORTED`
    Unsupported = 2,
}

/// `msconnector_transaction_profile`: which P1–P4 phases an adapter route
/// delivers directly and which only through a response companion. The C
/// strings are borrowed and nullable; `None` is C `NULL`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Profile<'a> {
    /// Profile id (`0` means "no profile" in the contract).
    pub profile_id: u32,
    /// Profile name.
    pub profile_name: Option<&'a str>,
    /// Connector id.
    pub connector_id: Option<&'a str>,
    /// Stable adapter-route identity, used only during adapter setup.
    pub host_adapter_id: Option<&'a str>,
    /// Phases (P1..P4 mask bits) the adapter delivers directly.
    pub direct_phase_mask: u32,
    /// Phases delivered only by the response companion.
    pub companion_phase_mask: u32,
    /// C `int strict_post_commit_action`.
    pub strict_post_commit_action: i32,
    /// C `int private_default_binding`.
    pub private_default_binding: i32,
}

/// `phase_mask`: the P1..P4 mask bit of `phase`, `0` for the native
/// lifecycle phases (connection, URI, logging).
pub(crate) const fn phase_mask(phase: Phase) -> u32 {
    match phase {
        Phase::RequestHeaders => PHASE_MASK_P1,
        Phase::RequestBody => PHASE_MASK_P2,
        Phase::ResponseHeaders => PHASE_MASK_P3,
        Phase::ResponseBody => PHASE_MASK_P4,
        Phase::Connection | Phase::Uri | Phase::Logging => 0,
    }
}

/// `msconnector_transaction_phase_contract_semantics`: what each business
/// phase means; the native lifecycle phases are not business phases.
#[must_use]
pub const fn phase_contract_semantics(phase: Phase) -> &'static str {
    match phase {
        Phase::RequestHeaders => {
            "request headers after connection/URI prerequisites and before request commit"
        }
        Phase::RequestBody => "request body append with one finalization at request end-of-stream",
        Phase::ResponseHeaders => {
            "response headers before response commitment while status remains original"
        }
        Phase::ResponseBody => {
            "bounded response body append with one finalization at response end-of-stream"
        }
        Phase::Connection | Phase::Uri | Phase::Logging => "not a P1-P4 business phase",
    }
}

/// `msconnector_transaction_contract_status_name`.
#[must_use]
pub const fn status_name(status: ContractStatus) -> &'static str {
    match status {
        ContractStatus::New => "new",
        ContractStatus::PhaseActive => "phase_active",
        ContractStatus::WaitingForNextPhase => "waiting_for_next_phase",
        ContractStatus::Completed => "completed",
        ContractStatus::HandedOff => "handed_off",
        ContractStatus::Terminal => "terminal",
        ContractStatus::Cleaned => "cleaned",
    }
}

/// `msconnector_transaction_error_class_name`.
#[must_use]
pub const fn error_class_name(error_class: ErrorClass) -> &'static str {
    match error_class {
        ErrorClass::None => "none",
        ErrorClass::PhaseSequence => "phase_sequence",
        ErrorClass::BodyLimit => "body_limit",
        ErrorClass::EventLimit => "event_limit",
        ErrorClass::EngineTimeout => "engine_timeout",
        ErrorClass::EngineUnavailable => "engine_unavailable",
        ErrorClass::InvalidEngineResponse => "invalid_engine_response",
        ErrorClass::Connector => "connector_error",
        ErrorClass::Protocol => "protocol_error",
        ErrorClass::ClientCancel => "client_cancel",
        ErrorClass::UpstreamDisconnect => "upstream_disconnect",
        ErrorClass::CorrelationMissing => "correlation_missing",
        ErrorClass::CorrelationExpired => "correlation_expired",
        ErrorClass::CorrelationMismatch => "correlation_mismatch",
        ErrorClass::CleanupIncomplete => "cleanup_incomplete",
    }
}

/// `msconnector_transaction_transition_name`: the name of a transition
/// code, `"unknown"` for any other value.
#[must_use]
pub const fn transition_name(transition: i32) -> &'static str {
    match transition {
        0 => "ok",
        -1 => "invalid",
        -2 => "duplicate_phase",
        -3 => "skipped_phase",
        -4 => "late_phase",
        -5 => "after_terminal",
        -6 => "after_cleanup",
        -7 => "phase_active",
        -8 => "premature_cleanup",
        -9 => "capacity",
        -10 => "correlation_missing",
        -11 => "correlation_expired",
        -12 => "correlation_mismatch",
        -13 => "unsupported_phase",
        _ => "unknown",
    }
}

/// `msconnector_transaction_decision_kind_name`.
#[must_use]
pub const fn decision_kind_name(kind: DecisionKind) -> &'static str {
    match kind {
        DecisionKind::Allow => "allow",
        DecisionKind::Block => "block",
        DecisionKind::Redirect => "redirect",
        DecisionKind::RateLimit => "rate_limit",
        DecisionKind::LogOnly => "log_only",
        DecisionKind::Enforce => "enforce",
        DecisionKind::EngineTimeout => "engine_timeout",
        DecisionKind::EngineUnavailable => "engine_unavailable",
        DecisionKind::InvalidEngineResponse => "invalid_engine_response",
        DecisionKind::ConnectorError => "connector_error",
        DecisionKind::ProtocolError => "protocol_error",
        DecisionKind::ClientCancel => "client_cancel",
        DecisionKind::UpstreamDisconnect => "upstream_disconnect",
    }
}

/// `msconnector_transaction_fail_policy_name`.
#[must_use]
pub const fn fail_policy_name(policy: FailPolicy) -> &'static str {
    match policy {
        FailPolicy::None => "none",
        FailPolicy::Open => "fail_open",
        FailPolicy::Closed => "fail_closed",
        FailPolicy::StopIo => "stop_io",
    }
}

/// `msconnector_transaction_profile_phase_route`: how `profile` delivers
/// `phase`. A missing profile and the native lifecycle phases are
/// unsupported; a phase in both masks is direct.
#[must_use]
pub fn profile_phase_route(profile: Option<&Profile<'_>>, phase: Phase) -> PhaseRoute {
    let mask = phase_mask(phase);
    let Some(profile) = profile.filter(|_| mask != 0) else {
        return PhaseRoute::Unsupported;
    };
    if profile.direct_phase_mask & mask != 0 {
        PhaseRoute::Direct
    } else if profile.companion_phase_mask & mask != 0 {
        PhaseRoute::CompanionRequired
    } else {
        PhaseRoute::Unsupported
    }
}

/// C-locale `isspace`.
const fn is_c_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// `msconnector_transaction_contract_validate_transaction_id_bytes`: a
/// non-empty printable-ASCII key shorter than the contract storage
/// ([`MAX_TRANSACTION_ID_LENGTH`]) without leading or trailing whitespace.
/// Control bytes, NUL, DEL and bytes ≥ 0x80 are rejected; an invalid value
/// is never sanitized.
#[must_use]
pub fn validate_transaction_id_bytes(value: Option<&[u8]>) -> bool {
    let Some(value) = value else {
        return false;
    };
    let (Some(&first), Some(&last)) = (value.first(), value.last()) else {
        return false;
    };
    value.len() < MAX_TRANSACTION_ID_LENGTH
        && !is_c_space(first)
        && !is_c_space(last)
        && value.iter().all(|&byte| (32..=126).contains(&byte))
}

/// `msconnector_transaction_decision_kind_from_engine`: the canonical
/// outcome of an engine decision. A missing decision and an unsupported
/// kind are invalid engine responses; status `Error` and kind `Error` are
/// connector errors; a deny with HTTP 429 is a rate limit.
#[must_use]
pub fn decision_kind_from_engine(decision: Option<&Decision<'_>>) -> DecisionKind {
    let Some(decision) = decision else {
        return DecisionKind::InvalidEngineResponse;
    };
    if decision.status == Status::Error {
        return DecisionKind::ConnectorError;
    }
    match decision.kind {
        decision::DecisionKind::Allow => DecisionKind::Allow,
        decision::DecisionKind::LogOnly => DecisionKind::LogOnly,
        decision::DecisionKind::Deny if decision.http_status == 429 => DecisionKind::RateLimit,
        decision::DecisionKind::Deny => DecisionKind::Block,
        decision::DecisionKind::Redirect => DecisionKind::Redirect,
        decision::DecisionKind::Drop | decision::DecisionKind::ConnectionAbort => {
            DecisionKind::Enforce
        }
        decision::DecisionKind::Error => DecisionKind::ConnectorError,
        decision::DecisionKind::Unsupported => DecisionKind::InvalidEngineResponse,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHASES: [Phase; 7] = [
        Phase::Connection,
        Phase::Uri,
        Phase::RequestHeaders,
        Phase::RequestBody,
        Phase::ResponseHeaders,
        Phase::ResponseBody,
        Phase::Logging,
    ];

    #[test]
    fn bounds_match_c() {
        assert_eq!(CONTENT_TYPE_SIZE, 8193);
        assert_eq!(PHASE_MASK_ALL, 0xf);
        assert_eq!(
            [PHASE_P1, PHASE_P2, PHASE_P3, PHASE_P4].map(phase_mask),
            [1, 2, 4, 8]
        );
    }

    #[test]
    fn counter_saturates() {
        assert_eq!(counter_add(1, 2), 3);
        assert_eq!(counter_add(u64::MAX - 1, 1), u64::MAX);
        assert_eq!(counter_add(u64::MAX - 1, 2), u64::MAX);
        assert_eq!(counter_add(u64::MAX, usize::MAX), u64::MAX);
    }

    #[test]
    fn transition_names_cover_the_c_range() {
        let names: Vec<_> = (-14..=1).map(transition_name).collect();
        assert_eq!(names.first(), Some(&"unknown"));
        assert_eq!(names.last(), Some(&"unknown"));
        assert_eq!(
            transition_name(Transition::UnsupportedPhase as i32),
            "unsupported_phase"
        );
        assert_eq!(transition_name(Transition::Ok as i32), "ok");
        assert_eq!(transition_name(i32::MIN), "unknown");
    }

    #[test]
    fn route_follows_the_masks() {
        let profile = Profile {
            profile_id: 7,
            direct_phase_mask: PHASE_MASK_P1 | PHASE_MASK_P2 | PHASE_MASK_P3,
            companion_phase_mask: PHASE_MASK_P3 | PHASE_MASK_P4,
            ..Profile::default()
        };
        let routes = PHASES.map(|phase| profile_phase_route(Some(&profile), phase));
        assert_eq!(
            routes,
            [
                PhaseRoute::Unsupported,
                PhaseRoute::Unsupported,
                PhaseRoute::Direct,
                PhaseRoute::Direct,
                PhaseRoute::Direct,
                PhaseRoute::CompanionRequired,
                PhaseRoute::Unsupported,
            ]
        );
        assert_eq!(profile_phase_route(None, PHASE_P1), PhaseRoute::Unsupported);
        assert_eq!(
            profile_phase_route(Some(&Profile::default()), PHASE_P1),
            PhaseRoute::Unsupported
        );
    }

    #[test]
    fn transaction_id_bytes() {
        let ok: [&[u8]; 3] = [b"a", b"tx-1 x", &[b'x'; 127]];
        for value in ok {
            assert!(validate_transaction_id_bytes(Some(value)), "{value:?}");
        }
        let bad: [&[u8]; 9] = [
            b"",
            b" a",
            b"a ",
            b"a\tb",
            b"a\0b",
            b"a\x7fb",
            "ä".as_bytes(),
            &[b'x'; 128],
            b"\x0b",
        ];
        for value in bad {
            assert!(!validate_transaction_id_bytes(Some(value)), "{value:?}");
        }
        assert!(!validate_transaction_id_bytes(None));
    }

    #[test]
    fn engine_decision_kinds() {
        assert_eq!(
            decision_kind_from_engine(None),
            DecisionKind::InvalidEngineResponse
        );
        let mut d = Decision::new();
        assert_eq!(decision_kind_from_engine(Some(&d)), DecisionKind::Allow);
        d.kind = decision::DecisionKind::Deny;
        d.http_status = 403;
        assert_eq!(decision_kind_from_engine(Some(&d)), DecisionKind::Block);
        d.http_status = 429;
        assert_eq!(decision_kind_from_engine(Some(&d)), DecisionKind::RateLimit);
        d.status = Status::Error;
        assert_eq!(
            decision_kind_from_engine(Some(&d)),
            DecisionKind::ConnectorError
        );
        d.status = Status::Blocked;
        for (kind, expected) in [
            (decision::DecisionKind::LogOnly, DecisionKind::LogOnly),
            (decision::DecisionKind::Redirect, DecisionKind::Redirect),
            (decision::DecisionKind::Drop, DecisionKind::Enforce),
            (
                decision::DecisionKind::ConnectionAbort,
                DecisionKind::Enforce,
            ),
            (decision::DecisionKind::Error, DecisionKind::ConnectorError),
            (
                decision::DecisionKind::Unsupported,
                DecisionKind::InvalidEngineResponse,
            ),
        ] {
            d.kind = kind;
            assert_eq!(decision_kind_from_engine(Some(&d)), expected, "{kind:?}");
        }
    }
}
