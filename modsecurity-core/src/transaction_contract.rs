// SPDX-License-Identifier: Apache-2.0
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
//! The contract record ([`Contract`]) mirrors the C struct:
//! - its methods are the C lifecycle functions; a C `NULL` contract has no
//!   counterpart (it fails every call in C), [`Contract::default`] is the
//!   zeroed, not initialized record;
//! - the bounded `char` arrays become `String`s that hold at most the C
//!   field size minus the terminator; values are checked against the same
//!   limits;
//! - the `int` phase fields with `-1` become `Option<Phase>`, the 0/1 `int`
//!   flags `bool`;
//! - transition results are [`Transition`] values.
//!
//! Intended deviations from C (crate NUL policy, fail closed): a text value
//! that contains a NUL byte is rejected (the call fails) instead of being
//! cut at the NUL; a rule id with a NUL counts as missing.
//!
//! The correlation registry ([`CorrelationRegistry`]) keeps C's fixed table
//! and its semantics; the C spin lock becomes a [`Mutex`]. A registry id with
//! a NUL byte is rejected (C would compare only the text before the NUL), and
//! so is a request to register whose ids contain one.
//!
//! The legacy phase-flag state of `transaction_state.c` lives in
//! [`crate::transaction_state`].

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use zeroize::Zeroize;

use crate::decision::{self, Decision};
use crate::decision_action::DecisionAction;
use crate::limits::{
    MAX_HEADER_COUNT, MAX_HEADER_VALUE_LENGTH, MAX_RULE_ID_LENGTH, MAX_TOTAL_HEADER_BYTES,
    MAX_TRANSACTION_ID_LENGTH,
};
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

/// Source of canonical transaction ids (`canonical_transaction_sequence`):
/// process-wide, never wraps.
static CANONICAL_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// `contract_clock_now_ms`: the fallback clock for a zero timestamp,
/// `CLOCK_MONOTONIC` in milliseconds ([`crate::os::monotonic_ms`]), never
/// `0`: a failed read and a reading of `0` give `1`, as in C. Rust callers
/// that pass explicit timestamps take them from this function to share its
/// time base.
#[must_use]
pub fn clock_now_ms() -> u64 {
    crate::os::monotonic_ms()
        .filter(|&now| now != 0)
        .unwrap_or(1)
}

/// `text_is_empty`: missing, or the first byte is NUL (C's empty string).
fn text_is_empty(value: Option<&str>) -> bool {
    value.is_none_or(|value| value.as_bytes().first().is_none_or(|&b| b == 0))
}

/// `copy_text`: store `value` in a field of `size` bytes (C string).
///
/// A required value must be non-empty (an empty one leaves `out`
/// untouched). `None` stores `""`. A value of `size` bytes or more clears
/// `out` and fails. A value containing NUL fails without touching `out`
/// (crate NUL policy; C would store the bytes before the NUL).
fn copy_text(out: &mut String, size: usize, value: Option<&str>, required: bool) -> bool {
    if required && text_is_empty(value) {
        return false;
    }
    let Some(value) = value else {
        out.clear();
        return true;
    };
    if value.contains('\0') {
        return false;
    }
    if value.len() >= size {
        out.clear();
        return false;
    }
    value.clone_into(out);
    true
}

/// Byte-valued equivalent of copy_text for an unmodified native URI.
fn copy_uri(out: &mut Vec<u8>, size: usize, value: Option<&[u8]>) -> bool {
    let Some(value) = value.filter(|value| !value.is_empty() && !value.contains(&0)) else {
        return false;
    };
    out.zeroize();
    if value.len() >= size {
        return false;
    }
    out.extend_from_slice(value);
    true
}

/// `phase_index`: the P1..P4 position of `phase`.
const fn phase_index(phase: Phase) -> Option<usize> {
    match phase {
        Phase::RequestHeaders => Some(0),
        Phase::RequestBody => Some(1),
        Phase::ResponseHeaders => Some(2),
        Phase::ResponseBody => Some(3),
        Phase::Connection | Phase::Uri | Phase::Logging => None,
    }
}

/// `first_missing_phase_index`: the first P1..P4 position not completed,
/// `4` when all are.
fn first_missing_phase_index(completed_mask: u32) -> usize {
    (0..4)
        .find(|&index| completed_mask & (1 << index) == 0)
        .unwrap_or(4)
}

/// `error_for_decision`: the error class a technical decision records.
const fn error_for_decision(kind: DecisionKind) -> ErrorClass {
    match kind {
        DecisionKind::EngineTimeout => ErrorClass::EngineTimeout,
        DecisionKind::EngineUnavailable => ErrorClass::EngineUnavailable,
        DecisionKind::InvalidEngineResponse => ErrorClass::InvalidEngineResponse,
        DecisionKind::ConnectorError => ErrorClass::Connector,
        DecisionKind::ProtocolError => ErrorClass::Protocol,
        DecisionKind::ClientCancel => ErrorClass::ClientCancel,
        DecisionKind::UpstreamDisconnect => ErrorClass::UpstreamDisconnect,
        DecisionKind::Allow
        | DecisionKind::Block
        | DecisionKind::Redirect
        | DecisionKind::RateLimit
        | DecisionKind::LogOnly
        | DecisionKind::Enforce => ErrorClass::None,
    }
}

/// `msconnector_transaction_decision_policy`: what the host must do for a
/// decision kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecisionPolicy {
    /// The decision kind.
    pub kind: DecisionKind,
    /// The action the host must take.
    pub host_action: DecisionAction,
    /// Event type to report.
    pub event_type: &'static str,
    /// The decision must carry a rule id.
    pub rule_correlation_required: bool,
    /// Failure policy.
    pub fail_policy: FailPolicy,
    /// The decision ends the transaction.
    pub terminal: bool,
    /// The transaction needs an explicit cleanup.
    pub cleanup_required: bool,
}

/// `msconnector_transaction_contract_decision_policy`: the policy for
/// `kind` under `contract` (`None` is a missing contract: safe mode, not
/// committed).
///
/// Rule decisions (block, redirect, rate limit) deny fail-closed and need a
/// rule id. `Enforce` denies only in strict mode before commitment (or
/// after it with `strict_post_commit_action`); otherwise it is downgraded
/// to log-only, terminal once committed. Technical failures deny before
/// commitment and stop I/O after it; cancellations abort the connection.
/// C's failure for an out-of-range kind is not reachable.
#[must_use]
pub fn decision_policy(contract: Option<&Contract>, kind: DecisionKind) -> DecisionPolicy {
    let strict = contract.is_some_and(|contract| contract.mode == Mode::Strict);
    let committed = contract.is_some_and(|contract| contract.response_committed);
    let mut policy = DecisionPolicy {
        kind,
        host_action: DecisionAction::LogOnly,
        event_type: decision_kind_name(kind),
        rule_correlation_required: false,
        fail_policy: FailPolicy::None,
        terminal: false,
        cleanup_required: true,
    };
    let rule = move |action, event_type| DecisionPolicy {
        host_action: action,
        event_type,
        rule_correlation_required: true,
        fail_policy: FailPolicy::Closed,
        terminal: true,
        ..policy
    };
    match kind {
        DecisionKind::Allow => {
            policy.host_action = DecisionAction::Allow;
            policy.event_type = "allow";
            policy.cleanup_required = false;
        }
        DecisionKind::Block => policy = rule(DecisionAction::Deny, "rule_block"),
        DecisionKind::Redirect => policy = rule(DecisionAction::Redirect, "rule_redirect"),
        DecisionKind::RateLimit => policy = rule(DecisionAction::RateLimit, "rule_rate_limit"),
        DecisionKind::LogOnly => policy.event_type = "log_only",
        DecisionKind::Enforce => {
            policy.rule_correlation_required = true;
            let post_commit_allowed =
                contract.is_some_and(|contract| contract.strict_post_commit_action);
            if !strict || (committed && !post_commit_allowed) {
                policy.event_type = "enforce_downgraded_log_only";
                policy.fail_policy = FailPolicy::Open;
                policy.terminal = committed;
            } else {
                policy.host_action = DecisionAction::Deny;
                policy.event_type = "enforce";
                policy.fail_policy = FailPolicy::Closed;
                policy.terminal = true;
            }
        }
        DecisionKind::EngineTimeout
        | DecisionKind::EngineUnavailable
        | DecisionKind::InvalidEngineResponse
        | DecisionKind::ConnectorError
        | DecisionKind::ProtocolError => {
            (policy.host_action, policy.fail_policy) = if committed {
                (DecisionAction::Error, FailPolicy::StopIo)
            } else {
                (DecisionAction::Deny, FailPolicy::Closed)
            };
            policy.terminal = true;
        }
        DecisionKind::ClientCancel | DecisionKind::UpstreamDisconnect => {
            policy.host_action = DecisionAction::AbortConnection;
            policy.fail_policy = FailPolicy::StopIo;
            policy.terminal = true;
        }
    }
    policy
}

/// `msconnector_transaction_contract`: the bounded metadata record of one
/// transaction. Bodies are represented by counters only.
///
/// [`Default`] is the zeroed C record, which is not initialized: every
/// lifecycle call on it fails until [`Contract::init`] admits it. The text
/// fields hold at most their C field size minus the terminator. The phase
/// fields are `None` where C stores `-1`; `active_phase` of the zeroed C
/// record is `0`, here `None` (no call reads it before `init`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contract {
    /// Host transaction id (validated, unchanged bytes).
    pub transaction_id: String,
    /// Canonical id `txc-<created ms>-<sequence>` (hex, 16 digits each).
    pub canonical_transaction_id: String,
    /// Connector id.
    pub connector_id: String,
    /// Host instance id.
    pub host_id: String,
    /// Request method.
    pub request_method: String,
    /// Request URI as unmodified bytes, with no UTF-8 restriction.
    pub request_uri: Vec<u8>,
    /// Request content type (may be empty).
    pub request_content_type: String,
    /// Request header count.
    pub request_header_count: usize,
    /// Request header bytes.
    pub request_header_bytes: usize,
    /// Request body bytes seen in P2.
    pub request_body_bytes: usize,
    /// Response content type (may be empty).
    pub response_content_type: String,
    /// Response header count.
    pub response_header_count: usize,
    /// Response header bytes.
    pub response_header_bytes: usize,
    /// Response body bytes seen in P4 (saturating).
    pub response_body_bytes: u64,
    /// Response status (`100..=599` once recorded).
    pub response_status: i32,
    /// The response is committed to the client.
    pub response_committed: bool,
    /// Rule id of the recorded decision.
    pub rule_id: String,
    /// Profile id (`0`: no profile, every business phase is direct).
    pub profile_id: u32,
    /// Phases the adapter delivers directly.
    pub direct_phase_mask: u32,
    /// Phases only the response companion delivers.
    pub companion_phase_mask: u32,
    /// Strict mode may still act after commitment.
    pub strict_post_commit_action: bool,
    /// Lifecycle status.
    pub status: ContractStatus,
    /// Enforcement mode.
    pub mode: Mode,
    /// Error class of the first failure.
    pub error_class: ErrorClass,
    /// Recorded canonical decision.
    pub engine_decision: DecisionKind,
    /// Host action of the recorded decision.
    pub action: DecisionAction,
    /// Phase in progress.
    pub active_phase: Option<Phase>,
    /// Last completed phase.
    pub last_completed_phase: Option<Phase>,
    /// Phase of the first technical or policy failure.
    pub error_phase: Option<Phase>,
    /// Completed P1..P4 phases.
    pub completed_phase_mask: u32,
    /// Cleanup has started.
    pub cleanup_started: bool,
    /// Cleanup has completed.
    pub cleanup_complete: bool,
    /// Admission time.
    pub created_at_ms: u64,
    /// Start of the current or last phase.
    pub phase_started_at_ms: u64,
    /// Last completion or terminal transition.
    pub completed_at_ms: u64,
    /// Cleanup time.
    pub cleanup_at_ms: u64,
}

impl Default for Contract {
    fn default() -> Self {
        Self {
            transaction_id: String::new(),
            canonical_transaction_id: String::new(),
            connector_id: String::new(),
            host_id: String::new(),
            request_method: String::new(),
            request_uri: Vec::new(),
            request_content_type: String::new(),
            request_header_count: 0,
            request_header_bytes: 0,
            request_body_bytes: 0,
            response_content_type: String::new(),
            response_header_count: 0,
            response_header_bytes: 0,
            response_body_bytes: 0,
            response_status: 0,
            response_committed: false,
            rule_id: String::new(),
            profile_id: 0,
            direct_phase_mask: 0,
            companion_phase_mask: 0,
            strict_post_commit_action: false,
            status: ContractStatus::New,
            mode: Mode::Safe,
            error_class: ErrorClass::None,
            engine_decision: DecisionKind::Allow,
            action: DecisionAction::Allow,
            active_phase: None,
            last_completed_phase: None,
            error_phase: None,
            completed_phase_mask: 0,
            cleanup_started: false,
            cleanup_complete: false,
            created_at_ms: 0,
            phase_started_at_ms: 0,
            completed_at_ms: 0,
            cleanup_at_ms: 0,
        }
    }
}

/// A status in which no phase may begin or complete: terminal, handed
/// off or completed.
const fn is_closed(status: ContractStatus) -> bool {
    matches!(
        status,
        ContractStatus::Terminal | ContractStatus::HandedOff | ContractStatus::Completed
    )
}

const REQUEST_PHASES: u32 = PHASE_MASK_P1 | PHASE_MASK_P2;
const RESPONSE_PHASES: u32 = PHASE_MASK_P3 | PHASE_MASK_P4;

impl Contract {
    /// `contract_timestamp`: `now_ms` (the fallback clock for `0`), never
    /// before a retained lifecycle timestamp.
    fn timestamp(&self, now_ms: u64) -> u64 {
        let floor = self
            .created_at_ms
            .max(self.phase_started_at_ms)
            .max(self.completed_at_ms)
            .max(self.cleanup_at_ms);
        let now_ms = if now_ms == 0 { clock_now_ms() } else { now_ms };
        now_ms.max(floor)
    }

    /// `contract_is_initialized`: admitted by [`Self::init`].
    pub(crate) fn is_initialized(&self) -> bool {
        self.created_at_ms != 0
            && !self.transaction_id.is_empty()
            && !self.canonical_transaction_id.is_empty()
            && !self.connector_id.is_empty()
            && !self.host_id.is_empty()
    }

    /// `contract_is_cleaned`.
    fn is_cleaned(&self) -> bool {
        self.status == ContractStatus::Cleaned
    }

    /// `contract_mutable`: initialized and not handed off, terminal or
    /// cleaned.
    fn is_mutable(&self) -> bool {
        self.is_initialized()
            && !matches!(
                self.status,
                ContractStatus::HandedOff | ContractStatus::Terminal | ContractStatus::Cleaned
            )
    }

    /// `contract_decision_mutable`: a decision may still be recorded (also
    /// on a handed-off contract).
    fn is_decision_mutable(&self) -> bool {
        self.is_initialized()
            && !matches!(
                self.status,
                ContractStatus::Terminal | ContractStatus::Cleaned
            )
    }

    /// `contract_has_terminal_rule_decision`: a terminal, error-free rule
    /// decision that cleanup has not started on.
    fn has_terminal_rule_decision(&self) -> bool {
        self.is_initialized()
            && self.status == ContractStatus::Terminal
            && !self.cleanup_started
            && !self.cleanup_complete
            && self.error_class == ErrorClass::None
            && !self.rule_id.is_empty()
            && decision_policy(Some(self), self.engine_decision).rule_correlation_required
    }

    /// `contract_has_request_authorization_scope`: direct P1/P2 only.
    const fn has_request_authorization_scope(&self) -> bool {
        self.direct_phase_mask == REQUEST_PHASES && self.companion_phase_mask == 0
    }

    /// `profile_phase_route` over the contract: without a profile every
    /// phase is direct.
    const fn route(&self, phase: Phase) -> PhaseRoute {
        let mask = phase_mask(phase);
        if self.profile_id == 0 || self.direct_phase_mask & mask != 0 {
            PhaseRoute::Direct
        } else if self.companion_phase_mask & mask != 0 {
            PhaseRoute::CompanionRequired
        } else {
            PhaseRoute::Unsupported
        }
    }

    /// Failure code for a contract that rejects the call: after cleanup or
    /// after its terminal state.
    fn closed_transition(&self) -> Transition {
        if self.is_cleaned() {
            Transition::AfterCleanup
        } else {
            Transition::AfterTerminal
        }
    }

    /// Failure code for an invalid call: after cleanup or invalid.
    fn invalid_transition(&self) -> Transition {
        if self.is_cleaned() {
            Transition::AfterCleanup
        } else {
            Transition::Invalid
        }
    }

    /// The phase a failure is attributed to: the active one, else the last
    /// completed one.
    const fn current_phase(&self) -> Option<Phase> {
        match self.active_phase {
            Some(phase) => Some(phase),
            None => self.last_completed_phase,
        }
    }

    /// Enter the terminal state at `now_ms`.
    fn terminate(&mut self, now_ms: u64) {
        self.active_phase = None;
        self.status = ContractStatus::Terminal;
        self.completed_at_ms = now_ms;
    }

    /// `msconnector_transaction_contract_init`: admit a new transaction.
    ///
    /// The transaction id must pass [`validate_transaction_id_bytes`].
    /// Connector and host default to the profile's ids, else `"common"`;
    /// both must fit their fields. A zero `now_ms` takes the fallback
    /// clock. On failure the record is reset to [`Default`] (not
    /// initialized) and [`Transition::Invalid`] is returned. Each admission
    /// after a valid transaction id consumes one canonical sequence number,
    /// as in C. C's failure for an out-of-range `mode` is not reachable.
    pub fn init(
        &mut self,
        profile: Option<&Profile<'_>>,
        transaction_id: Option<&str>,
        connector_id: Option<&str>,
        host_id: Option<&str>,
        mode: Mode,
        now_ms: u64,
    ) -> Transition {
        let now_ms = if now_ms == 0 { clock_now_ms() } else { now_ms };
        let connector_set = !text_is_empty(connector_id);
        let host_set = !text_is_empty(host_id);
        let effective_connector = match profile {
            Some(profile) if !connector_set => profile.connector_id,
            _ if connector_set => connector_id,
            _ => Some("common"),
        };
        let effective_host = match profile {
            Some(profile) if !host_set => profile.host_adapter_id,
            _ if host_set => host_id,
            _ => Some("common"),
        };
        *self = Self::default();
        let admitted = copy_canonical_transaction_id(&mut self.transaction_id, transaction_id)
            && make_canonical_transaction_id(&mut self.canonical_transaction_id, now_ms)
            && copy_text(
                &mut self.connector_id,
                CONNECTOR_ID_SIZE,
                effective_connector,
                true,
            )
            && copy_text(&mut self.host_id, HOST_ID_SIZE, effective_host, true);
        if !admitted {
            *self = Self::default();
            return Transition::Invalid;
        }
        if let Some(profile) = profile {
            self.profile_id = profile.profile_id;
            self.direct_phase_mask = profile.direct_phase_mask;
            self.companion_phase_mask = profile.companion_phase_mask;
            self.strict_post_commit_action = profile.strict_post_commit_action != 0;
        }
        self.mode = mode;
        self.created_at_ms = now_ms;
        Transition::Ok
    }

    /// `msconnector_transaction_contract_record_request_metadata`.
    ///
    /// Method and URI are required, the content type optional; each must
    /// fit its field. Header count and bytes above the Common limits also
    /// fail the transaction with [`ErrorClass::Protocol`]. As in C the
    /// fields are written one after the other, so a failing URI or content
    /// type leaves the method already replaced (and a too long value
    /// cleared).
    pub fn record_request_metadata(
        &mut self,
        method: Option<&str>,
        uri: Option<&str>,
        content_type: Option<&str>,
        header_count: usize,
        header_bytes: usize,
    ) -> Transition {
        self.record_request_metadata_bytes(
            method,
            uri.map(str::as_bytes),
            content_type,
            header_count,
            header_bytes,
        )
    }

    /// Byte-preserving request metadata, with the same order, bounds, partial
    /// writes and lifecycle checks as [`Self::record_request_metadata`].
    pub fn record_request_metadata_bytes(
        &mut self,
        method: Option<&str>,
        uri: Option<&[u8]>,
        content_type: Option<&str>,
        header_count: usize,
        header_bytes: usize,
    ) -> Transition {
        if !self.is_initialized() {
            return Transition::Invalid;
        }
        let over_limit = header_count > MAX_HEADER_COUNT || header_bytes > MAX_TOTAL_HEADER_BYTES;
        if !self.is_mutable()
            || over_limit
            || !copy_text(&mut self.request_method, METHOD_SIZE, method, true)
            || !copy_uri(&mut self.request_uri, URI_SIZE, uri)
            || !copy_text(
                &mut self.request_content_type,
                CONTENT_TYPE_SIZE,
                content_type,
                false,
            )
        {
            if self.is_mutable() && over_limit {
                let _ = self.fail(ErrorClass::Protocol, self.created_at_ms);
            }
            return self.invalid_transition();
        }
        self.request_header_count = header_count;
        self.request_header_bytes = header_bytes;
        Transition::Ok
    }

    /// `msconnector_transaction_contract_record_response_metadata`: status
    /// `100..=599`, optional content type, header limits as for the
    /// request.
    pub fn record_response_metadata(
        &mut self,
        status: i32,
        content_type: Option<&str>,
        header_count: usize,
        header_bytes: usize,
    ) -> Transition {
        if !self.is_initialized() {
            return Transition::Invalid;
        }
        let over_limit = header_count > MAX_HEADER_COUNT || header_bytes > MAX_TOTAL_HEADER_BYTES;
        if !self.is_mutable()
            || !(100..=599).contains(&status)
            || over_limit
            || !copy_text(
                &mut self.response_content_type,
                CONTENT_TYPE_SIZE,
                content_type,
                false,
            )
        {
            if self.is_mutable() && over_limit {
                let _ = self.fail(ErrorClass::Protocol, self.created_at_ms);
            }
            return self.invalid_transition();
        }
        self.response_status = status;
        self.response_header_count = header_count;
        self.response_header_bytes = header_bytes;
        Transition::Ok
    }

    /// `msconnector_transaction_contract_record_body`: count body bytes in
    /// the active P2 (request) or P4 (response). The response counter
    /// saturates; a request counter overflow fails the transaction with
    /// [`ErrorClass::Connector`].
    pub fn record_body(&mut self, response_direction: bool, bytes: usize) -> Transition {
        let expected = if response_direction {
            PHASE_P4
        } else {
            PHASE_P2
        };
        if !self.is_initialized() {
            return Transition::Invalid;
        }
        if !self.is_mutable() {
            return self.closed_transition();
        }
        if self.active_phase != Some(expected) {
            return if self.active_phase.is_none() {
                Transition::LatePhase
            } else {
                Transition::PhaseActive
            };
        }
        if response_direction {
            self.response_body_bytes = counter_add(self.response_body_bytes, bytes);
        } else if let Some(total) = self.request_body_bytes.checked_add(bytes) {
            self.request_body_bytes = total;
        } else {
            let _ = self.fail(ErrorClass::Connector, self.phase_started_at_ms);
            return Transition::Invalid;
        }
        Transition::Ok
    }

    /// `msconnector_transaction_contract_set_response_committed`:
    /// commitment needs a completed P3 and can never be undone.
    pub fn set_response_committed(&mut self, committed: bool) -> Transition {
        if !self.is_initialized() {
            return Transition::Invalid;
        }
        if !self.is_mutable() {
            return self.closed_transition();
        }
        if committed && self.completed_phase_mask & PHASE_MASK_P3 == 0 {
            return Transition::SkippedPhase;
        }
        if self.response_committed && !committed {
            return Transition::Invalid;
        }
        self.response_committed = committed;
        Transition::Ok
    }

    /// `begin_phase_for_route`: start `phase` through the direct or the
    /// companion route, strictly in P1..P4 order.
    fn begin_phase_for_route(&mut self, phase: Phase, companion: bool, now_ms: u64) -> Transition {
        let Some(index) = phase_index(phase).filter(|_| self.is_initialized()) else {
            return Transition::Invalid;
        };
        let now_ms = self.timestamp(now_ms);
        if self.is_cleaned() {
            return Transition::AfterCleanup;
        }
        if is_closed(self.status) {
            return Transition::AfterTerminal;
        }
        let wanted = if companion {
            PhaseRoute::CompanionRequired
        } else {
            PhaseRoute::Direct
        };
        if self.route(phase) != wanted {
            return Transition::UnsupportedPhase;
        }
        if self.active_phase.is_some() {
            return Transition::PhaseActive;
        }
        if self.completed_phase_mask & phase_mask(phase) != 0 {
            return Transition::DuplicatePhase;
        }
        let expected = first_missing_phase_index(self.completed_phase_mask);
        if index > expected {
            return Transition::SkippedPhase;
        }
        if index < expected || (phase == PHASE_P3 && self.response_committed) {
            return Transition::LatePhase;
        }
        self.active_phase = Some(phase);
        self.phase_started_at_ms = now_ms;
        self.status = ContractStatus::PhaseActive;
        Transition::Ok
    }

    /// `msconnector_transaction_contract_begin_phase`: start a phase the
    /// adapter delivers directly.
    pub fn begin_phase(&mut self, phase: Phase, now_ms: u64) -> Transition {
        self.begin_phase_for_route(phase, false, now_ms)
    }

    /// `msconnector_transaction_contract_begin_companion_phase`: start a
    /// phase delivered by the response companion; a direct phase is
    /// [`Transition::UnsupportedPhase`] here.
    pub fn begin_companion_phase(&mut self, phase: Phase, now_ms: u64) -> Transition {
        self.begin_phase_for_route(phase, true, now_ms)
    }

    /// `msconnector_transaction_contract_complete_phase`: finish the active
    /// `phase`; after P4 the contract is completed.
    pub fn complete_phase(&mut self, phase: Phase, now_ms: u64) -> Transition {
        if !self.is_initialized() || phase_index(phase).is_none() {
            return Transition::Invalid;
        }
        let now_ms = self.timestamp(now_ms);
        if self.is_cleaned() {
            return Transition::AfterCleanup;
        }
        if is_closed(self.status) {
            return Transition::AfterTerminal;
        }
        if self.completed_phase_mask & phase_mask(phase) != 0 {
            return Transition::DuplicatePhase;
        }
        if self.active_phase != Some(phase) {
            return if self.active_phase.is_none() {
                Transition::LatePhase
            } else {
                Transition::PhaseActive
            };
        }
        self.active_phase = None;
        self.last_completed_phase = Some(phase);
        self.completed_phase_mask |= phase_mask(phase);
        self.completed_at_ms = now_ms;
        self.status = if self.completed_phase_mask == PHASE_MASK_ALL {
            ContractStatus::Completed
        } else {
            ContractStatus::WaitingForNextPhase
        };
        Transition::Ok
    }

    /// `msconnector_transaction_contract_can_append_body`: body data may be
    /// appended now: its phase is active, or it is the next phase to begin.
    #[must_use]
    pub fn can_append_body(&self, response_direction: bool) -> bool {
        let phase = if response_direction {
            PHASE_P4
        } else {
            PHASE_P2
        };
        if !self.is_mutable() {
            return false;
        }
        self.active_phase == Some(phase)
            || (self.active_phase.is_none()
                && Some(first_missing_phase_index(self.completed_phase_mask)) == phase_index(phase))
    }

    /// `msconnector_transaction_contract_record_decision`: record the
    /// canonical decision of the current phase.
    ///
    /// A kind that needs rule correlation without a rule id turns the
    /// transaction into a terminal invalid engine response and returns
    /// [`Transition::Invalid`]. A terminal policy ends the transaction.
    ///
    /// Intended deviation from C (crate NUL policy, fails closed): a rule id
    /// that contains a NUL byte counts as missing. C would keep the bytes
    /// before the NUL as the rule id.
    pub fn record_decision(
        &mut self,
        kind: DecisionKind,
        rule_id: Option<&str>,
        now_ms: u64,
    ) -> Transition {
        if !self.is_initialized() {
            return Transition::Invalid;
        }
        if !self.is_decision_mutable() {
            return self.closed_transition();
        }
        let now_ms = self.timestamp(now_ms);
        let policy = decision_policy(Some(&*self), kind);
        let rule_id = rule_id.filter(|rule_id| !rule_id.contains('\0'));
        if policy.rule_correlation_required && text_is_empty(rule_id) {
            self.error_phase = self.current_phase();
            self.error_class = ErrorClass::InvalidEngineResponse;
            self.engine_decision = DecisionKind::InvalidEngineResponse;
            self.action =
                decision_policy(Some(&*self), DecisionKind::InvalidEngineResponse).host_action;
            self.rule_id.clear();
            self.terminate(now_ms);
            return Transition::Invalid;
        }
        if !copy_text(&mut self.rule_id, MAX_RULE_ID_LENGTH, rule_id, false) {
            return Transition::Invalid;
        }
        self.engine_decision = kind;
        self.action = policy.host_action;
        self.error_class = error_for_decision(kind);
        if policy.terminal {
            if self.error_class != ErrorClass::None {
                self.error_phase = self.current_phase();
            }
            self.terminate(now_ms);
        }
        Transition::Ok
    }

    /// `msconnector_transaction_contract_cancel`: record a client cancel (or
    /// an upstream disconnect); a completed contract is not cancelled.
    pub fn cancel(&mut self, upstream_disconnect: bool, now_ms: u64) -> Transition {
        if self.status == ContractStatus::Completed {
            return Transition::AfterTerminal;
        }
        let kind = if upstream_disconnect {
            DecisionKind::UpstreamDisconnect
        } else {
            DecisionKind::ClientCancel
        };
        self.record_decision(kind, None, now_ms)
    }

    /// `msconnector_transaction_contract_timeout`: record an engine
    /// timeout; a completed contract does not time out.
    pub fn timeout(&mut self, now_ms: u64) -> Transition {
        if self.status == ContractStatus::Completed {
            return Transition::AfterTerminal;
        }
        self.record_decision(DecisionKind::EngineTimeout, None, now_ms)
    }

    /// `msconnector_transaction_contract_handoff_response_companion`: after
    /// direct P1/P2, hand P3/P4 to the response companion.
    pub fn handoff_response_companion(&mut self, now_ms: u64) -> Transition {
        if !self.is_mutable() {
            return self.closed_transition();
        }
        let now_ms = self.timestamp(now_ms);
        if !self.is_handoff_shape() {
            return Transition::Invalid;
        }
        self.status = ContractStatus::HandedOff;
        self.completed_at_ms = now_ms;
        Transition::Ok
    }

    /// Companion owns P3/P4, no phase is active and exactly P1/P2 are done.
    fn is_handoff_shape(&self) -> bool {
        self.companion_phase_mask == RESPONSE_PHASES
            && self.active_phase.is_none()
            && self.completed_phase_mask == REQUEST_PHASES
    }

    /// `msconnector_transaction_contract_claim_response_companion`: the
    /// response observer claims a handed-off contract exactly once; it then
    /// waits for the companion P3.
    pub fn claim_response_companion(&mut self, now_ms: u64) -> Transition {
        if !self.is_initialized() {
            return Transition::Invalid;
        }
        let now_ms = self.timestamp(now_ms);
        if self.is_cleaned() {
            return Transition::AfterCleanup;
        }
        if self.status != ContractStatus::HandedOff {
            return if self.status == ContractStatus::Terminal {
                Transition::AfterTerminal
            } else {
                Transition::Invalid
            };
        }
        if !self.is_handoff_shape() {
            return Transition::Invalid;
        }
        self.status = ContractStatus::WaitingForNextPhase;
        self.completed_at_ms = now_ms;
        Transition::Ok
    }

    /// `msconnector_transaction_contract_fail`: end the transaction with
    /// the decision for `error_class` and keep that class.
    ///
    /// A body limit is a deny without rule correlation. A terminal rule
    /// decision may still be replaced by an explicit failure (not by a body
    /// limit). [`ErrorClass::None`] is invalid.
    pub fn fail(&mut self, error_class: ErrorClass, now_ms: u64) -> Transition {
        let terminal_rule_failure =
            error_class != ErrorClass::BodyLimit && self.has_terminal_rule_decision();
        if (!self.is_decision_mutable() && !terminal_rule_failure)
            || error_class == ErrorClass::None
        {
            return self.invalid_transition();
        }
        let now_ms = self.timestamp(now_ms);
        let kind = match error_class {
            ErrorClass::BodyLimit => DecisionKind::Block,
            ErrorClass::EngineTimeout => DecisionKind::EngineTimeout,
            ErrorClass::EngineUnavailable => DecisionKind::EngineUnavailable,
            ErrorClass::InvalidEngineResponse => DecisionKind::InvalidEngineResponse,
            ErrorClass::PhaseSequence
            | ErrorClass::Protocol
            | ErrorClass::CorrelationMissing
            | ErrorClass::CorrelationExpired
            | ErrorClass::CorrelationMismatch => DecisionKind::ProtocolError,
            ErrorClass::ClientCancel => DecisionKind::ClientCancel,
            ErrorClass::UpstreamDisconnect => DecisionKind::UpstreamDisconnect,
            ErrorClass::None
            | ErrorClass::EventLimit
            | ErrorClass::Connector
            | ErrorClass::CleanupIncomplete => DecisionKind::ConnectorError,
        };
        if kind == DecisionKind::Block {
            self.error_phase = self.current_phase();
            self.error_class = error_class;
            self.engine_decision = kind;
            self.action = DecisionAction::Deny;
            self.rule_id.clear();
            self.terminate(now_ms);
            return Transition::Ok;
        }
        if terminal_rule_failure {
            self.error_phase = self.last_completed_phase;
            self.error_class = error_class;
            self.engine_decision = kind;
            self.action = decision_policy(Some(&*self), kind).host_action;
            self.rule_id.clear();
            self.active_phase = None;
            self.completed_at_ms = now_ms;
            return Transition::Ok;
        }
        if self.record_decision(kind, None, now_ms) != Transition::Ok {
            return Transition::Invalid;
        }
        self.error_class = error_class;
        Transition::Ok
    }

    /// `msconnector_transaction_contract_supersede_response`: retire a
    /// healthy owner of direct P1/P2 (all phases direct, nothing committed,
    /// no decision) when the host hands the request to another policy.
    pub fn supersede_response(&mut self, now_ms: u64) -> Transition {
        if !self.is_mutable()
            || self.direct_phase_mask != PHASE_MASK_ALL
            || self.companion_phase_mask != 0
            || self.active_phase.is_some()
            || self.completed_phase_mask != REQUEST_PHASES
            || self.response_committed
            || self.error_class != ErrorClass::None
            || self.engine_decision != DecisionKind::Allow
        {
            return Transition::Invalid;
        }
        self.status = ContractStatus::Terminal;
        self.completed_at_ms = self.timestamp(now_ms);
        Transition::Ok
    }

    /// `msconnector_transaction_contract_finish_request_authorization`:
    /// finish a request-authorization scope (direct P1/P2, no companion).
    /// A wrong scope fails with [`ErrorClass::Protocol`], incomplete phases
    /// with [`ErrorClass::PhaseSequence`]; both return
    /// [`Transition::SkippedPhase`].
    pub fn finish_request_authorization(&mut self, now_ms: u64) -> Transition {
        if !self.is_initialized() {
            return Transition::Invalid;
        }
        if self.is_cleaned() {
            return Transition::AfterCleanup;
        }
        let now_ms = self.timestamp(now_ms);
        if !self.has_request_authorization_scope()
            || self.status == ContractStatus::HandedOff
            || self.response_committed
        {
            let _ = self.fail(ErrorClass::Protocol, now_ms);
            return Transition::SkippedPhase;
        }
        if self.status == ContractStatus::Terminal {
            return Transition::Ok;
        }
        if self.active_phase.is_some() || self.completed_phase_mask != REQUEST_PHASES {
            let _ = self.fail(ErrorClass::PhaseSequence, now_ms);
            return Transition::SkippedPhase;
        }
        self.status = ContractStatus::Completed;
        self.completed_at_ms = now_ms;
        Transition::Ok
    }

    /// `msconnector_transaction_contract_finish`: all four phases must be
    /// complete; otherwise the transaction fails ([`ErrorClass::Protocol`]
    /// after a handoff, else [`ErrorClass::PhaseSequence`]) and
    /// [`Transition::SkippedPhase`] is returned. A terminal contract is
    /// already finished.
    pub fn finish(&mut self, now_ms: u64) -> Transition {
        if !self.is_initialized() {
            return Transition::Invalid;
        }
        if self.is_cleaned() {
            return Transition::AfterCleanup;
        }
        let now_ms = self.timestamp(now_ms);
        if self.status == ContractStatus::Terminal {
            return Transition::Ok;
        }
        if self.status == ContractStatus::HandedOff {
            let _ = self.fail(ErrorClass::Protocol, now_ms);
            return Transition::SkippedPhase;
        }
        if self.active_phase.is_some() || self.completed_phase_mask != PHASE_MASK_ALL {
            let _ = self.fail(ErrorClass::PhaseSequence, now_ms);
            return Transition::SkippedPhase;
        }
        self.status = ContractStatus::Completed;
        self.completed_at_ms = now_ms;
        Transition::Ok
    }

    /// `msconnector_transaction_contract_cleanup`: mark the contract
    /// cleaned. An incomplete, non-terminal lifecycle is first failed with
    /// [`ErrorClass::CleanupIncomplete`] and reported as
    /// [`Transition::PrematureCleanup`].
    pub fn cleanup(&mut self, now_ms: u64) -> Transition {
        if !self.is_initialized() {
            return Transition::Invalid;
        }
        if self.is_cleaned() {
            return Transition::AfterCleanup;
        }
        let now_ms = self.timestamp(now_ms);
        let authorized_request = self.has_request_authorization_scope()
            && self.status == ContractStatus::Completed
            && self.completed_phase_mask == REQUEST_PHASES;
        let incomplete = self.status != ContractStatus::Terminal
            && self.completed_phase_mask != PHASE_MASK_ALL
            && !authorized_request;
        if incomplete {
            let _ = self.fail(ErrorClass::CleanupIncomplete, now_ms);
        }
        self.cleanup_started = true;
        self.cleanup_complete = true;
        self.active_phase = None;
        self.cleanup_at_ms = now_ms;
        self.status = ContractStatus::Cleaned;
        if incomplete {
            Transition::PrematureCleanup
        } else {
            Transition::Ok
        }
    }

    /// `msconnector_transaction_contract_is_terminal`: initialized and
    /// terminal, handed off, cleaned or completed.
    #[must_use]
    pub fn is_terminal(&self) -> bool {
        self.is_initialized()
            && matches!(
                self.status,
                ContractStatus::Terminal
                    | ContractStatus::HandedOff
                    | ContractStatus::Cleaned
                    | ContractStatus::Completed
            )
    }
}

/// `copy_canonical_transaction_id`: store a valid host transaction id
/// ([`validate_transaction_id_bytes`]) unchanged.
fn copy_canonical_transaction_id(out: &mut String, value: Option<&str>) -> bool {
    match value {
        Some(value) if validate_transaction_id_bytes(Some(value.as_bytes())) => {
            value.clone_into(out);
            true
        }
        _ => false,
    }
}

/// `make_canonical_transaction_id`: `txc-<now_ms>-<sequence>`, both as 16
/// hex digits; fails (clearing `out`) once the sequence is exhausted.
fn make_canonical_transaction_id(out: &mut String, now_ms: u64) -> bool {
    // compare_exchange_weak works on both the MSRV and newer toolchains where
    // fetch_update has been renamed; keep overflow rejection and uniqueness.
    let mut sequence = CANONICAL_SEQUENCE.load(Ordering::Relaxed);
    loop {
        let Some(next) = sequence.checked_add(1) else {
            out.clear();
            return false;
        };
        match CANONICAL_SEQUENCE.compare_exchange_weak(
            sequence,
            next,
            Ordering::Relaxed,
            Ordering::Relaxed,
        ) {
            Ok(_) => {
                *out = format!("txc-{now_ms:016x}-{sequence:016x}");
                return true;
            }
            Err(current) => sequence = current,
        }
    }
}

/// `msconnector_transaction_correlation_entry`: one slot of a
/// [`CorrelationRegistry`]. [`Default`] is the free (wiped) slot.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CorrelationEntry {
    /// The slot holds a registered request.
    pub occupied: bool,
    /// A response has claimed the request.
    pub claimed: bool,
    /// The mapping is expired at and after this time.
    pub expires_at_ms: u64,
    /// Copy of the registered request contract.
    pub transaction: Contract,
}

/// `msconnector_transaction_correlation_registry`: a fixed table of
/// [`CORRELATION_CAPACITY`] request-to-response-companion mappings.
///
/// Every operation holds the lock for its whole run, as C does with its
/// spin lock. A claimed response is copied out, so expiry or release never
/// invalidates a caller-owned record. No operation panics while it holds
/// the lock; should the lock still be poisoned, the table is used as it is,
/// because every slot is only ever replaced as a whole.
#[derive(Debug)]
pub struct CorrelationRegistry {
    entries: Mutex<Box<[CorrelationEntry]>>,
}

impl Default for CorrelationRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl CorrelationRegistry {
    /// `msconnector_transaction_correlation_registry_init`: an empty
    /// registry. Re-initializing a C registry in place corresponds to
    /// replacing the value.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: Mutex::new(
                (0..CORRELATION_CAPACITY)
                    .map(|_| CorrelationEntry::default())
                    .collect(),
            ),
        }
    }

    /// `correlation_registry_lock`.
    fn lock(&self) -> MutexGuard<'_, Box<[CorrelationEntry]>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A copy of every slot in slot order. C callers read the registry
    /// struct directly; this is the read-only counterpart.
    #[must_use]
    pub fn entries(&self) -> Vec<CorrelationEntry> {
        self.lock().to_vec()
    }

    /// `msconnector_transaction_correlation_expire`: fail
    /// ([`ErrorClass::CorrelationExpired`]), clean up and wipe every
    /// occupied slot that is expired at `now_ms`, claimed or not; returns
    /// the number of wiped slots.
    pub fn expire(&self, now_ms: u64) -> usize {
        expire_locked(&mut self.lock(), now_ms)
    }

    /// `msconnector_transaction_correlation_register_request`: store a
    /// copy of a request that completed P1 and P2, waits for the next
    /// phase and has response companion phases, for `ttl_ms` (`> 0`, and
    /// `now_ms + ttl_ms` must not overflow).
    ///
    /// Expired slots are wiped first. A request whose transaction id is
    /// already registered is a [`Transition::DuplicatePhase`]; without a
    /// free slot the result is [`Transition::Capacity`]. A connector, host
    /// or transaction id with a NUL byte is rejected (crate NUL policy).
    pub fn register_request(&self, transaction: &Contract, now_ms: u64, ttl_ms: u64) -> Transition {
        if ttl_ms == 0
            || transaction.completed_phase_mask != REQUEST_PHASES
            || transaction.status != ContractStatus::WaitingForNextPhase
            || transaction.companion_phase_mask == 0
            || has_nul(&transaction.transaction_id)
            || has_nul(&transaction.connector_id)
            || has_nul(&transaction.host_id)
        {
            return Transition::Invalid;
        }
        let Some(expires_at_ms) = now_ms.checked_add(ttl_ms) else {
            return Transition::Invalid;
        };
        let mut entries = self.lock();
        expire_locked(&mut entries, now_ms);
        let mut free_index = None;
        for (index, entry) in entries.iter().enumerate() {
            if !entry.occupied && free_index.is_none() {
                free_index = Some(index);
                continue;
            }
            if entry.occupied && entry.transaction.transaction_id == transaction.transaction_id {
                return Transition::DuplicatePhase;
            }
        }
        let Some(index) = free_index else {
            return Transition::Capacity;
        };
        entries[index] = CorrelationEntry {
            occupied: true,
            claimed: false,
            expires_at_ms,
            transaction: transaction.clone(),
        };
        Transition::Ok
    }

    /// `msconnector_transaction_correlation_claim_response`: copy the
    /// registered request with this transaction id into `out` and mark it
    /// claimed.
    ///
    /// `out` is reset to [`Default`] first. Missing or empty ids are
    /// [`Transition::Invalid`] (an id with a NUL byte as well, crate NUL
    /// policy). An expired mapping is failed, cleaned up and wiped
    /// ([`Transition::CorrelationExpired`]); another connector or host is a
    /// [`Transition::CorrelationMismatch`]; a second claim is a
    /// [`Transition::DuplicatePhase`]. Without a mapping, expired slots are
    /// wiped and the result is [`Transition::CorrelationMissing`]. C's
    /// `NULL` registry or `out` has no counterpart.
    pub fn claim_response(
        &self,
        transaction_id: Option<&str>,
        connector_id: Option<&str>,
        host_id: Option<&str>,
        now_ms: u64,
        out: &mut Contract,
    ) -> Transition {
        *out = Contract::default();
        let (Some(transaction_id), Some(connector_id), Some(host_id)) = (
            registry_id(transaction_id),
            registry_id(connector_id),
            registry_id(host_id),
        ) else {
            return Transition::Invalid;
        };
        let mut entries = self.lock();
        for entry in entries.iter_mut() {
            if !entry.occupied || entry.transaction.transaction_id != transaction_id {
                continue;
            }
            if entry.expires_at_ms <= now_ms {
                let failure = entry
                    .transaction
                    .fail(ErrorClass::CorrelationExpired, now_ms);
                let cleanup = entry.transaction.cleanup(now_ms);
                if failure == Transition::Invalid || cleanup == Transition::Invalid {
                    return Transition::Invalid;
                }
                *entry = CorrelationEntry::default();
                return Transition::CorrelationExpired;
            }
            if entry.transaction.companion_phase_mask == 0
                || entry.transaction.connector_id != connector_id
                || entry.transaction.host_id != host_id
            {
                return Transition::CorrelationMismatch;
            }
            if entry.claimed {
                return Transition::DuplicatePhase;
            }
            entry.claimed = true;
            out.clone_from(&entry.transaction);
            return Transition::Ok;
        }
        expire_locked(&mut entries, now_ms);
        Transition::CorrelationMissing
    }

    /// `msconnector_transaction_correlation_release`: release the claimed
    /// mapping of a terminal response snapshot, clean up the snapshot and
    /// wipe the slot; returns the cleanup result.
    ///
    /// The snapshot's ids must be set (and NUL free, crate NUL policy).
    /// Another connector or host is a [`Transition::CorrelationMismatch`];
    /// an expired mapping is wiped ([`Transition::CorrelationExpired`],
    /// the snapshot stays as it is); an unclaimed mapping or a snapshot
    /// that is not terminal is a [`Transition::PrematureCleanup`].
    pub fn release(&self, transaction: &mut Contract, now_ms: u64) -> Transition {
        if registry_id(Some(&transaction.transaction_id)).is_none()
            || registry_id(Some(&transaction.connector_id)).is_none()
            || registry_id(Some(&transaction.host_id)).is_none()
        {
            return Transition::Invalid;
        }
        let mut entries = self.lock();
        for entry in entries.iter_mut() {
            if !entry.occupied || entry.transaction.transaction_id != transaction.transaction_id {
                continue;
            }
            if entry.transaction.connector_id != transaction.connector_id
                || entry.transaction.host_id != transaction.host_id
            {
                return Transition::CorrelationMismatch;
            }
            if entry.expires_at_ms <= now_ms {
                wipe_entry(entry, ErrorClass::CorrelationExpired, now_ms);
                return Transition::CorrelationExpired;
            }
            if !entry.claimed || !transaction.is_terminal() {
                return Transition::PrematureCleanup;
            }
            let cleanup = transaction.cleanup(now_ms);
            *entry = CorrelationEntry::default();
            return cleanup;
        }
        Transition::CorrelationMissing
    }

    /// `msconnector_transaction_correlation_revoke_request`: remove a
    /// mapping that no response has claimed yet (rollback of a failed
    /// handoff); the stored copy fails with [`ErrorClass::Connector`]
    /// before it is wiped.
    ///
    /// Ids as in [`CorrelationRegistry::claim_response`]. Another
    /// connector or host is a [`Transition::CorrelationMismatch`], a
    /// claimed mapping a [`Transition::PrematureCleanup`]; expiry is not
    /// checked.
    pub fn revoke_request(
        &self,
        transaction_id: Option<&str>,
        connector_id: Option<&str>,
        host_id: Option<&str>,
        now_ms: u64,
    ) -> Transition {
        let (Some(transaction_id), Some(connector_id), Some(host_id)) = (
            registry_id(transaction_id),
            registry_id(connector_id),
            registry_id(host_id),
        ) else {
            return Transition::Invalid;
        };
        let mut entries = self.lock();
        for entry in entries.iter_mut() {
            if !entry.occupied || entry.transaction.transaction_id != transaction_id {
                continue;
            }
            if entry.transaction.connector_id != connector_id
                || entry.transaction.host_id != host_id
            {
                return Transition::CorrelationMismatch;
            }
            if entry.claimed {
                return Transition::PrematureCleanup;
            }
            wipe_entry(entry, ErrorClass::Connector, now_ms);
            return Transition::Ok;
        }
        Transition::CorrelationMissing
    }
}

/// A text value with a NUL byte, which C would cut at the NUL.
fn has_nul(value: &str) -> bool {
    value.as_bytes().contains(&0)
}

/// A required registry id: C rejects `NULL` and empty text; a value with a
/// NUL byte is rejected as well (crate NUL policy, C would compare only the
/// text before the NUL).
fn registry_id(value: Option<&str>) -> Option<&str> {
    value.filter(|value| !value.is_empty() && !has_nul(value))
}

/// Fail and clean up the stored copy, ignoring both results as C does,
/// then wipe the slot.
fn wipe_entry(entry: &mut CorrelationEntry, error_class: ErrorClass, now_ms: u64) {
    let _ = entry.transaction.fail(error_class, now_ms);
    let _ = entry.transaction.cleanup(now_ms);
    *entry = CorrelationEntry::default();
}

/// `correlation_registry_expire_locked`: wipe every occupied slot that is
/// expired at `now_ms`; returns their number.
fn expire_locked(entries: &mut [CorrelationEntry], now_ms: u64) -> usize {
    let mut expired = 0;
    for entry in entries
        .iter_mut()
        .filter(|entry| entry.occupied && entry.expires_at_ms <= now_ms)
    {
        wipe_entry(entry, ErrorClass::CorrelationExpired, now_ms);
        expired += 1;
    }
    expired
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

    fn admitted(profile: Option<&Profile<'_>>, mode: Mode) -> Contract {
        let mut contract = Contract::default();
        assert_eq!(
            contract.init(profile, Some("tx-1"), Some("nginx"), Some("h1"), mode, 1000),
            Transition::Ok
        );
        contract
    }

    fn run_phase(contract: &mut Contract, phase: Phase, now: u64) {
        assert_eq!(
            contract.begin_phase(phase, now),
            Transition::Ok,
            "{phase:?}"
        );
        assert_eq!(
            contract.complete_phase(phase, now + 1),
            Transition::Ok,
            "{phase:?}"
        );
    }

    #[test]
    fn init_admits_and_defaults() {
        let contract = admitted(None, Mode::Strict);
        assert_eq!(contract.transaction_id, "tx-1");
        assert_eq!(
            (contract.connector_id.as_str(), contract.host_id.as_str()),
            ("nginx", "h1")
        );
        assert!(contract
            .canonical_transaction_id
            .starts_with("txc-00000000000003e8-"));
        assert_eq!(contract.canonical_transaction_id.len(), 37);
        assert_eq!(contract.status, ContractStatus::New);
        assert_eq!(contract.active_phase, None);
        assert!(!contract.is_terminal());

        let mut contract = Contract::default();
        assert_eq!(
            contract.init(None, Some("t"), None, Some(""), Mode::Safe, 5),
            Transition::Ok
        );
        assert_eq!(
            (contract.connector_id.as_str(), contract.host_id.as_str()),
            ("common", "common")
        );
        let profile = Profile {
            profile_id: 3,
            connector_id: Some("envoy"),
            host_adapter_id: None,
            ..Profile::default()
        };
        assert_eq!(
            contract.init(Some(&profile), Some("t"), None, Some("h"), Mode::Safe, 5),
            Transition::Ok
        );
        assert_eq!(
            (contract.connector_id.as_str(), contract.host_id.as_str()),
            ("envoy", "h")
        );
        // A profile without a host adapter id and no host id: not admitted.
        assert_eq!(
            contract.init(Some(&profile), Some("t"), None, None, Mode::Safe, 5),
            Transition::Invalid
        );
        assert_eq!(contract, Contract::default());
    }

    #[test]
    fn init_rejects_bad_ids() {
        let long_connector = "c".repeat(CONNECTOR_ID_SIZE);
        let cases: [(Option<&str>, Option<&str>); 5] = [
            (None, None),
            (Some(""), None),
            (Some(" tx"), None),
            (Some("tx\0"), None),
            (Some("tx"), Some(long_connector.as_str())),
        ];
        for (id, connector) in cases {
            let mut contract = admitted(None, Mode::Safe);
            assert_eq!(
                contract.init(None, id, connector, None, Mode::Safe, 9),
                Transition::Invalid,
                "{id:?}"
            );
            assert_eq!(contract, Contract::default());
            assert_eq!(contract.begin_phase(PHASE_P1, 10), Transition::Invalid);
            assert_eq!(contract.cleanup(10), Transition::Invalid);
        }
    }

    #[test]
    fn full_lifecycle() {
        let mut contract = admitted(None, Mode::Safe);
        for (index, phase) in [PHASE_P1, PHASE_P2, PHASE_P3, PHASE_P4]
            .into_iter()
            .enumerate()
        {
            run_phase(&mut contract, phase, 2000 + 10 * index as u64);
        }
        assert_eq!(contract.status, ContractStatus::Completed);
        assert_eq!(contract.completed_phase_mask, PHASE_MASK_ALL);
        assert_eq!(contract.finish(3000), Transition::Ok);
        assert!(contract.is_terminal());
        assert_eq!(contract.cleanup(3001), Transition::Ok);
        assert_eq!(contract.status, ContractStatus::Cleaned);
        assert_eq!(contract.cleanup(3002), Transition::AfterCleanup);
        assert_eq!(
            contract.begin_phase(PHASE_P1, 3003),
            Transition::AfterCleanup
        );
    }

    #[test]
    fn phase_order_is_strict() {
        let mut contract = admitted(None, Mode::Safe);
        assert_eq!(contract.begin_phase(PHASE_P2, 1), Transition::SkippedPhase);
        assert_eq!(contract.complete_phase(PHASE_P1, 1), Transition::LatePhase);
        assert_eq!(contract.begin_phase(Phase::Logging, 1), Transition::Invalid);
        assert_eq!(contract.begin_phase(PHASE_P1, 1), Transition::Ok);
        assert_eq!(contract.begin_phase(PHASE_P2, 1), Transition::PhaseActive);
        assert_eq!(
            contract.complete_phase(PHASE_P2, 1),
            Transition::PhaseActive
        );
        assert_eq!(contract.complete_phase(PHASE_P1, 1), Transition::Ok);
        assert_eq!(
            contract.begin_phase(PHASE_P1, 1),
            Transition::DuplicatePhase
        );
        assert_eq!(
            contract.complete_phase(PHASE_P1, 1),
            Transition::DuplicatePhase
        );
        // Timestamps never move backwards.
        assert_eq!(contract.phase_started_at_ms, 1000);
        assert_eq!(contract.completed_at_ms, 1000);
    }

    #[test]
    fn routes_and_companion_handoff() {
        let profile = Profile {
            profile_id: 5,
            connector_id: Some("envoy"),
            host_adapter_id: Some("ext_authz"),
            direct_phase_mask: PHASE_MASK_P1 | PHASE_MASK_P2,
            companion_phase_mask: PHASE_MASK_P3 | PHASE_MASK_P4,
            ..Profile::default()
        };
        let mut contract = admitted(Some(&profile), Mode::Safe);
        assert_eq!(
            contract.begin_companion_phase(PHASE_P1, 1),
            Transition::UnsupportedPhase
        );
        run_phase(&mut contract, PHASE_P1, 1);
        assert_eq!(contract.handoff_response_companion(2), Transition::Invalid);
        run_phase(&mut contract, PHASE_P2, 3);
        assert_eq!(
            contract.begin_phase(PHASE_P3, 5),
            Transition::UnsupportedPhase
        );
        assert_eq!(contract.claim_response_companion(5), Transition::Invalid);
        assert_eq!(contract.handoff_response_companion(5), Transition::Ok);
        assert_eq!(contract.status, ContractStatus::HandedOff);
        assert!(contract.is_terminal());
        assert_eq!(
            contract.begin_companion_phase(PHASE_P3, 6),
            Transition::AfterTerminal
        );
        assert_eq!(contract.claim_response_companion(6), Transition::Ok);
        assert_eq!(contract.claim_response_companion(6), Transition::Invalid);
        assert_eq!(contract.begin_companion_phase(PHASE_P3, 7), Transition::Ok);
        assert_eq!(contract.complete_phase(PHASE_P3, 8), Transition::Ok);
        assert_eq!(contract.begin_companion_phase(PHASE_P4, 9), Transition::Ok);
        assert_eq!(contract.complete_phase(PHASE_P4, 10), Transition::Ok);
        assert_eq!(contract.finish(11), Transition::Ok);
    }

    #[test]
    fn handoff_can_still_fail_and_finish_rejects_it() {
        let profile = Profile {
            profile_id: 2,
            connector_id: Some("c"),
            host_adapter_id: Some("h"),
            direct_phase_mask: PHASE_MASK_P1 | PHASE_MASK_P2,
            companion_phase_mask: PHASE_MASK_P3 | PHASE_MASK_P4,
            ..Profile::default()
        };
        let mut contract = admitted(Some(&profile), Mode::Safe);
        run_phase(&mut contract, PHASE_P1, 1);
        run_phase(&mut contract, PHASE_P2, 3);
        assert_eq!(contract.handoff_response_companion(5), Transition::Ok);
        assert_eq!(contract.finish(6), Transition::SkippedPhase);
        assert_eq!(contract.status, ContractStatus::Terminal);
        assert_eq!(contract.error_class, ErrorClass::Protocol);
        assert_eq!(contract.action, DecisionAction::Deny);
    }

    #[test]
    fn body_accounting() {
        let mut contract = admitted(None, Mode::Safe);
        assert!(!contract.can_append_body(false));
        assert_eq!(contract.record_body(false, 1), Transition::LatePhase);
        run_phase(&mut contract, PHASE_P1, 1);
        assert!(contract.can_append_body(false));
        assert!(!contract.can_append_body(true));
        assert_eq!(contract.begin_phase(PHASE_P2, 2), Transition::Ok);
        assert_eq!(contract.record_body(true, 1), Transition::PhaseActive);
        assert_eq!(contract.record_body(false, 7), Transition::Ok);
        assert_eq!(contract.record_body(false, usize::MAX), Transition::Invalid);
        assert_eq!(contract.status, ContractStatus::Terminal);
        assert_eq!(contract.error_class, ErrorClass::Connector);
        assert_eq!(contract.request_body_bytes, 7);
        assert_eq!(contract.record_body(false, 1), Transition::AfterTerminal);

        let mut contract = admitted(None, Mode::Safe);
        run_phase(&mut contract, PHASE_P1, 1);
        run_phase(&mut contract, PHASE_P2, 1);
        run_phase(&mut contract, PHASE_P3, 1);
        assert_eq!(contract.begin_phase(PHASE_P4, 1), Transition::Ok);
        assert_eq!(contract.record_body(true, usize::MAX), Transition::Ok);
        assert_eq!(contract.record_body(true, usize::MAX), Transition::Ok);
        assert_eq!(contract.response_body_bytes, u64::MAX);
    }

    #[test]
    fn response_commitment() {
        let mut contract = admitted(None, Mode::Safe);
        assert_eq!(
            contract.set_response_committed(true),
            Transition::SkippedPhase
        );
        assert_eq!(contract.set_response_committed(false), Transition::Ok);
        run_phase(&mut contract, PHASE_P1, 1);
        run_phase(&mut contract, PHASE_P2, 1);
        assert_eq!(
            contract.set_response_committed(true),
            Transition::SkippedPhase
        );
        run_phase(&mut contract, PHASE_P3, 1);
        assert_eq!(contract.set_response_committed(true), Transition::Ok);
        assert_eq!(contract.set_response_committed(false), Transition::Invalid);
        assert!(contract.response_committed);
    }

    #[test]
    fn metadata_limits_and_partial_writes() {
        let mut contract = admitted(None, Mode::Safe);
        assert_eq!(
            contract.record_request_metadata(Some("GET"), Some("/"), None, 3, 40),
            Transition::Ok
        );
        let long_uri = "u".repeat(URI_SIZE);
        // As in C: the method is replaced before the URI fails.
        assert_eq!(
            contract.record_request_metadata(Some("POST"), Some(&long_uri), None, 3, 40),
            Transition::Invalid
        );
        assert_eq!(
            (
                contract.request_method.as_str(),
                contract.request_uri.as_slice()
            ),
            ("POST", b"".as_slice())
        );
        assert!(!contract.is_terminal());
        assert_eq!(
            contract.record_response_metadata(99, None, 0, 0),
            Transition::Invalid
        );
        assert_eq!(
            contract.record_response_metadata(200, Some("text/html"), 1, 10),
            Transition::Ok
        );
        assert_eq!(
            contract.record_request_metadata(Some("GET"), Some("/"), None, MAX_HEADER_COUNT + 1, 0),
            Transition::Invalid
        );
        assert_eq!(contract.status, ContractStatus::Terminal);
        assert_eq!(contract.error_class, ErrorClass::Protocol);
        assert_eq!(
            contract.record_response_metadata(200, None, 0, 0),
            Transition::Invalid
        );
    }

    #[test]
    fn rule_decisions() {
        let mut contract = admitted(None, Mode::Safe);
        run_phase(&mut contract, PHASE_P1, 1);
        assert_eq!(
            contract.record_decision(DecisionKind::LogOnly, Some("900"), 2),
            Transition::Ok
        );
        assert_eq!(contract.status, ContractStatus::WaitingForNextPhase);
        assert_eq!(contract.rule_id, "900");
        assert_eq!(
            contract.record_decision(DecisionKind::Block, Some("942100"), 3),
            Transition::Ok
        );
        assert_eq!(
            (contract.status, contract.action),
            (ContractStatus::Terminal, DecisionAction::Deny)
        );
        assert_eq!(
            contract.record_decision(DecisionKind::Allow, None, 4),
            Transition::AfterTerminal
        );

        for rule_id in [None, Some(""), Some("\0x"), Some("94\x001")] {
            let mut contract = admitted(None, Mode::Safe);
            assert_eq!(contract.begin_phase(PHASE_P1, 1), Transition::Ok);
            assert_eq!(
                contract.record_decision(DecisionKind::Block, rule_id, 2),
                Transition::Invalid,
                "{rule_id:?}"
            );
            assert_eq!(
                contract.engine_decision,
                DecisionKind::InvalidEngineResponse
            );
            assert_eq!(contract.error_phase, Some(PHASE_P1));
            assert_eq!(
                (contract.status, contract.action),
                (ContractStatus::Terminal, DecisionAction::Deny)
            );
        }
    }

    #[test]
    fn enforce_depends_on_mode_and_commitment() {
        let safe = admitted(None, Mode::Safe);
        let strict = admitted(None, Mode::Strict);
        let policy = |contract: Option<&Contract>| decision_policy(contract, DecisionKind::Enforce);
        assert_eq!(policy(Some(&strict)).host_action, DecisionAction::Deny);
        assert_eq!(policy(Some(&safe)).host_action, DecisionAction::LogOnly);
        assert!(!policy(Some(&safe)).terminal);
        assert_eq!(policy(None).event_type, "enforce_downgraded_log_only");
        let mut committed = strict.clone();
        committed.response_committed = true;
        assert_eq!(
            policy(Some(&committed)).host_action,
            DecisionAction::LogOnly
        );
        assert!(policy(Some(&committed)).terminal);
        committed.strict_post_commit_action = true;
        assert_eq!(policy(Some(&committed)).host_action, DecisionAction::Deny);
        assert_eq!(
            decision_policy(Some(&committed), DecisionKind::EngineTimeout).fail_policy,
            FailPolicy::StopIo
        );
        assert!(!decision_policy(None, DecisionKind::Allow).cleanup_required);
    }

    #[test]
    fn failures() {
        let mut contract = admitted(None, Mode::Safe);
        assert_eq!(contract.fail(ErrorClass::None, 1), Transition::Invalid);
        assert_eq!(contract.timeout(2), Transition::Ok);
        assert_eq!(
            (contract.engine_decision, contract.error_class),
            (DecisionKind::EngineTimeout, ErrorClass::EngineTimeout)
        );
        assert_eq!(contract.cancel(false, 3), Transition::AfterTerminal);

        // A terminal rule decision may be replaced by an explicit failure.
        let mut contract = admitted(None, Mode::Safe);
        run_phase(&mut contract, PHASE_P1, 1);
        assert_eq!(
            contract.record_decision(DecisionKind::Block, Some("1"), 3),
            Transition::Ok
        );
        assert_eq!(contract.fail(ErrorClass::BodyLimit, 4), Transition::Invalid);
        assert_eq!(contract.fail(ErrorClass::EventLimit, 4), Transition::Ok);
        assert_eq!(
            (contract.engine_decision, contract.error_class),
            (DecisionKind::ConnectorError, ErrorClass::EventLimit)
        );
        assert!(contract.rule_id.is_empty());
        assert_eq!(contract.fail(ErrorClass::Protocol, 5), Transition::Invalid);

        let mut contract = admitted(None, Mode::Safe);
        assert_eq!(contract.begin_phase(PHASE_P1, 1), Transition::Ok);
        assert_eq!(contract.fail(ErrorClass::BodyLimit, 2), Transition::Ok);
        assert_eq!(
            (contract.engine_decision, contract.action),
            (DecisionKind::Block, DecisionAction::Deny)
        );
        assert_eq!(contract.error_phase, Some(PHASE_P1));
    }

    #[test]
    fn request_authorization_and_supersede() {
        let scope = Profile {
            profile_id: 4,
            connector_id: Some("auth"),
            host_adapter_id: Some("h"),
            direct_phase_mask: PHASE_MASK_P1 | PHASE_MASK_P2,
            ..Profile::default()
        };
        let mut contract = admitted(Some(&scope), Mode::Safe);
        run_phase(&mut contract, PHASE_P1, 1);
        assert_eq!(
            contract.finish_request_authorization(2),
            Transition::SkippedPhase
        );
        assert_eq!(contract.error_class, ErrorClass::PhaseSequence);

        let mut contract = admitted(Some(&scope), Mode::Safe);
        run_phase(&mut contract, PHASE_P1, 1);
        run_phase(&mut contract, PHASE_P2, 3);
        assert_eq!(contract.finish_request_authorization(5), Transition::Ok);
        assert_eq!(contract.cleanup(6), Transition::Ok);

        let mut contract = admitted(None, Mode::Safe);
        assert_eq!(
            contract.finish_request_authorization(5),
            Transition::SkippedPhase
        );
        assert_eq!(contract.error_class, ErrorClass::Protocol);

        let all = Profile {
            direct_phase_mask: PHASE_MASK_ALL,
            ..scope
        };
        let mut contract = admitted(Some(&all), Mode::Safe);
        assert_eq!(contract.supersede_response(1), Transition::Invalid);
        run_phase(&mut contract, PHASE_P1, 1);
        run_phase(&mut contract, PHASE_P2, 3);
        assert_eq!(contract.supersede_response(5), Transition::Ok);
        assert_eq!(
            (contract.status, contract.engine_decision),
            (ContractStatus::Terminal, DecisionKind::Allow)
        );
        assert_eq!(contract.cleanup(6), Transition::Ok);
    }

    #[test]
    fn premature_cleanup_is_a_failure() {
        let mut contract = admitted(None, Mode::Strict);
        run_phase(&mut contract, PHASE_P1, 1);
        assert_eq!(contract.cleanup(5), Transition::PrematureCleanup);
        assert_eq!(contract.status, ContractStatus::Cleaned);
        assert_eq!(contract.error_class, ErrorClass::CleanupIncomplete);
        assert_eq!(contract.engine_decision, DecisionKind::ConnectorError);
        assert!(contract.cleanup_started && contract.cleanup_complete);
    }

    #[test]
    fn zero_timestamps_use_the_fallback_clock() {
        let mut contract = Contract::default();
        assert_eq!(
            contract.init(None, Some("t"), None, None, Mode::Safe, 0),
            Transition::Ok
        );
        assert!(contract.created_at_ms > 0);
        let created = contract.created_at_ms;
        assert_eq!(contract.begin_phase(PHASE_P1, 0), Transition::Ok);
        assert!(contract.phase_started_at_ms >= created);
        assert_eq!(contract.complete_phase(PHASE_P1, 1), Transition::Ok);
        assert!(contract.completed_at_ms >= contract.phase_started_at_ms);
        assert!(clock_now_ms() >= 1);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_fallback_clock_is_clock_monotonic() {
        let before = crate::os::monotonic_ms().expect("CLOCK_MONOTONIC is readable");
        let now = clock_now_ms();
        let after = crate::os::monotonic_ms().expect("CLOCK_MONOTONIC is readable");
        assert!(
            before <= now && now <= after,
            "{before} <= {now} <= {after}"
        );
    }

    #[test]
    fn text_values_with_nul_are_rejected() {
        let mut contract = admitted(None, Mode::Safe);
        assert_eq!(
            contract.record_request_metadata(Some("GET"), Some("/a\0b"), None, 0, 0),
            Transition::Invalid
        );
        assert!(contract.request_uri.is_empty());
        let mut contract = Contract::default();
        assert_eq!(
            contract.init(None, Some("t"), Some("a\0b"), None, Mode::Safe, 1),
            Transition::Invalid
        );
    }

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

    const SPLIT: Profile<'static> = Profile {
        profile_id: 7,
        profile_name: Some("split"),
        connector_id: Some("envoy"),
        host_adapter_id: Some("ext_authz"),
        direct_phase_mask: PHASE_MASK_P1 | PHASE_MASK_P2,
        companion_phase_mask: PHASE_MASK_P3 | PHASE_MASK_P4,
        strict_post_commit_action: 0,
        private_default_binding: 0,
    };

    /// A split-profile request that completed P1 and P2 directly.
    fn companion_request(
        transaction_id: &str,
        connector_id: Option<&str>,
        host_id: Option<&str>,
    ) -> Contract {
        let mut contract = Contract::default();
        assert_eq!(
            contract.init(
                Some(&SPLIT),
                Some(transaction_id),
                connector_id,
                host_id,
                Mode::Strict,
                100
            ),
            Transition::Ok
        );
        run_phase(&mut contract, Phase::RequestHeaders, 101);
        run_phase(&mut contract, Phase::RequestBody, 102);
        assert_eq!(contract.status, ContractStatus::WaitingForNextPhase);
        contract
    }

    fn run_companion_phase(contract: &mut Contract, phase: Phase, now: u64) {
        assert_eq!(
            contract.begin_companion_phase(phase, now),
            Transition::Ok,
            "{phase:?}"
        );
        assert_eq!(
            contract.complete_phase(phase, now + 1),
            Transition::Ok,
            "{phase:?}"
        );
    }

    fn all_free(registry: &CorrelationRegistry) -> bool {
        registry
            .entries()
            .iter()
            .all(|entry| *entry == CorrelationEntry::default())
    }

    #[test]
    fn correlation_registry_lifecycle() {
        const ENVOY_HOST: Option<&str> = Some("ext_authz@127.0.0.1:9191");
        const TRAEFIK_HOST: Option<&str> = Some("forwardAuth@127.0.0.1:9192");
        let registry = CorrelationRegistry::new();
        let first = companion_request("tx-corr-1", None, ENVOY_HOST);
        let second = companion_request("tx-corr-2", Some("traefik"), TRAEFIK_HOST);
        let mut claimed = Contract::default();

        assert_eq!(registry.entries().len(), CORRELATION_CAPACITY);
        assert!(all_free(&registry));
        assert_eq!(
            registry.claim_response(
                Some("missing"),
                Some("envoy"),
                ENVOY_HOST,
                100,
                &mut claimed
            ),
            Transition::CorrelationMissing
        );
        assert_eq!(registry.register_request(&first, 200, 50), Transition::Ok);
        assert_eq!(
            registry.register_request(&first, 200, 50),
            Transition::DuplicatePhase
        );
        assert_eq!(
            registry.claim_response(
                Some("tx-corr-1"),
                Some("traefik"),
                TRAEFIK_HOST,
                201,
                &mut claimed
            ),
            Transition::CorrelationMismatch
        );
        assert_eq!(
            registry.claim_response(
                Some("tx-corr-1"),
                Some("envoy"),
                ENVOY_HOST,
                202,
                &mut claimed
            ),
            Transition::Ok
        );
        assert_eq!(claimed, first);
        assert_eq!(
            registry.claim_response(
                Some("tx-corr-1"),
                Some("envoy"),
                ENVOY_HOST,
                202,
                &mut claimed
            ),
            Transition::DuplicatePhase
        );
        assert_eq!(claimed, Contract::default());
        let mut snapshot = registry.entries()[0].transaction.clone();
        assert!(registry.entries()[0].claimed);
        run_companion_phase(&mut snapshot, Phase::ResponseHeaders, 203);
        run_companion_phase(&mut snapshot, Phase::ResponseBody, 204);
        assert_eq!(snapshot.finish(205), Transition::Ok);
        assert_eq!(registry.release(&mut snapshot, 206), Transition::Ok);
        assert_eq!(snapshot.status, ContractStatus::Cleaned);
        assert!(all_free(&registry));

        assert_eq!(registry.register_request(&first, 207, 50), Transition::Ok);
        assert_eq!(
            registry.claim_response(
                Some("tx-corr-1"),
                Some("envoy"),
                ENVOY_HOST,
                208,
                &mut claimed
            ),
            Transition::Ok
        );
        let mut wrong = claimed.clone();
        "wrong-host".clone_into(&mut wrong.host_id);
        assert_eq!(
            registry.release(&mut wrong, 209),
            Transition::CorrelationMismatch
        );
        assert_eq!(claimed.cancel(false, 210), Transition::Ok);
        assert_eq!(registry.release(&mut claimed, 211), Transition::Ok);

        assert_eq!(registry.register_request(&second, 300, 10), Transition::Ok);
        assert_eq!(
            registry.claim_response(
                Some("tx-corr-2"),
                Some("traefik"),
                TRAEFIK_HOST,
                311,
                &mut claimed
            ),
            Transition::CorrelationExpired
        );
        assert_eq!(claimed, Contract::default());
        assert!(all_free(&registry));
        assert_eq!(registry.expire(400), 0);
    }

    #[test]
    fn parallel_registration_and_stream_reuse() {
        let registry = CorrelationRegistry::new();
        let mut a = companion_request("stream-a", None, None);
        let b = companion_request("stream-b", None, None);
        let mut claimed = Contract::default();

        let (first, second) = std::thread::scope(|scope| {
            let first = scope.spawn(|| registry.register_request(&a, 10, 100));
            let second = scope.spawn(|| registry.register_request(&b, 10, 100));
            (first.join().ok(), second.join().ok())
        });
        assert_eq!(first, Some(Transition::Ok));
        assert_eq!(second, Some(Transition::Ok));
        assert_eq!(
            registry.claim_response(
                Some("stream-b"),
                Some("envoy"),
                Some("ext_authz"),
                11,
                &mut claimed
            ),
            Transition::Ok
        );
        assert_eq!(
            registry.release(&mut claimed, 12),
            Transition::PrematureCleanup
        );
        assert_eq!(registry.release(&mut a, 13), Transition::PrematureCleanup);
        assert_eq!(claimed.cancel(false, 14), Transition::Ok);
        assert_eq!(registry.release(&mut claimed, 15), Transition::Ok);
        assert_eq!(
            registry.revoke_request(Some("stream-a"), Some("envoy"), Some("ext_authz"), 16),
            Transition::Ok
        );
        assert!(all_free(&registry));
        assert_eq!(registry.register_request(&a, 17, 100), Transition::Ok);
    }

    #[test]
    fn handoff_and_copy_isolation() {
        let registry = CorrelationRegistry::new();
        let mut request = companion_request("tx-handoff", None, None);
        let mut response = Contract::default();

        assert_eq!(registry.register_request(&request, 10, 5), Transition::Ok);
        assert_eq!(request.handoff_response_companion(10), Transition::Ok);
        assert_eq!(request.status, ContractStatus::HandedOff);
        assert_eq!(request.finish(11), Transition::SkippedPhase);
        assert_eq!(request.status, ContractStatus::Terminal);
        assert_eq!(
            registry.claim_response(
                Some("tx-handoff"),
                Some("envoy"),
                Some("ext_authz"),
                12,
                &mut response
            ),
            Transition::Ok
        );
        assert_eq!(response.status, ContractStatus::WaitingForNextPhase);
        // Expiry also wipes a claimed mapping; the copy stays usable.
        assert_eq!(registry.expire(16), 1);
        run_companion_phase(&mut response, Phase::ResponseHeaders, 17);
        run_companion_phase(&mut response, Phase::ResponseBody, 18);
        assert_eq!(response.finish(19), Transition::Ok);
        assert_eq!(
            registry.release(&mut response, 20),
            Transition::CorrelationMissing
        );
        assert_eq!(response.status, ContractStatus::Completed);
    }

    #[test]
    fn registry_rejects_invalid_requests() {
        let registry = CorrelationRegistry::new();
        let request = companion_request("tx-v", None, None);
        assert_eq!(
            registry.register_request(&request, 10, 0),
            Transition::Invalid
        );
        assert_eq!(
            registry.register_request(&request, u64::MAX, 1),
            Transition::Invalid
        );

        let mut early = Contract::default();
        assert_eq!(
            early.init(Some(&SPLIT), Some("tx-early"), None, None, Mode::Safe, 100),
            Transition::Ok
        );
        run_phase(&mut early, Phase::RequestHeaders, 101);
        assert_eq!(
            registry.register_request(&early, 10, 5),
            Transition::Invalid
        );

        let mut direct = admitted(None, Mode::Strict);
        run_phase(&mut direct, Phase::RequestHeaders, 1001);
        run_phase(&mut direct, Phase::RequestBody, 1002);
        assert_eq!(direct.status, ContractStatus::WaitingForNextPhase);
        assert_eq!(
            registry.register_request(&direct, 10, 5),
            Transition::Invalid
        );

        let mut handed_off = request.clone();
        assert_eq!(handed_off.handoff_response_companion(103), Transition::Ok);
        assert_eq!(
            registry.register_request(&handed_off, 10, 5),
            Transition::Invalid
        );

        for field in 0..3 {
            let mut with_nul = request.clone();
            let value = match field {
                0 => &mut with_nul.transaction_id,
                1 => &mut with_nul.connector_id,
                _ => &mut with_nul.host_id,
            };
            value.push('\0');
            assert_eq!(
                registry.register_request(&with_nul, 10, 5),
                Transition::Invalid,
                "field {field}"
            );
        }
        assert!(all_free(&registry));

        assert_eq!(
            registry.register_request(&request, u64::MAX - 1, 1),
            Transition::Ok
        );
        assert_eq!(registry.entries()[0].expires_at_ms, u64::MAX);
    }

    #[test]
    fn registry_rejects_invalid_ids() {
        let registry = CorrelationRegistry::new();
        let request = companion_request("tx-id", None, None);
        assert_eq!(registry.register_request(&request, 10, 50), Transition::Ok);
        let bad_ids: [(Option<&str>, Option<&str>, Option<&str>); 7] = [
            (None, Some("envoy"), Some("ext_authz")),
            (Some(""), Some("envoy"), Some("ext_authz")),
            (Some("tx-id"), None, Some("ext_authz")),
            (Some("tx-id"), Some(""), Some("ext_authz")),
            (Some("tx-id"), Some("envoy"), None),
            (Some("tx-id"), Some("envoy"), Some("")),
            (Some("tx-id\0x"), Some("envoy"), Some("ext_authz")),
        ];
        for (transaction_id, connector_id, host_id) in bad_ids {
            let mut out = request.clone();
            assert_eq!(
                registry.claim_response(transaction_id, connector_id, host_id, 11, &mut out),
                Transition::Invalid
            );
            assert_eq!(out, Contract::default());
            assert_eq!(
                registry.revoke_request(transaction_id, connector_id, host_id, 11),
                Transition::Invalid
            );
        }
        for field in 0..3 {
            for bad in ["", "x\0"] {
                let mut snapshot = request.clone();
                let value = match field {
                    0 => &mut snapshot.transaction_id,
                    1 => &mut snapshot.connector_id,
                    _ => &mut snapshot.host_id,
                };
                bad.clone_into(value);
                assert_eq!(
                    registry.release(&mut snapshot, 11),
                    Transition::Invalid,
                    "field {field} {bad:?}"
                );
            }
        }
        let entries = registry.entries();
        assert!(entries[0].occupied && !entries[0].claimed);
    }

    #[test]
    fn registry_capacity_expiry_and_revoke() {
        let registry = CorrelationRegistry::new();
        for index in 0..CORRELATION_CAPACITY {
            let request = companion_request(&format!("tx-{index}"), None, None);
            let ttl = 100 + u64::try_from(index).unwrap_or(u64::MAX);
            assert_eq!(registry.register_request(&request, 10, ttl), Transition::Ok);
        }
        let extra = companion_request("tx-extra", None, None);
        assert_eq!(
            registry.register_request(&extra, 10, 100),
            Transition::Capacity
        );
        // Registration first wipes the expired slot 0 (expires at 110).
        assert_eq!(registry.register_request(&extra, 110, 100), Transition::Ok);
        assert_eq!(registry.entries()[0].transaction.transaction_id, "tx-extra");

        let mut out = Contract::default();
        assert_eq!(
            registry.claim_response(
                Some("tx-1"),
                Some("envoy"),
                Some("ext_authz"),
                110,
                &mut out
            ),
            Transition::Ok
        );
        assert_eq!(
            registry.revoke_request(Some("tx-1"), Some("envoy"), Some("ext_authz"), 110),
            Transition::PrematureCleanup
        );
        assert_eq!(
            registry.revoke_request(Some("tx-2"), Some("envoy"), Some("other"), 110),
            Transition::CorrelationMismatch
        );
        assert_eq!(
            registry.revoke_request(Some("tx-none"), Some("envoy"), Some("ext_authz"), 110),
            Transition::CorrelationMissing
        );
        // A claim of a missing id wipes the expired slots as well.
        assert_eq!(
            registry.claim_response(
                Some("tx-none"),
                Some("envoy"),
                Some("ext_authz"),
                112,
                &mut out
            ),
            Transition::CorrelationMissing
        );
        assert!(!registry.entries()[1].occupied);
        assert!(!registry.entries()[2].occupied);
        // Revoking ignores expiry.
        assert_eq!(
            registry.revoke_request(Some("tx-3"), Some("envoy"), Some("ext_authz"), 1000),
            Transition::Ok
        );
        assert_eq!(registry.expire(1000), CORRELATION_CAPACITY - 3);
        assert!(all_free(&registry));
    }

    #[test]
    fn release_of_an_expired_mapping_keeps_the_snapshot() {
        let registry = CorrelationRegistry::new();
        let request = companion_request("tx-exp", None, None);
        let mut response = Contract::default();
        assert_eq!(registry.register_request(&request, 10, 5), Transition::Ok);
        assert_eq!(
            registry.claim_response(
                Some("tx-exp"),
                Some("envoy"),
                Some("ext_authz"),
                11,
                &mut response
            ),
            Transition::Ok
        );
        assert_eq!(response.cancel(false, 12), Transition::Ok);
        let before = response.clone();
        assert_eq!(
            registry.release(&mut response, 15),
            Transition::CorrelationExpired
        );
        assert_eq!(response, before);
        assert!(all_free(&registry));
    }

    #[test]
    fn a_poisoned_registry_stays_usable() {
        let registry = CorrelationRegistry::new();
        let request = companion_request("tx-poison", None, None);
        std::thread::scope(|scope| {
            let poisoner = scope.spawn(|| {
                let _guard = registry.lock();
                panic!("poison the registry lock");
            });
            assert!(poisoner.join().is_err());
        });
        assert!(registry.entries.is_poisoned());
        assert_eq!(registry.register_request(&request, 10, 5), Transition::Ok);
        assert_eq!(registry.expire(15), 1);
    }
}
