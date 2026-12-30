// SPDX-License-Identifier: Apache-2.0
//! Port of `common/runtime/response_companion_protocol.h` plus the MRC1 wire
//! vocabulary of `common/runtime/response_companion_transport.h`.
//!
//! MRC1 is the private response-companion protocol: a host connector streams
//! the P3/P4 data of one claimed response to the process that owns the
//! transaction and receives one RESULT frame per request frame. A frame is a
//! 12-byte header — the magic `"MRC1"`, the protocol version, the opcode, two
//! zero bytes and the big-endian payload size — followed by the payload.
//!
//! Mapping decisions:
//! - The frame vocabulary (magic, header size, opcodes, result codes, text
//!   limits and the per-opcode payload cap) is private to both
//!   `response_companion_client.c` and `response_companion_transport.c`,
//!   which each define an identical copy; it lives here once.
//! - `MSCONNECTOR_RESPONSE_COMPANION_TRANSPORT_HANDLE_SIZE` comes from
//!   `msconnector_runtime.h` (`…_RUNTIME_RESPONSE_COMPANION_HANDLE_SIZE`).

use crate::decision::DecisionKind;
use crate::decision_action::DecisionAction;
use crate::limits::{MAX_HEADER_COUNT, MAX_TOTAL_HEADER_BYTES};

/// `MSCONNECTOR_RESPONSE_COMPANION_TRANSPORT_SOCKET_SIZE`: the Unix socket
/// path buffer including its terminator.
pub const SOCKET_SIZE: usize = 108;
/// `MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_BYTES`: random bytes in a
/// claim handle.
pub const HANDLE_BYTES: usize = 32;
/// `MSCONNECTOR_RESPONSE_COMPANION_TRANSPORT_HANDLE_SIZE`: the lowercase hex
/// handle plus the C terminator (65); the handle text has 64 characters.
pub const HANDLE_SIZE: usize = HANDLE_BYTES * 2 + 1;
/// `MSCONNECTOR_RESPONSE_COMPANION_TRANSPORT_MAX_FRAME`: payload cap of every
/// frame except RESPONSE_HEADERS.
pub const MAX_FRAME: usize = 65536;
/// `MSCONNECTOR_RESPONSE_COMPANION_TRANSPORT_MAX_HTTP_VERSION_SIZE`.
pub const MAX_HTTP_VERSION_SIZE: usize = 64;
/// `MSCONNECTOR_RESPONSE_COMPANION_TRANSPORT_MAX_RESPONSE_HEADER_FRAME`: the
/// Common header aggregate plus the fixed RESPONSE_HEADERS field framing.
pub const MAX_RESPONSE_HEADER_FRAME: usize =
    MAX_TOTAL_HEADER_BYTES + 2 + 2 + MAX_HTTP_VERSION_SIZE + 2 + 4 * MAX_HEADER_COUNT;
/// `MSCONNECTOR_RESPONSE_COMPANION_TRANSPORT_MAX_BODY_CHUNK`.
pub const MAX_BODY_CHUNK: usize = 32768;
/// `MSCONNECTOR_RESPONSE_COMPANION_TRANSPORT_DEFAULT_TIMEOUT_MS`.
pub const DEFAULT_TIMEOUT_MS: u64 = 5000;
/// `MSCONNECTOR_RESPONSE_COMPANION_TRANSPORT_PROTOCOL_VERSION`. There is no
/// fallback to an older version: a mismatched peer fails closed.
pub const PROTOCOL_VERSION: u8 = 3;
/// `MSCONNECTOR_RESPONSE_COMPANION_RESULT_RESPONSE_BODY_LIMIT`: the only
/// RESULT flag (byte 3), meaningful on successful P4 EOS/OUTCOME replies.
pub const RESULT_RESPONSE_BODY_LIMIT: u8 = 1;

/// `MRC1_MAGIC` / `RESPONSE_COMPANION_MAGIC`.
pub const MAGIC: &[u8; 4] = b"MRC1";
/// `MRC1_FRAME_HEADER_SIZE`.
pub const FRAME_HEADER_SIZE: usize = 12;
/// `MRC1_MAX_REDIRECT`: redirect URL bytes in a RESULT.
pub const MAX_REDIRECT: usize = 4096;
/// `MRC1_MAX_RULE_ID`: rule id bytes in a RESULT.
pub const MAX_RULE_ID: usize = 256;
/// `MRC1_MAX_HEADER_NAME`.
pub const MAX_HEADER_NAME: usize = 256;
/// `MRC1_MAX_HEADER_VALUE`.
pub const MAX_HEADER_VALUE: usize = 8192;

/// `MRC1_CLAIM`.
pub const OPCODE_CLAIM: u8 = 1;
/// `MRC1_RESPONSE_HEADERS`.
pub const OPCODE_RESPONSE_HEADERS: u8 = 2;
/// `MRC1_RESPONSE_BODY`.
pub const OPCODE_RESPONSE_BODY: u8 = 3;
/// `MRC1_RESPONSE_EOS`.
pub const OPCODE_RESPONSE_EOS: u8 = 4;
/// `MRC1_COMMIT`.
pub const OPCODE_COMMIT: u8 = 5;
/// `MRC1_CANCEL`.
pub const OPCODE_CANCEL: u8 = 6;
/// `MRC1_RELEASE`.
pub const OPCODE_RELEASE: u8 = 7;
/// `MRC1_OUTCOME`.
pub const OPCODE_OUTCOME: u8 = 8;
/// `MRC1_RESULT`: the reply to every request frame.
pub const OPCODE_RESULT: u8 = 128;
/// `MRC1_RESULT_OK`.
pub const RESULT_OK: u8 = 0;
/// `MRC1_RESULT_ERROR`.
pub const RESULT_ERROR: u8 = 1;

/// `mrc1_max_payload_for_opcode` / `response_companion_max_payload_for_opcode`.
#[must_use]
pub const fn max_payload_for_opcode(opcode: u8) -> usize {
    if opcode == OPCODE_RESPONSE_HEADERS {
        MAX_RESPONSE_HEADER_FRAME
    } else {
        MAX_FRAME
    }
}

/// `msconnector_response_companion_cancel_cause`: the one-byte CANCEL
/// payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CancelCause {
    /// `MSCONNECTOR_RESPONSE_COMPANION_CANCEL_CLIENT_CANCEL`
    ClientCancel = 0,
    /// `MSCONNECTOR_RESPONSE_COMPANION_CANCEL_UPSTREAM_DISCONNECT`
    UpstreamDisconnect = 1,
    /// `MSCONNECTOR_RESPONSE_COMPANION_CANCEL_CONNECTOR_ERROR`
    ConnectorError = 2,
    /// `MSCONNECTOR_RESPONSE_COMPANION_CANCEL_PROTOCOL_ERROR`
    ProtocolError = 3,
    /// `MSCONNECTOR_RESPONSE_COMPANION_CANCEL_ENGINE_TIMEOUT`
    EngineTimeout = 4,
    /// `MSCONNECTOR_RESPONSE_COMPANION_CANCEL_ENGINE_UNAVAILABLE`
    EngineUnavailable = 5,
    /// `MSCONNECTOR_RESPONSE_COMPANION_CANCEL_INVALID_ENGINE_RESPONSE`
    InvalidEngineResponse = 6,
}

impl CancelCause {
    /// Maps a raw wire byte to the enum; `None` outside the C enum (C
    /// `valid_cancel_cause` rejects those values).
    #[must_use]
    pub const fn from_raw(raw: u8) -> Option<Self> {
        Some(match raw {
            0 => Self::ClientCancel,
            1 => Self::UpstreamDisconnect,
            2 => Self::ConnectorError,
            3 => Self::ProtocolError,
            4 => Self::EngineTimeout,
            5 => Self::EngineUnavailable,
            6 => Self::InvalidEngineResponse,
            _ => return None,
        })
    }
}

/// `msconnector_response_companion_result_flags_valid`: RESULT byte 3 is
/// either `0` or the response-body-limit flag, which is only valid on a
/// successful native limit (403 deny without redirect or rule id).
#[must_use]
pub fn result_flags_valid(
    flags: u32,
    successful_native_limit_allowed: bool,
    kind: Option<DecisionKind>,
    status: u32,
    error_code: u32,
    redirect_size: usize,
    rule_size: usize,
) -> bool {
    if flags == 0 {
        return true;
    }
    flags == u32::from(RESULT_RESPONSE_BODY_LIMIT)
        && successful_native_limit_allowed
        && error_code == 0
        && kind == Some(DecisionKind::Deny)
        && status == 403
        && redirect_size == 0
        && rule_size == 0
}

/// `msconnector_response_companion_precommit_outcome_matches`: whether an
/// acknowledged precommit P3 OUTCOME may release the session normally.
///
/// A deny may be shown as the native status, or — for an unsupported
/// disruptive reply (redirect … connection abort) — as HAProxy HTX's
/// fail-closed 503; redirects must keep their status, drop and connection
/// abort must have aborted the connection without a visible status.
#[must_use]
pub fn precommit_outcome_matches(
    kind: DecisionKind,
    native_status: i32,
    action: DecisionAction,
    visible_status: i32,
    connection_aborted: bool,
) -> bool {
    match action {
        DecisionAction::Deny => {
            if kind == DecisionKind::Deny {
                return visible_status == native_status;
            }
            (kind as i32) >= DecisionKind::Redirect as i32
                && (kind as i32) <= DecisionKind::ConnectionAbort as i32
                && visible_status == 503
        }
        DecisionAction::Redirect => {
            kind == DecisionKind::Redirect && visible_status == native_status
        }
        DecisionAction::Drop => {
            kind == DecisionKind::Drop && connection_aborted && visible_status == 0
        }
        DecisionAction::AbortConnection => {
            kind == DecisionKind::ConnectionAbort && connection_aborted && visible_status == 0
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_limits_match_the_c_macros() {
        assert_eq!(HANDLE_SIZE, 65);
        assert_eq!(MAX_RESPONSE_HEADER_FRAME, 65536 + 2 + 2 + 64 + 2 + 1024);
        assert_eq!(max_payload_for_opcode(OPCODE_RESPONSE_HEADERS), 66630);
        for opcode in [0, OPCODE_CLAIM, OPCODE_RESPONSE_BODY, OPCODE_RESULT, 255] {
            assert_eq!(max_payload_for_opcode(opcode), MAX_FRAME);
        }
    }

    #[test]
    fn cancel_causes_round_trip() {
        for raw in 0..=6 {
            assert_eq!(CancelCause::from_raw(raw).map(|c| c as u8), Some(raw));
        }
        assert_eq!(CancelCause::from_raw(7), None);
        assert_eq!(CancelCause::from_raw(255), None);
    }

    #[test]
    fn result_flags() {
        let deny = Some(DecisionKind::Deny);
        assert!(result_flags_valid(0, false, None, 0, 9, 3, 3));
        assert!(result_flags_valid(1, true, deny, 403, 0, 0, 0));
        assert!(!result_flags_valid(1, false, deny, 403, 0, 0, 0));
        assert!(!result_flags_valid(1, true, deny, 403, 1, 0, 0));
        assert!(!result_flags_valid(
            1,
            true,
            Some(DecisionKind::Error),
            403,
            0,
            0,
            0
        ));
        assert!(!result_flags_valid(1, true, deny, 413, 0, 0, 0));
        assert!(!result_flags_valid(1, true, deny, 403, 0, 1, 0));
        assert!(!result_flags_valid(1, true, deny, 403, 0, 0, 1));
        assert!(!result_flags_valid(2, true, deny, 403, 0, 0, 0));
    }

    #[test]
    fn precommit_outcomes() {
        use DecisionAction as A;
        use DecisionKind as K;
        assert!(precommit_outcome_matches(K::Deny, 403, A::Deny, 403, false));
        assert!(!precommit_outcome_matches(
            K::Deny,
            403,
            A::Deny,
            503,
            false
        ));
        for kind in [K::Redirect, K::Drop, K::ConnectionAbort] {
            assert!(precommit_outcome_matches(kind, 302, A::Deny, 503, false));
        }
        assert!(!precommit_outcome_matches(
            K::Error,
            500,
            A::Deny,
            503,
            false
        ));
        assert!(precommit_outcome_matches(
            K::Redirect,
            302,
            A::Redirect,
            302,
            false
        ));
        assert!(!precommit_outcome_matches(
            K::Redirect,
            302,
            A::Redirect,
            301,
            false
        ));
        assert!(precommit_outcome_matches(K::Drop, 0, A::Drop, 0, true));
        assert!(!precommit_outcome_matches(K::Drop, 0, A::Drop, 0, false));
        assert!(precommit_outcome_matches(
            K::ConnectionAbort,
            0,
            A::AbortConnection,
            0,
            true
        ));
        assert!(!precommit_outcome_matches(
            K::ConnectionAbort,
            0,
            A::AbortConnection,
            403,
            true
        ));
        assert!(!precommit_outcome_matches(K::Allow, 0, A::Allow, 0, false));
        assert!(!precommit_outcome_matches(
            K::Deny,
            403,
            A::LogOnly,
            403,
            false
        ));
    }
}
