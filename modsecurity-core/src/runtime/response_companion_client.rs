// SPDX-License-Identifier: Apache-2.0
//! Port of `common/runtime/response_companion_client.c` and
//! `common/runtime/response_companion_client.h`.
//!
//! The synchronous MRC1 client of a host connector: it claims a response
//! handle on a private companion socket, streams the response headers, the
//! commit state, body chunks, end of stream and the host outcome, and reads
//! one RESULT per frame. Every frame/RESULT pair shares one deadline; any
//! I/O, protocol or companion failure closes the client for good.
//!
//! Mapping decisions:
//! - The socket and C's `poll`-based `wait_fd` become the [`FrameStream`]
//!   trait (deadline-bounded `send_all`/`receive_exact` plus the peer
//!   identity that C reads with `SO_PEERCRED`); [`Client`] is generic over
//!   it. [`std::os::unix::net::UnixStream`] implements it like C through
//!   [`crate::os`]: nonblocking, `poll` before every `send(MSG_NOSIGNAL)` or
//!   `recv`, and the peer identity from `SO_PEERCRED`.
//! - [`Client::open`] connects like C: a nonblocking `connect` waited for
//!   until the timeout, `SO_ERROR`, then the peer identity must match. Where
//!   [`crate::os`] has no implementation it fails like the C build for
//!   platforms without `SO_PEERCRED` (`UNSUPPORTED_CAPABILITY`, "MRC1 peer
//!   credential verification is unavailable") and never connects.
//!   [`Client::open_stream`] adopts any stream whose
//!   [`FrameStream::peer_identity`] matches.
//! - Deadlines are `CLOCK_MONOTONIC` milliseconds ([`crate::os::monotonic_ms`],
//!   C `now_ms`); a failed clock read is `0`, which still means
//!   "unavailable", and `now + timeout` overflowing `u64` still fails.
//! - C `int` flags (`headers_sent`, `body_started`, `connection_aborted`,
//!   `upstream_disconnect`) and the visible status stay `i32`, because
//!   their range checks are part of the contract. The decision action and
//!   the cancel cause are enums, so C's out-of-enum values have no
//!   counterpart.
//! - RESULT texts are kept as bytes: C accepts every byte except controls,
//!   DEL and NUL, including non-UTF-8 bytes.
//! - A `NULL` client, result or data pointer has no counterpart (the result
//!   is a required `&mut`, body data a slice).
//!
//! Intended deviation from C: an HTTP version containing NUL is rejected
//! (crate NUL policy; C would send the bytes before the NUL).

use std::io::{ErrorKind, Read};
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::path::Path;

use super::response_companion_protocol::{
    self as protocol, precommit_outcome_matches, result_flags_valid, CancelCause,
    FRAME_HEADER_SIZE, HANDLE_SIZE, MAGIC, MAX_BODY_CHUNK, MAX_FRAME, MAX_HEADER_NAME,
    MAX_HEADER_VALUE, MAX_HTTP_VERSION_SIZE, MAX_REDIRECT, MAX_RULE_ID, OPCODE_CANCEL,
    OPCODE_CLAIM, OPCODE_COMMIT, OPCODE_OUTCOME, OPCODE_RELEASE, OPCODE_RESPONSE_BODY,
    OPCODE_RESPONSE_EOS, OPCODE_RESPONSE_HEADERS, OPCODE_RESULT, PROTOCOL_VERSION, RESULT_ERROR,
    RESULT_OK, RESULT_RESPONSE_BODY_LIMIT, SOCKET_SIZE,
};
use crate::decision::DecisionKind;
use crate::decision_action::DecisionAction;
use crate::error::{Error, ErrorCode};
use crate::headers::Header;
use crate::limits::{MAX_HEADER_COUNT, MAX_TOTAL_HEADER_BYTES};
use crate::os::{self, Interest};
use crate::response::Response;

/// The C error source of every error this module sets.
pub const SOURCE: &str = "response_companion_client";

/// Fixed part of a RESULT payload: request opcode, code, kind, flags,
/// status, error code, redirect size, rule id size (C literal `12U`).
const RESULT_FIXED_SIZE: usize = 12;

/// `mrc1_io_result`: outcome of one deadline-bounded transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IoResult {
    /// `MRC1_IO_RESULT_OK`: every byte moved.
    Ok,
    /// `MRC1_IO_RESULT_TIMEOUT`: the deadline passed first.
    Timeout,
    /// `MRC1_IO_RESULT_PEER_CLOSED`: the peer closed its side.
    PeerClosed,
    /// `MRC1_IO_RESULT_ERROR`: any other failure (including no deadline).
    Error,
}

/// The byte stream under a [`Client`]: C's nonblocking socket with
/// `wait_fd`, `send`/`recv` and `SO_PEERCRED`.
///
/// A deadline is a `CLOCK_MONOTONIC` millisecond value (the time base of
/// [`crate::transaction_contract::clock_now_ms`]); `0` means "no deadline" and
/// must fail with [`IoResult::Error`] (C `wait_fd`). An empty transfer
/// succeeds without waiting.
pub trait FrameStream {
    /// C `write_all`: send all of `data` before `deadline_ms`.
    fn send_all(&mut self, data: &[u8], deadline_ms: u64) -> IoResult;
    /// C `read_all`: fill all of `data` before `deadline_ms`.
    fn receive_exact(&mut self, data: &mut [u8], deadline_ms: u64) -> IoResult;
    /// The peer's `(uid, gid)` as the kernel reports it (C
    /// `SO_PEERCRED`); `None` when it cannot be determined.
    fn peer_identity(&self) -> Option<(u32, u32)>;
}

/// C `wait_fd`: wait until `stream` is ready for `interest` before
/// `deadline_ms`.
///
/// No deadline or an unavailable clock is an error; `EINTR` repeats the
/// `poll` with the same timeout. `POLLERR`/`POLLNVAL` is an error, the
/// requested event is ready, `POLLHUP` alone means the peer closed.
fn wait_fd(stream: &UnixStream, interest: Interest, deadline_ms: u64) -> IoResult {
    if deadline_ms == 0 {
        return IoResult::Error;
    }
    let current = now_ms();
    if current == 0 {
        return IoResult::Error;
    }
    if current >= deadline_ms {
        return IoResult::Timeout;
    }
    let timeout = i32::try_from(deadline_ms - current).unwrap_or(i32::MAX);
    let events = loop {
        match os::poll(stream.as_fd(), interest, timeout) {
            Ok(events) => break events,
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(_) => return IoResult::Error,
        }
    };
    let Some(events) = events else {
        return IoResult::Timeout;
    };
    if events.error || events.invalid {
        IoResult::Error
    } else if events.requested {
        IoResult::Ok
    } else if events.hangup {
        IoResult::PeerClosed
    } else {
        IoResult::Error
    }
}

/// Puts `stream` into nonblocking mode before a transfer of `size` bytes,
/// as C creates its socket with `SOCK_NONBLOCK`: an adopted blocking stream
/// could otherwise block past the deadline after `poll`.
fn ensure_nonblocking(stream: &UnixStream, size: usize) -> bool {
    size == 0 || stream.set_nonblocking(true).is_ok()
}

impl FrameStream for UnixStream {
    /// C `write_all`.
    fn send_all(&mut self, data: &[u8], deadline_ms: u64) -> IoResult {
        if !ensure_nonblocking(self, data.len()) {
            return IoResult::Error;
        }
        let mut offset = 0;
        while offset < data.len() {
            let ready = wait_fd(self, Interest::Write, deadline_ms);
            if ready != IoResult::Ok {
                return ready;
            }
            match os::send_no_signal(self.as_fd(), &data[offset..]) {
                Ok(0) => return IoResult::PeerClosed,
                Ok(written) => offset += written,
                Err(error)
                    if matches!(error.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock) => {}
                Err(_) => return IoResult::Error,
            }
        }
        IoResult::Ok
    }

    /// C `read_all`.
    fn receive_exact(&mut self, data: &mut [u8], deadline_ms: u64) -> IoResult {
        if !ensure_nonblocking(self, data.len()) {
            return IoResult::Error;
        }
        let mut offset = 0;
        while offset < data.len() {
            let ready = wait_fd(self, Interest::Read, deadline_ms);
            if ready != IoResult::Ok {
                return ready;
            }
            match self.read(&mut data[offset..]) {
                Ok(0) => return IoResult::PeerClosed,
                Ok(received) => offset += received,
                Err(error)
                    if matches!(error.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock) => {}
                Err(_) => return IoResult::Error,
            }
        }
        IoResult::Ok
    }

    /// `SO_PEERCRED`; `None` when it cannot be read.
    fn peer_identity(&self) -> Option<(u32, u32)> {
        os::peer_credentials(self.as_fd())
            .ok()
            .map(|credentials| (credentials.uid, credentials.gid))
    }
}

/// `msconnector_response_companion_result`: the decoded RESULT of the last
/// exchange.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompanionResult {
    /// RESULT code was OK.
    pub success: bool,
    /// Authenticated native response-body reject (RESULT flag), never a
    /// rule guess.
    pub body_limit: bool,
    /// Decision kind.
    pub decision: DecisionKind,
    /// Decision HTTP status (`0` where the kind has none).
    pub status: u16,
    /// Companion error code (`None` on success).
    pub error_code: ErrorCode,
    /// Redirect URL bytes; `None` until a RESULT was decoded (C `NULL`).
    pub redirect_url: Option<Vec<u8>>,
    /// Rule id bytes; `None` until a RESULT was decoded (C `NULL`).
    pub rule_id: Option<Vec<u8>>,
}

impl Default for CompanionResult {
    /// The zeroed C record.
    fn default() -> Self {
        Self {
            success: false,
            body_limit: false,
            decision: DecisionKind::Allow,
            status: 0,
            error_code: ErrorCode::None,
            redirect_url: None,
            rule_id: None,
        }
    }
}

impl CompanionResult {
    /// `msconnector_response_companion_result_destroy`: back to the zeroed
    /// record.
    pub fn destroy(&mut self) {
        *self = Self::default();
    }
}

/// The sequencing flags of `msconnector_response_companion_client`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClientState {
    /// A stream was adopted and not yet closed by [`Client::close`].
    pub opened: bool,
    /// CLAIM succeeded for the current transaction.
    pub claimed: bool,
    /// RESPONSE_HEADERS succeeded.
    pub response_headers: bool,
    /// COMMIT succeeded.
    pub committed: bool,
    /// The response body started (COMMIT flag or a body chunk).
    pub body_started: bool,
    /// RESPONSE_EOS succeeded.
    pub response_eos: bool,
    /// OUTCOME succeeded.
    pub outcome_recorded: bool,
    /// The OUTCOME was an acknowledged precommit terminal outcome.
    pub precommit_terminal_outcome: bool,
    /// The client failed or was closed; only [`Client::close`] and a new
    /// open remain.
    pub closed: bool,
}

/// `msconnector_response_companion_client`. [`Default`] is the zeroed C
/// record (C requires zero-initialization before the first open).
#[derive(Debug)]
pub struct Client<S> {
    stream: Option<S>,
    timeout_ms: u64,
    expected_uid: u32,
    expected_gid: u32,
    state: ClientState,
}

impl<S> Default for Client<S> {
    fn default() -> Self {
        Self {
            stream: None,
            timeout_ms: 0,
            expected_uid: 0,
            expected_gid: 0,
            state: ClientState::default(),
        }
    }
}

fn set_error(error: &mut Error, code: ErrorCode, message: &str) {
    *error = Error::with(code, message, SOURCE);
}

/// `set_io_result_error`.
fn set_io_result_error(error: &mut Error, result: IoResult, timeout: &str, io: &str) {
    if result == IoResult::Timeout {
        set_error(error, ErrorCode::Timeout, timeout);
    } else {
        set_error(error, ErrorCode::Io, io);
    }
}

/// `get_u16`.
fn get_u16(value: &[u8]) -> u16 {
    u16::from_be_bytes([value[0], value[1]])
}

/// `bounded_string_size`: bytes before the first NUL, counting at most
/// `maximum + 1` so an over-long value is detectable.
fn bounded_string_size(value: &[u8], maximum: usize) -> usize {
    value
        .iter()
        .take(maximum.saturating_add(1))
        .position(|&byte| byte == 0)
        .unwrap_or_else(|| value.len().min(maximum.saturating_add(1)))
}

/// `valid_result_text`: no control byte, DEL or NUL.
fn valid_result_text(value: &[u8]) -> bool {
    value.iter().all(|&byte| byte >= 32 && byte != 127)
}

/// `valid_header_text`: an empty value is valid only when it is not a name;
/// names additionally reject `:`.
fn valid_header_text(value: &[u8], name: bool) -> bool {
    if value.is_empty() {
        return !name;
    }
    value
        .iter()
        .all(|&byte| byte >= 32 && byte != 127 && !(name && byte == b':'))
}

/// `valid_response_header_name`: the `:status` pseudo-header or a plain
/// header name.
fn valid_response_header_name(value: &[u8]) -> bool {
    value == b":status" || valid_header_text(value, true)
}

/// `valid_status_pseudoheader`: a `:status` header must repeat the
/// response status in decimal.
fn valid_status_pseudoheader(header: &Header<'_>, status: i32) -> bool {
    if header.name != b":status" {
        return true;
    }
    let expected = status.to_string();
    expected.len() <= 3 && header.value == Some(expected.as_bytes())
}

/// `valid_status_for_success`: statuses a successful RESULT may carry.
fn valid_status_for_success(opcode: u8, kind: DecisionKind, status: u16) -> bool {
    if (100..=599).contains(&status) {
        return true;
    }
    if (opcode == OPCODE_CANCEL || opcode == OPCODE_RELEASE) && kind == DecisionKind::Error {
        return status == 0;
    }
    status == 0
        && matches!(
            kind,
            DecisionKind::Allow
                | DecisionKind::LogOnly
                | DecisionKind::Drop
                | DecisionKind::ConnectionAbort
        )
}

/// The validation and decoding half of C `receive_result`: `None` for a
/// malformed payload.
fn decode_result(request_opcode: u8, payload: &[u8]) -> Option<CompanionResult> {
    let code = payload[1];
    let raw_kind = payload[2];
    let flags = payload[3];
    let status = get_u16(&payload[4..]);
    let error_code = get_u16(&payload[6..]);
    let redirect_size = usize::from(get_u16(&payload[8..]));
    let rule_size = usize::from(get_u16(&payload[10..]));
    let kind = DecisionKind::from_raw(i32::from(raw_kind));
    let native_limit_allowed = (request_opcode == OPCODE_RESPONSE_EOS
        || request_opcode == OPCODE_OUTCOME)
        && code == RESULT_OK;
    if payload[0] != request_opcode
        || !result_flags_valid(
            u32::from(flags),
            native_limit_allowed,
            kind,
            u32::from(status),
            u32::from(error_code),
            redirect_size,
            rule_size,
        )
        || code > RESULT_ERROR
        || (code == RESULT_OK) != (error_code == 0)
        || RESULT_FIXED_SIZE + redirect_size + rule_size != payload.len()
        || redirect_size > MAX_REDIRECT
        || rule_size > MAX_RULE_ID
    {
        return None;
    }
    let kind = kind?;
    let error_code = ErrorCode::from_raw(i32::from(error_code))?;
    let redirect = &payload[RESULT_FIXED_SIZE..RESULT_FIXED_SIZE + redirect_size];
    let rule = &payload[RESULT_FIXED_SIZE + redirect_size..];
    if !valid_result_text(redirect)
        || !valid_result_text(rule)
        || (code == RESULT_OK && !valid_status_for_success(request_opcode, kind, status))
        || (kind == DecisionKind::Redirect
            && (!(300..=399).contains(&status) || redirect_size == 0))
        || (kind != DecisionKind::Redirect && redirect_size != 0)
    {
        return None;
    }
    Some(CompanionResult {
        success: code == RESULT_OK,
        body_limit: flags == RESULT_RESPONSE_BODY_LIMIT,
        decision: kind,
        status,
        error_code,
        redirect_url: Some(redirect.to_vec()),
        rule_id: Some(rule.to_vec()),
    })
}

/// `append_text` for a value already known to fit: a big-endian `u16`
/// length and the bytes.
fn put_text(payload: &mut Vec<u8>, value: &[u8]) {
    payload.extend_from_slice(&(value.len() as u16).to_be_bytes());
    payload.extend_from_slice(value);
}

/// Validates one response header for RESPONSE_HEADERS (the per-header
/// condition of C `msconnector_response_companion_client_response_headers`).
fn header_fits(header: &Header<'_>, status: i32, header_bytes: usize, offset: usize) -> bool {
    let Some(value) = header.value else {
        return false;
    };
    let name = header.name;
    !name.is_empty()
        && name.len() <= MAX_HEADER_NAME
        && value.len() <= MAX_HEADER_VALUE
        && !name.contains(&0)
        && !value.contains(&0)
        && valid_response_header_name(name)
        && valid_header_text(value, false)
        && valid_status_pseudoheader(header, status)
        && header_bytes <= MAX_TOTAL_HEADER_BYTES
        && name.len() <= MAX_TOTAL_HEADER_BYTES - header_bytes
        && value.len() <= MAX_TOTAL_HEADER_BYTES - header_bytes - name.len()
        && offset <= protocol::MAX_RESPONSE_HEADER_FRAME - 4 - name.len() - value.len()
}

impl<S> Client<S> {
    /// The sequencing flags.
    #[must_use]
    pub const fn state(&self) -> ClientState {
        self.state
    }

    /// The per-exchange timeout given at open (C `timeout_ms`).
    #[must_use]
    pub const fn timeout_ms(&self) -> u64 {
        self.timeout_ms
    }

    /// The peer `(uid, gid)` verified at open (C `expected_uid`/`expected_gid`).
    #[must_use]
    pub const fn expected_identity(&self) -> (u32, u32) {
        (self.expected_uid, self.expected_gid)
    }

    /// `client_is_open`: opened, not closed, and holding a stream.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.state.opened && !self.state.closed && self.stream.is_some()
    }

    /// `client_reset_transaction`: clear every per-transaction flag.
    fn reset_transaction(&mut self) {
        self.state = ClientState {
            opened: self.state.opened,
            closed: self.state.closed,
            ..ClientState::default()
        };
    }

    /// `client_mark_closed`.
    fn mark_closed(&mut self) {
        self.reset_transaction();
        self.state.closed = true;
    }

    /// `deadline`: now plus the timeout, `0` when unavailable.
    fn deadline(&self) -> u64 {
        if self.timeout_ms == 0 {
            return 0;
        }
        let current = now_ms();
        if current == 0 || u64::MAX - current < self.timeout_ms {
            return 0;
        }
        current + self.timeout_ms
    }

    /// The argument checks C `msconnector_response_companion_client_open`
    /// makes before it touches a socket.
    fn check_open(&self, timeout_ms: u64, error: &mut Error) -> bool {
        if self.state.opened {
            set_error(
                error,
                ErrorCode::PhaseSequence,
                "MRC1 client must be closed before reopening",
            );
            return false;
        }
        if timeout_ms == 0 {
            set_error(
                error,
                ErrorCode::Protocol,
                "MRC1 client arguments are invalid",
            );
            return false;
        }
        true
    }
}

/// `true` when the clock is readable and `now + timeout_ms` fits (C
/// connect deadline).
fn connect_deadline_available(timeout_ms: u64) -> bool {
    let current = now_ms();
    current != 0 && u64::MAX - current >= timeout_ms
}

/// C `now_ms`: `CLOCK_MONOTONIC` in milliseconds, `0` when the clock cannot
/// be read.
fn now_ms() -> u64 {
    os::monotonic_ms().unwrap_or(0)
}

impl<S: FrameStream> Client<S> {
    /// `msconnector_response_companion_client_open` for an already
    /// connected stream: the same argument and deadline checks, then the
    /// peer identity must equal `(expected_uid, expected_gid)`.
    pub fn open_stream(
        &mut self,
        stream: S,
        timeout_ms: u64,
        expected_uid: u32,
        expected_gid: u32,
        error: Option<&mut Error>,
    ) -> bool {
        let mut local = Error::new(ErrorCode::None);
        let error = error.unwrap_or(&mut local);
        if !self.check_open(timeout_ms, error) {
            return false;
        }
        if !connect_deadline_available(timeout_ms) {
            set_error(
                error,
                ErrorCode::Timeout,
                "MRC1 client connect deadline is unavailable",
            );
            return false;
        }
        self.adopt(stream, timeout_ms, expected_uid, expected_gid, error)
    }

    /// The peer check and field initialization at the end of C `open`.
    fn adopt(
        &mut self,
        stream: S,
        timeout_ms: u64,
        expected_uid: u32,
        expected_gid: u32,
        error: &mut Error,
    ) -> bool {
        if stream.peer_identity() != Some((expected_uid, expected_gid)) {
            set_error(
                error,
                ErrorCode::Protocol,
                "MRC1 peer identity is not trusted",
            );
            return false;
        }
        *self = Self {
            stream: Some(stream),
            timeout_ms,
            expected_uid,
            expected_gid,
            state: ClientState {
                opened: true,
                ..ClientState::default()
            },
        };
        true
    }

    /// `send_frame`: the 12-byte header, then the payload.
    fn send_frame(&mut self, opcode: u8, payload: &[u8], end: u64, error: &mut Error) -> bool {
        if !self.is_open() {
            set_error(error, ErrorCode::Io, "MRC1 client connection is not open");
            return false;
        }
        if payload.len() > protocol::max_payload_for_opcode(opcode) {
            set_error(
                error,
                ErrorCode::Protocol,
                "MRC1 client frame arguments are invalid",
            );
            return false;
        }
        if end == 0 {
            set_error(
                error,
                ErrorCode::Timeout,
                "MRC1 client send deadline unavailable",
            );
            return false;
        }
        let Some(stream) = self.stream.as_mut() else {
            return false;
        };
        let mut header = [0u8; FRAME_HEADER_SIZE];
        header[..4].copy_from_slice(MAGIC);
        header[4] = PROTOCOL_VERSION;
        header[5] = opcode;
        header[8..].copy_from_slice(&(payload.len() as u32).to_be_bytes());
        let mut result = stream.send_all(&header, end);
        if result == IoResult::Ok && !payload.is_empty() {
            result = stream.send_all(payload, end);
        }
        if result != IoResult::Ok {
            set_io_result_error(
                error,
                result,
                "MRC1 client write timed out",
                "MRC1 client write failed",
            );
            return false;
        }
        true
    }

    /// `receive_result`: read and validate the RESULT for `request_opcode`.
    fn receive_result(
        &mut self,
        request_opcode: u8,
        result: &mut CompanionResult,
        end: u64,
        error: &mut Error,
    ) -> bool {
        if end == 0 {
            set_error(
                error,
                ErrorCode::Timeout,
                "MRC1 result deadline is unavailable",
            );
            return false;
        }
        let Some(stream) = self.stream.as_mut() else {
            return false;
        };
        let mut header = [0u8; FRAME_HEADER_SIZE];
        let io = stream.receive_exact(&mut header, end);
        if io != IoResult::Ok {
            set_io_result_error(
                error,
                io,
                "MRC1 result header timed out",
                "MRC1 result header could not be read",
            );
            return false;
        }
        if &header[..4] != MAGIC
            || header[4] != PROTOCOL_VERSION
            || header[5] != OPCODE_RESULT
            || header[6] != 0
            || header[7] != 0
        {
            set_error(
                error,
                ErrorCode::Protocol,
                "MRC1 result frame header is invalid",
            );
            return false;
        }
        let size = u32::from_be_bytes([header[8], header[9], header[10], header[11]]) as usize;
        if !(RESULT_FIXED_SIZE..=MAX_FRAME).contains(&size) {
            set_error(
                error,
                ErrorCode::EventTooLarge,
                "MRC1 result frame exceeds its limit",
            );
            return false;
        }
        let mut payload = vec![0u8; size];
        let io = stream.receive_exact(&mut payload, end);
        if io != IoResult::Ok {
            set_io_result_error(
                error,
                io,
                "MRC1 result payload timed out",
                "MRC1 result payload could not be read",
            );
            result.destroy();
            return false;
        }
        let Some(decoded) = decode_result(request_opcode, &payload) else {
            set_error(
                error,
                ErrorCode::Protocol,
                "MRC1 result payload is malformed",
            );
            result.destroy();
            return false;
        };
        *result = decoded;
        true
    }

    /// `exchange`: one frame and its RESULT under one deadline; any failure
    /// (including a rejected operation) closes the client.
    fn exchange(
        &mut self,
        opcode: u8,
        payload: &[u8],
        result: &mut CompanionResult,
        error: &mut Error,
    ) -> bool {
        if !self.is_open() {
            set_error(
                error,
                ErrorCode::PhaseSequence,
                "MRC1 client exchange is not available",
            );
            return false;
        }
        result.destroy();
        let end = self.deadline();
        if end == 0 {
            set_error(
                error,
                ErrorCode::Timeout,
                "MRC1 client exchange deadline unavailable",
            );
            self.mark_closed();
            return false;
        }
        if !self.send_frame(opcode, payload, end, error)
            || !self.receive_result(opcode, result, end, error)
        {
            self.mark_closed();
            return false;
        }
        if !result.success {
            let code = if result.error_code == ErrorCode::None {
                ErrorCode::Protocol
            } else {
                result.error_code
            };
            set_error(error, code, "MRC1 companion rejected the operation");
            self.mark_closed();
        }
        result.success
    }

    /// `msconnector_response_companion_client_claim`: claim the 64-character
    /// lowercase hex handle.
    pub fn claim(
        &mut self,
        handle: &str,
        result: &mut CompanionResult,
        error: Option<&mut Error>,
    ) -> bool {
        let mut local = Error::new(ErrorCode::None);
        let error = error.unwrap_or(&mut local);
        let handle = handle.as_bytes();
        let size = bounded_string_size(handle, HANDLE_SIZE);
        if !self.is_open() || size != HANDLE_SIZE - 1 || self.state.claimed {
            set_error(
                error,
                ErrorCode::Protocol,
                "MRC1 CLAIM arguments are invalid",
            );
            return false;
        }
        let handle = &handle[..size];
        if !handle
            .iter()
            .all(|&byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            set_error(error, ErrorCode::Protocol, "MRC1 CLAIM handle is invalid");
            return false;
        }
        if !self.exchange(OPCODE_CLAIM, handle, result, error) {
            return false;
        }
        self.state.claimed = true;
        true
    }

    /// `msconnector_response_companion_client_response_headers`.
    pub fn response_headers(
        &mut self,
        response: &Response<'_>,
        result: &mut CompanionResult,
        error: Option<&mut Error>,
    ) -> bool {
        let mut local = Error::new(ErrorCode::None);
        let error = error.unwrap_or(&mut local);
        let state = self.state;
        if !self.is_open()
            || !state.claimed
            || state.response_headers
            || state.committed
            || state.outcome_recorded
            || state.response_eos
            || !(100..=999).contains(&response.status)
            || response.headers.len() > MAX_HEADER_COUNT
        {
            set_error(
                error,
                ErrorCode::PhaseSequence,
                "MRC1 response headers are out of sequence or invalid",
            );
            return false;
        }
        let version = response.http_version.unwrap_or("").as_bytes();
        let version_size = bounded_string_size(version, MAX_HTTP_VERSION_SIZE);
        if version_size == 0
            || version_size > MAX_HTTP_VERSION_SIZE
            || version_size != version.len()
            || !valid_header_text(version, false)
        {
            set_error(
                error,
                ErrorCode::Protocol,
                "MRC1 response version is invalid",
            );
            return false;
        }
        let mut payload = Vec::with_capacity(protocol::MAX_RESPONSE_HEADER_FRAME);
        payload.extend_from_slice(&(response.status as u16).to_be_bytes());
        put_text(&mut payload, version);
        payload.extend_from_slice(&(response.headers.len() as u16).to_be_bytes());
        let mut header_bytes = 0usize;
        for header in response.headers {
            if !header_fits(header, response.status, header_bytes, payload.len()) {
                set_error(
                    error,
                    ErrorCode::HeaderTooLarge,
                    "MRC1 response header exceeds its limit",
                );
                return false;
            }
            let value = header.value.unwrap_or_default();
            put_text(&mut payload, header.name);
            put_text(&mut payload, value);
            header_bytes += header.name.len() + value.len();
        }
        if !self.exchange(OPCODE_RESPONSE_HEADERS, &payload, result, error) {
            return false;
        }
        self.state.response_headers = true;
        true
    }

    /// `msconnector_response_companion_client_commit`. `headers_sent` must
    /// be nonzero and at most `1`, `body_started` `0` or `1`; both bytes go
    /// on the wire as given (see the module doc on C `int` flags).
    pub fn commit(
        &mut self,
        headers_sent: i32,
        body_started: i32,
        result: &mut CompanionResult,
        error: Option<&mut Error>,
    ) -> bool {
        let mut local = Error::new(ErrorCode::None);
        let error = error.unwrap_or(&mut local);
        let state = self.state;
        if !self.is_open()
            || !state.claimed
            || !state.response_headers
            || state.committed
            || state.outcome_recorded
            || state.response_eos
            || headers_sent == 0
            || headers_sent > 1
            || !(0..=1).contains(&body_started)
        {
            set_error(error, ErrorCode::PhaseSequence, "MRC1 COMMIT is invalid");
            return false;
        }
        let payload = [headers_sent as u8, body_started as u8];
        if !self.exchange(OPCODE_COMMIT, &payload, result, error) {
            return false;
        }
        self.state.committed = true;
        self.state.body_started = body_started != 0;
        true
    }

    /// The sequencing condition shared by body chunks and EOS.
    fn body_phase_open(&self) -> bool {
        let state = self.state;
        self.is_open()
            && state.claimed
            && state.response_headers
            && state.committed
            && !state.outcome_recorded
            && !state.response_eos
    }

    /// `msconnector_response_companion_client_body_chunk`.
    pub fn body_chunk(
        &mut self,
        data: &[u8],
        result: &mut CompanionResult,
        error: Option<&mut Error>,
    ) -> bool {
        let mut local = Error::new(ErrorCode::None);
        let error = error.unwrap_or(&mut local);
        if !self.body_phase_open() {
            set_error(
                error,
                ErrorCode::PhaseSequence,
                "MRC1 response body chunk is out of sequence",
            );
            return false;
        }
        if data.len() > MAX_BODY_CHUNK {
            set_error(
                error,
                ErrorCode::BodyTooLarge,
                "MRC1 response body chunk is invalid",
            );
            return false;
        }
        if !self.exchange(OPCODE_RESPONSE_BODY, data, result, error) {
            return false;
        }
        self.state.body_started = true;
        true
    }

    /// `msconnector_response_companion_client_body_eos`.
    pub fn body_eos(&mut self, result: &mut CompanionResult, error: Option<&mut Error>) -> bool {
        let mut local = Error::new(ErrorCode::None);
        let error = error.unwrap_or(&mut local);
        if !self.body_phase_open() {
            set_error(error, ErrorCode::PhaseSequence, "MRC1 EOS is invalid");
            return false;
        }
        if !self.exchange(OPCODE_RESPONSE_EOS, &[], result, error) {
            return false;
        }
        self.state.response_eos = true;
        true
    }

    /// `msconnector_response_companion_client_outcome`: report what the host
    /// actually did. `visible_status` must fit `u16`, `connection_aborted`
    /// be `0` or `1`.
    pub fn outcome(
        &mut self,
        action: DecisionAction,
        visible_status: i32,
        connection_aborted: i32,
        result: &mut CompanionResult,
        error: Option<&mut Error>,
    ) -> bool {
        let mut local = Error::new(ErrorCode::None);
        let error = error.unwrap_or(&mut local);
        let state = self.state;
        if !self.is_open()
            || !state.claimed
            || !state.response_headers
            || state.outcome_recorded
            || (state.committed && !state.response_eos)
            || !(0..=i32::from(u16::MAX)).contains(&visible_status)
            || !(0..=1).contains(&connection_aborted)
        {
            set_error(error, ErrorCode::PhaseSequence, "MRC1 OUTCOME is invalid");
            return false;
        }
        let status = (visible_status as u16).to_be_bytes();
        let payload = [action as u8, connection_aborted as u8, status[0], status[1]];
        if !self.exchange(OPCODE_OUTCOME, &payload, result, error) {
            return false;
        }
        self.state.outcome_recorded = true;
        self.state.precommit_terminal_outcome = !self.state.committed
            && precommit_outcome_matches(
                result.decision,
                i32::from(result.status),
                action,
                visible_status,
                connection_aborted != 0,
            );
        true
    }

    /// `msconnector_response_companion_client_cancel_with_cause`: terminal
    /// CANCEL with a typed cause; on success the transaction flags reset so
    /// the same stream can claim again.
    pub fn cancel_with_cause(
        &mut self,
        cause: CancelCause,
        result: &mut CompanionResult,
        error: Option<&mut Error>,
    ) -> bool {
        let mut local = Error::new(ErrorCode::None);
        let error = error.unwrap_or(&mut local);
        self.cancel_inner(cause, result, error)
    }

    fn cancel_inner(
        &mut self,
        cause: CancelCause,
        result: &mut CompanionResult,
        error: &mut Error,
    ) -> bool {
        if !self.is_open() || !self.state.claimed || self.state.response_eos {
            set_error(error, ErrorCode::PhaseSequence, "MRC1 CANCEL is invalid");
            return false;
        }
        if !self.exchange(OPCODE_CANCEL, &[cause as u8], result, error) {
            return false;
        }
        self.reset_transaction();
        true
    }

    /// `msconnector_response_companion_client_cancel`: `upstream_disconnect`
    /// (`0` or `1`) selects the client-cancel or upstream-disconnect cause.
    pub fn cancel(
        &mut self,
        upstream_disconnect: i32,
        result: &mut CompanionResult,
        error: Option<&mut Error>,
    ) -> bool {
        let mut local = Error::new(ErrorCode::None);
        let error = error.unwrap_or(&mut local);
        self.cancel_flag(upstream_disconnect, result, error)
    }

    fn cancel_flag(
        &mut self,
        upstream_disconnect: i32,
        result: &mut CompanionResult,
        error: &mut Error,
    ) -> bool {
        if !(0..=1).contains(&upstream_disconnect) {
            set_error(error, ErrorCode::PhaseSequence, "MRC1 CANCEL is invalid");
            return false;
        }
        let cause = if upstream_disconnect == 1 {
            CancelCause::UpstreamDisconnect
        } else {
            CancelCause::ClientCancel
        };
        self.cancel_inner(cause, result, error)
    }

    /// `msconnector_response_companion_client_release`: after EOS, or after
    /// an acknowledged precommit terminal outcome.
    pub fn release(&mut self, result: &mut CompanionResult, error: Option<&mut Error>) -> bool {
        let mut local = Error::new(ErrorCode::None);
        let error = error.unwrap_or(&mut local);
        self.release_inner(result, error)
    }

    fn release_inner(&mut self, result: &mut CompanionResult, error: &mut Error) -> bool {
        let state = self.state;
        if !self.is_open()
            || !state.claimed
            || (!state.response_eos
                && !(state.response_headers
                    && !state.committed
                    && state.outcome_recorded
                    && state.precommit_terminal_outcome))
        {
            set_error(error, ErrorCode::PhaseSequence, "MRC1 RELEASE is invalid");
            return false;
        }
        if !self.exchange(OPCODE_RELEASE, &[], result, error) {
            return false;
        }
        self.reset_transaction();
        true
    }

    /// `msconnector_response_companion_client_close`: best-effort RELEASE
    /// (after EOS) or CANCEL (otherwise) while claimed, then drop the
    /// stream. Closing a client that is not open succeeds; a failed
    /// best-effort exchange is reported in `error` and as `false`.
    pub fn close(&mut self, error: Option<&mut Error>) -> bool {
        if !self.state.opened {
            return true;
        }
        let mut ignored = Error::new(ErrorCode::None);
        let mut response = CompanionResult::default();
        let mut ok = true;
        if self.is_open() && self.state.claimed {
            ok = if self.state.response_eos {
                self.release_inner(&mut response, &mut ignored)
            } else {
                self.cancel_flag(0, &mut response, &mut ignored)
            };
        }
        self.stream = None;
        self.reset_transaction();
        self.state.opened = false;
        self.state.closed = true;
        if !ok {
            if let Some(error) = error {
                *error = ignored;
            }
        }
        ok
    }
}

impl Client<UnixStream> {
    /// `msconnector_response_companion_client_open` on a Unix socket path.
    ///
    /// Checks the arguments like C (the path must be nonempty, shorter
    /// than [`SOCKET_SIZE`] and free of NUL), connects with a nonblocking
    /// `connect` bounded by `timeout_ms` and then requires the peer identity
    /// `(expected_uid, expected_gid)`. Without [`os::SUPPORTED`] it fails
    /// with `UNSUPPORTED_CAPABILITY` and never connects, like C on platforms
    /// without `SO_PEERCRED`.
    pub fn open(
        &mut self,
        socket_path: &str,
        timeout_ms: u64,
        expected_uid: u32,
        expected_gid: u32,
        error: Option<&mut Error>,
    ) -> bool {
        let mut local = Error::new(ErrorCode::None);
        let error = error.unwrap_or(&mut local);
        if !self.check_open(timeout_ms, error) {
            return false;
        }
        if socket_path.is_empty() || socket_path.len() >= SOCKET_SIZE || socket_path.contains('\0')
        {
            set_error(
                error,
                ErrorCode::Protocol,
                "MRC1 client arguments are invalid",
            );
            return false;
        }
        if !os::SUPPORTED {
            set_error(
                error,
                ErrorCode::UnsupportedCapability,
                "MRC1 peer credential verification is unavailable",
            );
            return false;
        }
        let current = now_ms();
        if current == 0 || u64::MAX - current < timeout_ms {
            set_error(
                error,
                ErrorCode::Timeout,
                "MRC1 client connect deadline is unavailable",
            );
            return false;
        }
        let connect_deadline = current + timeout_ms;
        let Ok(socket) = os::unix_socket_nonblocking() else {
            set_error(error, ErrorCode::Io, "MRC1 client socket failed");
            return false;
        };
        let stream = UnixStream::from(socket);
        let connected = match os::connect_unix(stream.as_fd(), Path::new(socket_path)) {
            Ok(false) => true,
            Ok(true) => {
                wait_fd(&stream, Interest::Write, connect_deadline) == IoResult::Ok
                    && matches!(stream.take_error(), Ok(None))
            }
            Err(_) => false,
        };
        if !connected {
            let current = now_ms();
            let code = if current != 0 && current >= connect_deadline {
                ErrorCode::Timeout
            } else {
                ErrorCode::Io
            };
            set_error(error, code, "MRC1 client connect failed");
            return false;
        }
        self.adopt(stream, timeout_ms, expected_uid, expected_gid, error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// In-memory stream: scripted input, captured output, fixed identity.
    #[derive(Default)]
    struct Script {
        input: VecDeque<u8>,
        output: Vec<u8>,
        stall: bool,
        broken: bool,
        identity: Option<(u32, u32)>,
    }

    impl FrameStream for Script {
        fn send_all(&mut self, data: &[u8], deadline_ms: u64) -> IoResult {
            if deadline_ms == 0 || self.broken {
                return IoResult::Error;
            }
            self.output.extend_from_slice(data);
            IoResult::Ok
        }
        fn receive_exact(&mut self, data: &mut [u8], deadline_ms: u64) -> IoResult {
            if deadline_ms == 0 {
                return IoResult::Error;
            }
            for slot in data.iter_mut() {
                match self.input.pop_front() {
                    Some(byte) => *slot = byte,
                    None if self.stall => return IoResult::Timeout,
                    None => return IoResult::PeerClosed,
                }
            }
            IoResult::Ok
        }
        fn peer_identity(&self) -> Option<(u32, u32)> {
            self.identity
        }
    }

    /// A RESULT frame; `fields` is `[opcode, code, kind, flags]`.
    fn result_frame(
        fields: [u8; 4],
        status: u16,
        error: u16,
        redirect: &[u8],
        rule: &[u8],
    ) -> Vec<u8> {
        let size = (12 + redirect.len() + rule.len()) as u32;
        let mut frame = b"MRC1".to_vec();
        frame.extend_from_slice(&[PROTOCOL_VERSION, OPCODE_RESULT, 0, 0]);
        frame.extend_from_slice(&size.to_be_bytes());
        frame.extend_from_slice(&fields);
        frame.extend_from_slice(&status.to_be_bytes());
        frame.extend_from_slice(&error.to_be_bytes());
        frame.extend_from_slice(&(redirect.len() as u16).to_be_bytes());
        frame.extend_from_slice(&(rule.len() as u16).to_be_bytes());
        frame.extend_from_slice(redirect);
        frame.extend_from_slice(rule);
        frame
    }

    fn ok(opcode: u8) -> Vec<u8> {
        result_frame([opcode, RESULT_OK, 0, 0], 200, 0, b"", b"")
    }

    fn open(input: Vec<u8>) -> Client<Script> {
        let mut client = Client::default();
        let stream = Script {
            input: input.into(),
            identity: Some((7, 8)),
            ..Script::default()
        };
        assert!(client.open_stream(stream, 1000, 7, 8, None));
        client
    }

    fn output(client: &Client<Script>) -> &[u8] {
        &client.stream.as_ref().expect("stream").output
    }

    const HANDLE: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn open_checks() {
        let mut error = Error::new(ErrorCode::None);
        let mut client: Client<Script> = Client::default();
        let trusted = || Script {
            identity: Some((1, 2)),
            ..Script::default()
        };
        assert!(!client.open_stream(trusted(), 0, 1, 2, Some(&mut error)));
        assert_eq!(error.code, ErrorCode::Protocol);
        assert!(!client.open_stream(trusted(), u64::MAX, 1, 2, Some(&mut error)));
        assert_eq!(
            error.message.as_deref(),
            Some("MRC1 client connect deadline is unavailable")
        );
        assert!(!client.open_stream(trusted(), 10, 1, 3, Some(&mut error)));
        assert_eq!(
            error.message.as_deref(),
            Some("MRC1 peer identity is not trusted")
        );
        let untrusted = Script::default();
        assert!(!client.open_stream(untrusted, 10, 1, 2, Some(&mut error)));
        assert!(!client.state().opened);
        assert!(client.open_stream(trusted(), 10, 1, 2, Some(&mut error)));
        assert!(client.is_open());
        assert!(!client.open_stream(trusted(), 10, 1, 2, Some(&mut error)));
        assert_eq!(error.code, ErrorCode::PhaseSequence);
    }

    #[test]
    fn unix_open_checks_its_arguments() {
        let mut error = Error::new(ErrorCode::None);
        let mut client: Client<UnixStream> = Client::default();
        for path in ["", "a\0b", &"x".repeat(SOCKET_SIZE)] {
            assert!(!client.open(path, 10, 0, 0, Some(&mut error)));
            assert_eq!(
                error.message.as_deref(),
                Some("MRC1 client arguments are invalid")
            );
        }
        assert!(!client.open("/nonexistent/socket", 0, 0, 0, Some(&mut error)));
        assert_eq!(error.code, ErrorCode::Protocol);
        assert!(!client.state().opened);
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn unix_open_is_unsupported_without_peer_credentials() {
        let mut error = Error::new(ErrorCode::None);
        let mut client: Client<UnixStream> = Client::default();
        assert!(!client.open("/nonexistent/socket", 10, 0, 0, Some(&mut error)));
        assert_eq!(error.code, ErrorCode::UnsupportedCapability);
        assert!(!client.state().opened);
    }

    /// `Client::open` against real Unix sockets.
    #[cfg(target_os = "linux")]
    mod unix_socket {
        use super::*;
        use rustix::net::{AddressFamily, SocketAddrUnix, SocketType};
        use std::os::unix::fs::DirBuilderExt;
        use std::os::unix::net::UnixListener;
        use std::path::PathBuf;
        use std::sync::atomic::{AtomicUsize, Ordering};

        /// A private directory for socket files, removed at the end.
        struct SocketDir(PathBuf);

        impl SocketDir {
            fn new(name: &str) -> Self {
                static NEXT: AtomicUsize = AtomicUsize::new(0);
                let path = std::env::temp_dir().join(format!(
                    "msc-mrc1-{name}-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                std::fs::DirBuilder::new()
                    .mode(0o700)
                    .create(&path)
                    .expect("create socket directory");
                Self(path)
            }

            fn socket(&self) -> PathBuf {
                self.0.join("mrc1.sock")
            }
        }

        impl Drop for SocketDir {
            fn drop(&mut self) {
                if let Err(error) = std::fs::remove_dir_all(&self.0) {
                    eprintln!("cannot remove {}: {error}", self.0.display());
                }
            }
        }

        fn text(path: &Path) -> &str {
            path.to_str().expect("UTF-8 socket path")
        }

        #[test]
        fn open_connects_and_trusts_the_expected_peer() {
            let dir = SocketDir::new("trusted");
            let listener = UnixListener::bind(dir.socket()).expect("bind");
            let mut client: Client<UnixStream> = Client::default();
            let mut error = Error::new(ErrorCode::None);
            assert!(client.open(
                text(&dir.socket()),
                1000,
                os::effective_uid(),
                os::effective_gid(),
                Some(&mut error)
            ));
            assert_eq!(error.code, ErrorCode::None);
            assert!(client.is_open());
            let (mut server, _) = listener.accept().expect("accept");
            let mut result = CompanionResult::default();
            let reply = std::thread::spawn(move || {
                let mut header = [0u8; FRAME_HEADER_SIZE];
                server.read_exact(&mut header).expect("read CLAIM header");
                let size = u32::from_be_bytes([header[8], header[9], header[10], header[11]]);
                let mut payload = vec![0u8; size as usize];
                server.read_exact(&mut payload).expect("read CLAIM payload");
                std::io::Write::write_all(&mut server, &ok(OPCODE_CLAIM)).expect("reply");
                (header, payload)
            });
            assert!(
                client.claim(HANDLE, &mut result, Some(&mut error)),
                "{error:?}"
            );
            let (header, payload) = reply.join().expect("server thread");
            assert_eq!(&header[..4], MAGIC);
            assert_eq!(header[5], OPCODE_CLAIM);
            assert!(payload.ends_with(HANDLE.as_bytes()), "{payload:?}");
            assert!(result.success);
        }

        #[test]
        fn open_rejects_another_peer_identity() {
            let dir = SocketDir::new("untrusted");
            let _listener = UnixListener::bind(dir.socket()).expect("bind");
            let mut client: Client<UnixStream> = Client::default();
            let mut error = Error::new(ErrorCode::None);
            let other_uid = os::effective_uid().wrapping_add(1);
            assert!(!client.open(
                text(&dir.socket()),
                1000,
                other_uid,
                os::effective_gid(),
                Some(&mut error)
            ));
            assert_eq!(error.code, ErrorCode::Protocol);
            assert_eq!(
                error.message.as_deref(),
                Some("MRC1 peer identity is not trusted")
            );
            assert!(!client.state().opened);
        }

        #[test]
        fn open_fails_for_a_missing_socket() {
            let dir = SocketDir::new("missing");
            let mut client: Client<UnixStream> = Client::default();
            let mut error = Error::new(ErrorCode::None);
            assert!(!client.open(text(&dir.socket()), 1000, 0, 0, Some(&mut error)));
            assert_eq!(error.code, ErrorCode::Io);
            assert_eq!(error.message.as_deref(), Some("MRC1 client connect failed"));
        }

        #[test]
        fn a_full_backlog_fails_at_once_like_c() {
            let dir = SocketDir::new("backlog");
            let path = dir.socket();
            let listener =
                rustix::net::socket(AddressFamily::UNIX, SocketType::STREAM, None).expect("socket");
            rustix::net::bind(&listener, &SocketAddrUnix::new(&path).expect("address"))
                .expect("bind");
            rustix::net::listen(&listener, 0).expect("listen");
            let mut pending = Vec::new();
            let mut full = false;
            for _ in 0..64 {
                let socket = os::unix_socket_nonblocking().expect("socket");
                match os::connect_unix(socket.as_fd(), &path) {
                    Ok(_) => pending.push(socket),
                    Err(error) => {
                        assert_eq!(error.kind(), ErrorKind::WouldBlock, "{error}");
                        full = true;
                        break;
                    }
                }
            }
            assert!(full, "the backlog never filled");
            let mut client: Client<UnixStream> = Client::default();
            let mut error = Error::new(ErrorCode::None);
            let start = now_ms();
            assert!(!client.open(text(&path), 1000, 0, 0, Some(&mut error)));
            assert!(now_ms() - start < 500, "EAGAIN must not wait");
            assert_eq!(error.code, ErrorCode::Io);
            assert_eq!(error.message.as_deref(), Some("MRC1 client connect failed"));
        }
    }

    #[test]
    fn full_exchange_sequence() {
        let mut input = ok(OPCODE_CLAIM);
        input.extend(ok(OPCODE_RESPONSE_HEADERS));
        input.extend(ok(OPCODE_COMMIT));
        input.extend(ok(OPCODE_RESPONSE_BODY));
        input.extend(result_frame(
            [OPCODE_RESPONSE_EOS, RESULT_OK, 2, 1],
            403,
            0,
            b"",
            b"",
        ));
        input.extend(ok(OPCODE_RELEASE));
        let mut client = open(input);
        let mut result = CompanionResult::default();
        let mut error = Error::new(ErrorCode::None);
        assert!(client.claim(HANDLE, &mut result, Some(&mut error)));
        let headers = [
            Header {
                name: b":status",
                value: Some(b"200"),
            },
            Header {
                name: b"content-type",
                value: Some(b"text/html"),
            },
        ];
        let response = Response {
            status: 200,
            http_version: Some("HTTP/1.1"),
            headers: &headers,
            ..Response::new()
        };
        assert!(client.response_headers(&response, &mut result, Some(&mut error)));
        assert!(client.commit(1, 0, &mut result, Some(&mut error)));
        assert!(client.body_chunk(b"abc", &mut result, Some(&mut error)));
        assert!(client.body_eos(&mut result, Some(&mut error)));
        assert!(result.body_limit);
        assert_eq!(result.decision, DecisionKind::Deny);
        assert!(client.release(&mut result, Some(&mut error)));
        assert_eq!(
            client.state(),
            ClientState {
                opened: true,
                ..ClientState::default()
            }
        );
        let sent = output(&client);
        assert_eq!(&sent[..12], b"MRC1\x03\x01\x00\x00\x00\x00\x00\x40");
        assert_eq!(&sent[12..76], HANDLE.as_bytes());
        let headers_frame = &sent[76..];
        assert_eq!(headers_frame[5], OPCODE_RESPONSE_HEADERS);
        assert_eq!(&headers_frame[12..16], &[0, 200, 0, 8]);
        assert!(client.close(None));
        assert!(!client.state().opened && client.state().closed);
    }

    #[test]
    fn rejected_operation_closes_the_client() {
        let mut client = open(result_frame(
            [OPCODE_CLAIM, RESULT_ERROR, 6, 0],
            0,
            18,
            b"",
            b"",
        ));
        let mut result = CompanionResult::default();
        let mut error = Error::new(ErrorCode::None);
        assert!(!client.claim(HANDLE, &mut result, Some(&mut error)));
        assert_eq!(error.code, ErrorCode::CorrelationExpired);
        assert_eq!(
            error.message.as_deref(),
            Some("MRC1 companion rejected the operation")
        );
        assert!(client.state().closed && client.state().opened);
        assert!(!client.claim(HANDLE, &mut result, Some(&mut error)));
        assert_eq!(error.code, ErrorCode::Protocol);
    }

    #[test]
    fn malformed_and_short_results() {
        let cases: [(Vec<u8>, ErrorCode, &str); 6] = [
            (
                Vec::new(),
                ErrorCode::Io,
                "MRC1 result header could not be read",
            ),
            (
                b"MRC2\x03\x80\0\0\0\0\0\x0c".to_vec(),
                ErrorCode::Protocol,
                "MRC1 result frame header is invalid",
            ),
            (
                b"MRC1\x03\x80\0\0\0\0\0\x0b".to_vec(),
                ErrorCode::EventTooLarge,
                "MRC1 result frame exceeds its limit",
            ),
            (
                b"MRC1\x03\x80\0\0\0\0\0\x0c\x01".to_vec(),
                ErrorCode::Io,
                "MRC1 result payload could not be read",
            ),
            (
                ok(OPCODE_COMMIT),
                ErrorCode::Protocol,
                "MRC1 result payload is malformed",
            ),
            (
                result_frame([OPCODE_CLAIM, RESULT_OK, 3, 0], 302, 0, b"", b""),
                ErrorCode::Protocol,
                "MRC1 result payload is malformed",
            ),
        ];
        for (input, code, message) in cases {
            let mut client = open(input);
            let mut result = CompanionResult::default();
            let mut error = Error::new(ErrorCode::None);
            assert!(!client.claim(HANDLE, &mut result, Some(&mut error)));
            assert_eq!(
                (error.code, error.message.as_deref()),
                (code, Some(message))
            );
            assert!(client.state().closed);
            assert_eq!(result, CompanionResult::default());
        }
        let mut client = open(Vec::new());
        client.stream.as_mut().expect("stream").stall = true;
        let mut error = Error::new(ErrorCode::None);
        assert!(!client.claim(HANDLE, &mut CompanionResult::default(), Some(&mut error)));
        assert_eq!(
            error.message.as_deref(),
            Some("MRC1 result header timed out")
        );
        let mut client = open(Vec::new());
        client.stream.as_mut().expect("stream").broken = true;
        assert!(!client.claim(HANDLE, &mut CompanionResult::default(), Some(&mut error)));
        assert_eq!(
            (error.code, error.message.as_deref()),
            (ErrorCode::Io, Some("MRC1 client write failed"))
        );
    }

    #[test]
    fn decode_result_rules() {
        let decode = |frame: Vec<u8>, opcode| decode_result(opcode, &frame[12..]);
        let redirect = result_frame([OPCODE_OUTCOME, RESULT_OK, 3, 0], 302, 0, b"/x\x80", b"9");
        let decoded = decode(redirect, OPCODE_OUTCOME).expect("valid redirect");
        assert_eq!(decoded.redirect_url.as_deref(), Some(&b"/x\x80"[..]));
        assert_eq!(decoded.rule_id.as_deref(), Some(&b"9"[..]));
        for bad in [
            result_frame([OPCODE_OUTCOME, RESULT_OK, 3, 0], 200, 0, b"/x", b""),
            result_frame([OPCODE_OUTCOME, RESULT_OK, 2, 0], 403, 0, b"/x", b""),
            result_frame([OPCODE_OUTCOME, RESULT_OK, 0, 0], 0, 0, b"", b"a\nb"),
            result_frame([OPCODE_OUTCOME, RESULT_OK, 8, 0], 200, 0, b"", b""),
            result_frame([OPCODE_OUTCOME, RESULT_ERROR, 6, 0], 0, 21, b"", b""),
            result_frame([OPCODE_OUTCOME, RESULT_ERROR, 6, 0], 0, 0, b"", b""),
            result_frame([OPCODE_OUTCOME, 2, 0, 0], 200, 0, b"", b""),
            result_frame([OPCODE_OUTCOME, RESULT_OK, 6, 0], 0, 0, b"", b""),
            result_frame([OPCODE_CLAIM, RESULT_OK, 2, 1], 403, 0, b"", b""),
            result_frame([OPCODE_OUTCOME, RESULT_OK, 0, 0], 200, 0, b"", &[b'r'; 257]),
        ] {
            assert_eq!(decode(bad, OPCODE_OUTCOME), None);
        }
        assert!(decode(
            result_frame([OPCODE_CANCEL, RESULT_OK, 6, 0], 0, 0, b"", b""),
            OPCODE_CANCEL
        )
        .is_some());
        assert!(decode(
            result_frame([OPCODE_OUTCOME, RESULT_OK, 4, 0], 0, 0, b"", b""),
            OPCODE_OUTCOME
        )
        .is_some());
        assert!(decode(
            result_frame([OPCODE_RESPONSE_EOS, RESULT_OK, 2, 1], 403, 0, b"", b""),
            OPCODE_RESPONSE_EOS
        )
        .is_some());
    }

    #[test]
    fn sequencing_and_argument_checks() {
        let mut client = open(ok(OPCODE_CLAIM));
        let mut result = CompanionResult::default();
        let mut error = Error::new(ErrorCode::None);
        assert!(!client.commit(1, 0, &mut result, Some(&mut error)));
        assert_eq!(error.message.as_deref(), Some("MRC1 COMMIT is invalid"));
        assert!(!client.claim(&HANDLE.to_uppercase(), &mut result, Some(&mut error)));
        assert_eq!(
            error.message.as_deref(),
            Some("MRC1 CLAIM handle is invalid")
        );
        assert!(!client.claim(&HANDLE[1..], &mut result, Some(&mut error)));
        assert_eq!(
            error.message.as_deref(),
            Some("MRC1 CLAIM arguments are invalid")
        );
        let with_nul = format!("{}\0{}", &HANDLE[..10], &HANDLE[11..]);
        assert!(!client.claim(&with_nul, &mut result, Some(&mut error)));
        assert_eq!(
            error.message.as_deref(),
            Some("MRC1 CLAIM arguments are invalid")
        );
        assert!(client.claim(HANDLE, &mut result, Some(&mut error)));
        let mut response = Response {
            status: 99,
            http_version: Some("HTTP/1.1"),
            ..Response::new()
        };
        assert!(!client.response_headers(&response, &mut result, Some(&mut error)));
        assert_eq!(error.code, ErrorCode::PhaseSequence);
        response.status = 200;
        response.http_version = Some("HTTP/1.1\0x");
        assert!(!client.response_headers(&response, &mut result, Some(&mut error)));
        assert_eq!(
            error.message.as_deref(),
            Some("MRC1 response version is invalid")
        );
        response.http_version = Some("HTTP/1.1");
        for header in [
            Header {
                name: b":status",
                value: Some(b"201"),
            },
            Header {
                name: b"a:b",
                value: Some(b"v"),
            },
            Header {
                name: b"a",
                value: None,
            },
            Header {
                name: b"a",
                value: Some(b"v\r"),
            },
            Header {
                name: b"",
                value: Some(b"v"),
            },
        ] {
            let headers = [header];
            let bad = Response {
                headers: &headers,
                ..response
            };
            assert!(!client.response_headers(&bad, &mut result, Some(&mut error)));
            assert_eq!(error.code, ErrorCode::HeaderTooLarge);
        }
        assert!(client.is_open());
        assert!(!client.body_chunk(b"x", &mut result, Some(&mut error)));
        assert!(!client.outcome(DecisionAction::Deny, 403, 0, &mut result, Some(&mut error)));
        assert!(!client.release(&mut result, Some(&mut error)));
        assert!(!client.cancel(2, &mut result, Some(&mut error)));
        assert_eq!(error.message.as_deref(), Some("MRC1 CANCEL is invalid"));
    }

    #[test]
    fn negative_headers_sent_reaches_the_wire() {
        let mut input = ok(OPCODE_CLAIM);
        input.extend(ok(OPCODE_RESPONSE_HEADERS));
        input.extend(ok(OPCODE_COMMIT));
        let mut client = open(input);
        let mut result = CompanionResult::default();
        assert!(client.claim(HANDLE, &mut result, None));
        let response = Response {
            status: 200,
            http_version: Some("HTTP/2"),
            ..Response::new()
        };
        assert!(client.response_headers(&response, &mut result, None));
        assert!(client.commit(-1, 1, &mut result, None));
        let sent = output(&client);
        assert_eq!(&sent[sent.len() - 2..], &[0xFF, 1]);
    }

    #[test]
    fn precommit_outcome_allows_release_and_close_cancels() {
        let mut input = ok(OPCODE_CLAIM);
        input.extend(ok(OPCODE_RESPONSE_HEADERS));
        input.extend(result_frame(
            [OPCODE_OUTCOME, RESULT_OK, 2, 0],
            403,
            0,
            b"",
            b"942100",
        ));
        input.extend(ok(OPCODE_RELEASE));
        input.extend(ok(OPCODE_CLAIM));
        input.extend(ok(OPCODE_CANCEL));
        let mut client = open(input);
        let mut result = CompanionResult::default();
        let response = Response {
            status: 200,
            http_version: Some("HTTP/1.1"),
            ..Response::new()
        };
        assert!(client.claim(HANDLE, &mut result, None));
        assert!(client.response_headers(&response, &mut result, None));
        assert!(client.outcome(DecisionAction::Deny, 403, 0, &mut result, None));
        assert!(client.state().precommit_terminal_outcome);
        assert!(client.release(&mut result, None));
        assert!(client.claim(HANDLE, &mut result, None));
        assert!(client.close(None));
        assert!(client.stream.is_none());
        assert_eq!(
            client.state(),
            ClientState {
                closed: true,
                ..ClientState::default()
            }
        );
    }

    #[test]
    fn close_reports_a_failed_best_effort_cancel() {
        let mut client = open(ok(OPCODE_CLAIM));
        let mut result = CompanionResult::default();
        assert!(client.claim(HANDLE, &mut result, None));
        let mut error = Error::new(ErrorCode::None);
        assert!(!client.close(Some(&mut error)));
        assert_eq!(
            error.message.as_deref(),
            Some("MRC1 result header could not be read")
        );
        assert!(client.close(Some(&mut error)));
    }

    #[test]
    fn unix_stream_transfers_and_deadlines() {
        let (mut a, mut b) = UnixStream::pair().expect("socketpair");
        let end = now_ms() + 1000;
        assert_eq!(a.send_all(b"hello", end), IoResult::Ok);
        let mut buffer = [0u8; 5];
        assert_eq!(b.receive_exact(&mut buffer, end), IoResult::Ok);
        assert_eq!(&buffer, b"hello");
        assert_eq!(b.receive_exact(&mut buffer, 0), IoResult::Error);
        assert_eq!(b.receive_exact(&mut [], 0), IoResult::Ok);
        assert_eq!(
            b.receive_exact(&mut buffer, now_ms() + 20),
            IoResult::Timeout
        );
        drop(a);
        assert_eq!(
            b.receive_exact(&mut buffer, now_ms() + 1000),
            IoResult::PeerClosed
        );
        assert_eq!(
            b.peer_identity(),
            Some((os::effective_uid(), os::effective_gid()))
        );
    }

    #[test]
    fn unix_stream_waits_even_when_nonblocking() {
        let (mut a, mut b) = UnixStream::pair().expect("socketpair");
        a.set_nonblocking(true).expect("nonblocking");
        b.set_nonblocking(true).expect("nonblocking");
        let mut buffer = [0u8; 2];
        assert_eq!(b.receive_exact(&mut [], 0), IoResult::Ok);
        let start = now_ms();
        assert_eq!(b.receive_exact(&mut buffer, start + 30), IoResult::Timeout);
        assert!(now_ms() >= start + 30);
        assert_eq!(a.send_all(b"ok", now_ms() + 1000), IoResult::Ok);
        assert_eq!(b.receive_exact(&mut buffer, now_ms() + 1000), IoResult::Ok);
        assert_eq!(&buffer, b"ok");
    }
}
