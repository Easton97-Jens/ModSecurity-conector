// SPDX-License-Identifier: Apache-2.0
//! MRC1 server connection over the live response-companion registry (E3).
//!
//! One owner drives each connection sequentially. Native transactions never
//! leave their registry lease or owner thread. [`FrameStream`] supplies bounded
//! nonblocking I/O and peer credentials; its UnixStream implementation uses
//! SO_PEERCRED, poll and MSG_NOSIGNAL. [`Listener`] owns a private socket path
//! and bounded connection admission. The host/worker scheduler remains an
//! integration responsibility; this module never spawns native engine threads.
//!
//! Wire fields and session sequencing follow response_companion_transport.c.
//! Unlike C, the typed Response requires a UTF-8 HTTP-version string; header
//! names and values remain borrowed bytes, including non-UTF-8 values.

use super::connector_runtime::{
    CompanionRegistry, CompanionSession, HostAction, ResponseHandle, RuntimeOps,
};
use super::response_companion_client::{FrameStream, IoResult};
use super::response_companion_protocol::{self as wire, *};
use crate::decision::{self, Decision, DecisionKind, OwnedDecision};
use crate::decision_action::DecisionAction;
use crate::error::{Error, ErrorCode};
use crate::headers::Header;
use crate::limits::{MAX_HEADER_COUNT, MAX_LOG_MESSAGE_LENGTH, MAX_TOTAL_HEADER_BYTES};
use crate::phase::Phase;
use crate::request::Bytes;
use crate::response::Response;
use crate::transaction_contract::{clock_now_ms, ErrorClass};
use zeroize::Zeroizing;

const SOURCE: &str = "response_companion_transport";

mod asynchronous;
mod listener;
pub use listener::{AcceptedConnection, Listener};

/// Explicit private peer identity and bounded per-connection input limits.
#[derive(Debug, Clone, Copy)]
pub struct Config {
    /// Kernel-reported UID/GID of the expected observer.
    pub expected_peer: (u32, u32),
    /// Absolute deadline budget for each complete frame or RESULT write.
    pub io_timeout_ms: u64,
    /// Maximum response headers before stripping a matching :status field.
    pub max_header_count: usize,
    /// Maximum aggregate name/value bytes, including :status.
    pub max_header_bytes: usize,
}

impl Config {
    fn validate(self) -> Result<(), Error> {
        if self.io_timeout_ms == 0
            || self.max_header_count == 0
            || self.max_header_count > MAX_HEADER_COUNT
            || self.max_header_bytes == 0
            || self.max_header_bytes > MAX_TOTAL_HEADER_BYTES
        {
            return Err(error(
                ErrorCode::InvalidConfig,
                "MRC1 transport limits are invalid",
            ));
        }
        deadline(self.io_timeout_ms).map(|_| ())
    }
}

#[derive(Default)]
struct State {
    headers: bool,
    committed: bool,
    eos: bool,
    outcome: bool,
    precommit_terminal: bool,
    latest: OwnedDecision,
}

struct PreparedResult {
    operation: Result<(), Error>,
    payload: Zeroizing<Vec<u8>>,
}

/// A peer-verified connection; successful RELEASE/CANCEL permits another CLAIM.
/// Any framing, I/O or operation failure closes it and releases its live lease.
pub struct Connection<'s, 'r, O: RuntimeOps, S> {
    registry: &'s CompanionRegistry<'r, O>,
    session: Option<CompanionSession<'s, 'r, O>>,
    stream: Option<S>,
    config: Config,
    state: State,
}

impl<'s, 'r, O: RuntimeOps, S> Connection<'s, 'r, O, S> {
    /// Adopt a transport whose peer identity matches the configured UID/GID.
    /// Custom FrameStream implementations are responsible for authentic peer
    /// identity and deadline semantics; UnixStream reads them from the kernel.
    ///
    /// # Errors
    /// Invalid limits, unavailable clock, or missing/mismatched peer credentials.
    pub fn new(
        registry: &'s CompanionRegistry<'r, O>,
        stream: S,
        config: Config,
    ) -> Result<Self, Error>
    where
        S: FrameStream,
    {
        Self::with_peer(registry, stream, config, FrameStream::peer_identity)
    }

    fn with_peer(
        registry: &'s CompanionRegistry<'r, O>,
        stream: S,
        config: Config,
        peer: impl FnOnce(&S) -> Option<(u32, u32)>,
    ) -> Result<Self, Error> {
        config.validate()?;
        if peer(&stream) != Some(config.expected_peer) {
            return Err(error(
                ErrorCode::Protocol,
                "MRC1 observer peer identity is not trusted",
            ));
        }
        Ok(Self {
            registry,
            session: None,
            stream: Some(stream),
            config,
            state: State::default(),
        })
    }

    /// Whether the connection can process another frame.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.stream.is_some()
    }

    /// Read, validate and process one bounded frame, then send exactly one RESULT.
    /// No transaction callback or registry ownership may run on another thread.
    ///
    /// # Errors
    /// Peer close, timeout, malformed/oversized frame, invalid phase, backend
    /// or event failure. Every error permanently closes this connection.
    pub fn serve_next(&mut self) -> Result<(), Error>
    where
        S: FrameStream,
    {
        let frame = self.receive_frame();
        let (opcode, payload) = match frame {
            Ok(frame) => frame,
            Err(error) => {
                self.close_with(error_class(error.code));
                return Err(error);
            }
        };
        let reply = match self.prepare_result(opcode, &payload) {
            Ok(reply) => reply,
            Err(failure) => {
                self.close_with(error_class(failure.code));
                return Err(failure);
            }
        };
        if let Err(failure) = self.send_result(&reply.payload) {
            self.close_with(error_class(failure.code));
            return Err(failure);
        }
        if reply.operation.is_err() {
            self.stream.take();
        }
        reply.operation
    }

    /// Stop the connection, retaining a typed local failure rather than
    /// manufacturing a client or upstream disconnect from a socket close.
    pub fn close(&mut self) {
        self.close_with(ErrorClass::Connector);
    }

    fn fail_session(&mut self, cause: ErrorClass) {
        if let Some(mut session) = self.session.take() {
            let _ = session.fail(cause);
        }
    }

    fn close_with(&mut self, cause: ErrorClass) {
        self.fail_session(cause);
        self.stream.take();
    }

    fn receive_frame(&mut self) -> Result<(u8, Zeroizing<Vec<u8>>), Error>
    where
        S: FrameStream,
    {
        let end = deadline(self.config.io_timeout_ms)?;
        let stream = self
            .stream
            .as_mut()
            .ok_or_else(|| error(ErrorCode::Io, "MRC1 connection is closed"))?;
        let mut header = [0u8; FRAME_HEADER_SIZE];
        io_result(stream.receive_exact(&mut header, end))?;
        let (opcode, size) = frame_payload(&header)?;
        let mut payload = Zeroizing::new(vec![0; size]);
        io_result(stream.receive_exact(&mut payload, end))?;
        Ok((opcode, payload))
    }

    fn send_result(&mut self, payload: &[u8]) -> Result<(), Error>
    where
        S: FrameStream,
    {
        let end = deadline(self.config.io_timeout_ms)?;
        let stream = self
            .stream
            .as_mut()
            .ok_or_else(|| error(ErrorCode::Io, "MRC1 connection is closed"))?;
        let header = result_header(payload.len());
        io_result(stream.send_all(&header, end))?;
        io_result(stream.send_all(payload, end))
    }

    fn prepare_result(&mut self, opcode: u8, payload: &[u8]) -> Result<PreparedResult, Error> {
        let operation = self.process(opcode, payload);
        if let Err(ref failure) = operation {
            self.fail_session(error_class(failure.code));
        }
        let include_decision = matches!(
            opcode,
            OPCODE_RESPONSE_BODY | OPCODE_COMMIT | OPCODE_OUTCOME
        ) || (operation.is_ok()
            && matches!(
                opcode,
                OPCODE_CLAIM | OPCODE_RESPONSE_HEADERS | OPCODE_RESPONSE_EOS
            ));
        let payload = encode_result(
            opcode,
            operation.as_ref().err(),
            include_decision.then(|| self.state.latest.view()),
        )?;
        Ok(PreparedResult { operation, payload })
    }

    fn active(&mut self) -> Result<&mut CompanionSession<'s, 'r, O>, Error> {
        self.session
            .as_mut()
            .ok_or_else(|| error(ErrorCode::PhaseSequence, "MRC1 operation requires CLAIM"))
    }

    fn process(&mut self, opcode: u8, payload: &[u8]) -> Result<(), Error> {
        if self.session.is_none() {
            if opcode != OPCODE_CLAIM {
                return Err(sequence("MRC1 connection requires CLAIM"));
            }
            let text = std::str::from_utf8(payload)
                .map_err(|_| error(ErrorCode::Protocol, "MRC1 capability is invalid"))?;
            let handle = ResponseHandle::try_from(text)
                .map_err(|_| error(ErrorCode::Protocol, "MRC1 capability framing is invalid"))?;
            self.session = Some(self.registry.claim_handle(&handle)?);
            self.state = State::default();
            return Ok(());
        }
        match opcode {
            OPCODE_RESPONSE_HEADERS => {
                if self.state.headers {
                    return Err(sequence("MRC1 P3 is duplicated"));
                }
                let parsed = parse_headers(payload, self.config)?;
                let response = Response {
                    status: parsed.status,
                    http_version: Some(parsed.version),
                    headers: &parsed.headers,
                    body: Bytes::EMPTY,
                };
                let mut decision = OwnedDecision::new();
                self.active()?
                    .process_response_headers(&response, &mut decision)?;
                validate_decision(&decision.view())?;
                self.state.latest = decision;
                self.state.headers = true;
            }
            OPCODE_COMMIT => {
                if !self.state.headers
                    || self.state.committed
                    || self.state.eos
                    || payload.len() != 2
                    || payload[0] != 1
                    || payload[1] > 1
                {
                    return Err(sequence(
                        "MRC1 COMMIT requires P3 and valid commitment flags",
                    ));
                }
                self.active()?
                    .set_response_commit_state(true, payload[1] == 1)?;
                self.state.committed = true;
            }
            OPCODE_RESPONSE_BODY => {
                if payload.len() > MAX_BODY_CHUNK {
                    return Err(error(
                        ErrorCode::Protocol,
                        "MRC1 response chunk exceeds its limit",
                    ));
                }
                self.require_body()?;
                self.active()?.append_response_body_chunk(payload)?;
            }
            OPCODE_RESPONSE_EOS => {
                self.require_body()?;
                if !payload.is_empty() {
                    return Err(sequence("MRC1 EOS payload must be empty"));
                }
                let mut decision = OwnedDecision::new();
                self.active()?.finish_response_body(&mut decision)?;
                validate_decision(&decision.view())?;
                self.state.latest = decision;
                self.state.eos = true;
            }
            OPCODE_OUTCOME => self.outcome(payload)?,
            OPCODE_CANCEL => {
                let cause = if payload.len() == 1 {
                    CancelCause::from_raw(payload[0])
                } else {
                    None
                }
                .ok_or_else(|| error(ErrorCode::Protocol, "MRC1 CANCEL cause is invalid"))?;
                match cause {
                    CancelCause::ClientCancel | CancelCause::UpstreamDisconnect => {
                        self.active()?
                            .cancel(cause == CancelCause::UpstreamDisconnect)?
                    }
                    _ => self.active()?.fail(cancel_class(cause))?,
                }
                self.session.take();
                self.state = State::default();
            }
            OPCODE_RELEASE => {
                let decision = self.state.latest.view();
                let precommit = self.state.headers
                    && self.state.outcome
                    && self.state.precommit_terminal
                    && !self.state.committed
                    && decision.phase == Phase::ResponseHeaders
                    && decision.disruptive != 0
                    && matches!(
                        decision.kind,
                        DecisionKind::Deny
                            | DecisionKind::Redirect
                            | DecisionKind::Drop
                            | DecisionKind::ConnectionAbort
                    );
                if !payload.is_empty() || !(self.state.eos || precommit) {
                    return Err(sequence(
                        "MRC1 RELEASE requires EOS or a terminal precommit outcome",
                    ));
                }
                self.active()?.release()?;
                self.session.take();
                self.state = State::default();
            }
            _ => return Err(error(ErrorCode::Protocol, "MRC1 opcode is invalid")),
        }
        Ok(())
    }

    fn require_body(&self) -> Result<(), Error> {
        if !self.state.headers || !self.state.committed || self.state.eos {
            Err(sequence("MRC1 body requires committed P3 and a single EOS"))
        } else {
            Ok(())
        }
    }

    fn outcome(&mut self, payload: &[u8]) -> Result<(), Error> {
        if !self.state.headers || self.state.outcome {
            return Err(sequence(
                "MRC1 OUTCOME requires P3 and must be recorded once",
            ));
        }
        if payload.len() != 4 || payload[1] > 1 {
            return Err(error(
                ErrorCode::Protocol,
                "MRC1 OUTCOME framing is invalid",
            ));
        }
        let action = DecisionAction::from_raw(i32::from(payload[0]))
            .ok_or_else(|| error(ErrorCode::Protocol, "MRC1 OUTCOME action is invalid"))?;
        let aborted = payload[1] == 1;
        let visible = i32::from(u16::from_be_bytes([payload[2], payload[3]]));
        let mut decision = self.state.latest.view();
        if self.state.committed
            && self.state.eos
            && decision.phase == Phase::ResponseBody
            && decision.disruptive != 0
            && matches!(
                decision.kind,
                DecisionKind::Deny
                    | DecisionKind::Redirect
                    | DecisionKind::Drop
                    | DecisionKind::ConnectionAbort
            )
        {
            decision.late_intervention = 1;
        }
        let decision = OwnedDecision::from(decision);
        self.active()?.record_host_action(
            &decision.view(),
            HostAction {
                actual_action: action,
                visible_http_status: visible,
                connection_aborted: aborted,
                transport_result: if action == DecisionAction::StreamReset {
                    "stream_reset"
                } else if aborted {
                    "connection_aborted"
                } else if action == DecisionAction::LogOnly {
                    "log_only"
                } else {
                    "http_status"
                },
            },
        )?;
        self.state.outcome = true;
        self.state.precommit_terminal = !self.state.committed
            && wire::precommit_outcome_matches(
                decision.view().kind,
                decision.view().http_status,
                action,
                visible,
                aborted,
            );
        self.state.latest = decision;
        Ok(())
    }
}

impl<O: RuntimeOps, S> Drop for Connection<'_, '_, O, S> {
    fn drop(&mut self) {
        self.close();
    }
}

fn frame_payload(header: &[u8; FRAME_HEADER_SIZE]) -> Result<(u8, usize), Error> {
    if &header[..4] != MAGIC || header[4] != PROTOCOL_VERSION || header[6..8] != [0, 0] {
        return Err(error(ErrorCode::Protocol, "MRC1 frame header is invalid"));
    }
    let opcode = header[5];
    let size = u32::from_be_bytes(header[8..12].try_into().expect("four header bytes")) as usize;
    if size > max_payload_for_opcode(opcode) {
        return Err(error(
            ErrorCode::Protocol,
            "MRC1 frame exceeds its payload limit",
        ));
    }
    Ok((opcode, size))
}

fn result_header(size: usize) -> [u8; FRAME_HEADER_SIZE] {
    let mut header = [0; FRAME_HEADER_SIZE];
    header[..4].copy_from_slice(MAGIC);
    header[4] = PROTOCOL_VERSION;
    header[5] = OPCODE_RESULT;
    header[8..12].copy_from_slice(&(size as u32).to_be_bytes());
    header
}

fn validate_decision(decision: &Decision<'_>) -> Result<(), Error> {
    for (text, maximum) in [
        (decision.redirect_url, MAX_REDIRECT),
        (decision.rule_id, MAX_RULE_ID),
        (decision.reason, MAX_LOG_MESSAGE_LENGTH),
        (decision.log_message, MAX_LOG_MESSAGE_LENGTH),
        (decision.intervention.redirect_url, MAX_REDIRECT),
        (decision.intervention.log_message, MAX_LOG_MESSAGE_LENGTH),
    ] {
        if text.is_some_and(|text| text.len() > maximum || text.contains('\0')) {
            return Err(error(
                ErrorCode::ModsecurityFailure,
                "MRC1 backend decision text exceeds its contract",
            ));
        }
    }
    Ok(())
}

fn encode_result(
    opcode: u8,
    failure: Option<&Error>,
    decision: Option<Decision<'_>>,
) -> Result<Zeroizing<Vec<u8>>, Error> {
    let fallback = Decision {
        kind: DecisionKind::Error,
        ..Decision::new()
    };
    let decision = decision.as_ref().unwrap_or(&fallback);
    validate_decision(decision)?;
    let redirect = decision.redirect_url.unwrap_or("").as_bytes();
    let rule = decision.rule_id.unwrap_or("").as_bytes();
    let status = u16::try_from(decision.http_status).map_err(|_| {
        error(
            ErrorCode::ModsecurityFailure,
            "MRC1 backend status cannot be encoded",
        )
    })?;
    let code = failure.map_or(ErrorCode::None, |error| error.code);
    let flags = u8::from(decision.body_limit != 0) * RESULT_RESPONSE_BODY_LIMIT;
    if flags != 0
        && (!decision::is_body_limit(Some(decision))
            || decision.phase != Phase::ResponseBody
            || !result_flags_valid(
                u32::from(flags),
                failure.is_none() && matches!(opcode, OPCODE_RESPONSE_EOS | OPCODE_OUTCOME),
                Some(decision.kind),
                u32::from(status),
                code as u32,
                redirect.len(),
                rule.len(),
            ))
    {
        return Err(error(
            ErrorCode::ModsecurityFailure,
            "MRC1 backend body-limit result is invalid",
        ));
    }
    let mut payload = Zeroizing::new(Vec::with_capacity(12 + redirect.len() + rule.len()));
    payload.extend_from_slice(&[
        opcode,
        if failure.is_none() {
            RESULT_OK
        } else {
            RESULT_ERROR
        },
        decision.kind as u8,
        flags,
    ]);
    payload.extend_from_slice(&status.to_be_bytes());
    payload.extend_from_slice(&(code as u16).to_be_bytes());
    payload.extend_from_slice(&(redirect.len() as u16).to_be_bytes());
    payload.extend_from_slice(&(rule.len() as u16).to_be_bytes());
    payload.extend_from_slice(redirect);
    payload.extend_from_slice(rule);
    Ok(payload)
}

struct ParsedHeaders<'a> {
    status: i32,
    version: &'a [u8],
    headers: Vec<Header<'a>>,
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, size: usize) -> Result<&'a [u8], Error> {
        if size > self.0.len() {
            return Err(error(ErrorCode::Protocol, "MRC1 text framing is truncated"));
        }
        let (value, rest) = self.0.split_at(size);
        self.0 = rest;
        Ok(value)
    }
    fn u16(&mut self) -> Result<u16, Error> {
        Ok(u16::from_be_bytes(
            self.take(2)?.try_into().expect("two bytes"),
        ))
    }
    fn text(&mut self, maximum: usize, required: bool, name: bool) -> Result<&'a [u8], Error> {
        let size = usize::from(self.u16()?);
        if size > maximum || (required && size == 0) {
            return Err(error(ErrorCode::Protocol, "MRC1 text size is invalid"));
        }
        let value = self.take(size)?;
        if !value.iter().all(|byte| *byte >= 32 && *byte != 127)
            || (name && value != b":status" && value.contains(&b':'))
        {
            return Err(error(ErrorCode::Protocol, "MRC1 header text is invalid"));
        }
        Ok(value)
    }
}

fn parse_headers(payload: &[u8], config: Config) -> Result<ParsedHeaders<'_>, Error> {
    let mut reader = Reader(payload);
    let status = i32::from(reader.u16()?);
    if !(100..=599).contains(&status) {
        return Err(error(
            ErrorCode::Protocol,
            "MRC1 response status is invalid",
        ));
    }
    let version = reader.text(MAX_HTTP_VERSION_SIZE, true, false)?;
    let count = usize::from(reader.u16()?);
    if count > config.max_header_count {
        return Err(error(
            ErrorCode::Protocol,
            "MRC1 response header count exceeds its limit",
        ));
    }
    let mut headers = Vec::with_capacity(count);
    let mut bytes = 0usize;
    let mut pseudo_seen = false;
    for _ in 0..count {
        let name = reader.text(MAX_HEADER_NAME, true, true)?;
        let value = reader.text(MAX_HEADER_VALUE, false, false)?;
        bytes = bytes.saturating_add(name.len()).saturating_add(value.len());
        if bytes > config.max_header_bytes {
            return Err(error(
                ErrorCode::HeaderTooLarge,
                "MRC1 response headers exceed their aggregate limit",
            ));
        }
        if name == b":status" {
            if pseudo_seen || value != status.to_string().as_bytes() {
                return Err(error(
                    ErrorCode::Protocol,
                    "MRC1 status pseudoheader is inconsistent",
                ));
            }
            pseudo_seen = true;
        } else {
            headers.push(Header {
                name,
                value: Some(value),
            });
        }
    }
    if !reader.0.is_empty() {
        return Err(error(
            ErrorCode::Protocol,
            "MRC1 response headers contain trailing data",
        ));
    }
    Ok(ParsedHeaders {
        status,
        version,
        headers,
    })
}

fn deadline(timeout: u64) -> Result<u64, Error> {
    let now = clock_now_ms();
    if now == 0 {
        return Err(error(
            ErrorCode::Timeout,
            "MRC1 monotonic clock is unavailable",
        ));
    }
    now.checked_add(timeout)
        .filter(|_| timeout > 0)
        .ok_or_else(|| error(ErrorCode::Timeout, "MRC1 deadline is invalid"))
}
fn io_result(result: IoResult) -> Result<(), Error> {
    match result {
        IoResult::Ok => Ok(()),
        IoResult::Timeout => Err(error(ErrorCode::Timeout, "MRC1 I/O deadline expired")),
        IoResult::PeerClosed => Err(error(ErrorCode::Io, "MRC1 peer closed the connection")),
        IoResult::Error => Err(error(ErrorCode::Io, "MRC1 I/O failed")),
    }
}
fn sequence(message: &str) -> Error {
    error(ErrorCode::PhaseSequence, message)
}
fn error(code: ErrorCode, message: &str) -> Error {
    Error::with(code, message, SOURCE)
}
fn cancel_class(cause: CancelCause) -> ErrorClass {
    match cause {
        CancelCause::ClientCancel => ErrorClass::ClientCancel,
        CancelCause::UpstreamDisconnect => ErrorClass::UpstreamDisconnect,
        CancelCause::ConnectorError => ErrorClass::Connector,
        CancelCause::ProtocolError => ErrorClass::Protocol,
        CancelCause::EngineTimeout => ErrorClass::EngineTimeout,
        CancelCause::EngineUnavailable => ErrorClass::EngineUnavailable,
        CancelCause::InvalidEngineResponse => ErrorClass::InvalidEngineResponse,
    }
}
fn error_class(code: ErrorCode) -> ErrorClass {
    match code {
        ErrorCode::ModsecurityFailure => ErrorClass::InvalidEngineResponse,
        ErrorCode::BodyTooLarge => ErrorClass::BodyLimit,
        ErrorCode::EventTooLarge => ErrorClass::EventLimit,
        ErrorCode::Timeout => ErrorClass::EngineTimeout,
        ErrorCode::RuntimeUnavailable => ErrorClass::EngineUnavailable,
        ErrorCode::CorrelationMissing => ErrorClass::CorrelationMissing,
        ErrorCode::CorrelationExpired => ErrorClass::CorrelationExpired,
        ErrorCode::CorrelationMismatch => ErrorClass::CorrelationMismatch,
        ErrorCode::PhaseSequence => ErrorClass::PhaseSequence,
        ErrorCode::Protocol | ErrorCode::HeaderTooLarge => ErrorClass::Protocol,
        _ => ErrorClass::Connector,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        Config {
            expected_peer: (0, 0),
            io_timeout_ms: 1000,
            max_header_count: MAX_HEADER_COUNT,
            max_header_bytes: MAX_TOTAL_HEADER_BYTES,
        }
    }

    #[test]
    fn header_wire_contract_preserves_bytes_and_checks_status_and_exact_consumption() {
        // Independently specified C wire layout: 200, HTTP/1.1, two fields.
        let payload =
            b"\x00\xc8\x00\x08HTTP/1.1\x00\x02\x00\x07:status\x00\x03200\x00\x01x\x00\x01\xff";
        let parsed = parse_headers(payload, config()).unwrap();
        assert_eq!(parsed.status, 200);
        assert_eq!(parsed.version, b"HTTP/1.1");
        let mut raw_version = payload.to_vec();
        raw_version[11] = 0xff;
        assert_eq!(
            parse_headers(&raw_version, config()).unwrap().version,
            b"HTTP/1.\xff"
        );
        assert_eq!(
            parsed.headers,
            [Header {
                name: b"x",
                value: Some(b"\xff")
            }]
        );
        for size in 0..payload.len() {
            assert!(parse_headers(&payload[..size], config()).is_err());
        }
        let mut trailing = payload.to_vec();
        trailing.push(0);
        assert!(parse_headers(&trailing, config()).is_err());
        let mut mismatch = payload.to_vec();
        let offset = mismatch
            .windows(3)
            .position(|bytes| bytes == b"200")
            .unwrap();
        mismatch[offset] = b'4';
        assert!(parse_headers(&mismatch, config()).is_err());
    }

    #[test]
    fn configured_header_limits_accept_the_boundary_and_reject_excess() {
        let payload = b"\x00\xc8\x00\x08HTTP/1.1\x00\x01\x00\x01x\x00\x02ok";
        assert!(parse_headers(
            payload,
            Config {
                max_header_count: 1,
                max_header_bytes: 3,
                ..config()
            }
        )
        .is_ok());
        assert_eq!(
            parse_headers(
                payload,
                Config {
                    max_header_bytes: 2,
                    ..config()
                }
            )
            .err()
            .unwrap()
            .code,
            ErrorCode::HeaderTooLarge
        );
        for invalid in [
            Config {
                io_timeout_ms: 0,
                ..config()
            },
            Config {
                max_header_count: 257,
                ..config()
            },
            Config {
                max_header_bytes: 65537,
                ..config()
            },
        ] {
            assert_eq!(
                invalid.validate().unwrap_err().code,
                ErrorCode::InvalidConfig
            );
        }
    }

    #[test]
    fn result_wire_contract_matches_c_and_native_limit_flags_are_opcode_scoped() {
        assert_eq!(
            encode_result(OPCODE_CLAIM, None, Some(Decision::new()))
                .unwrap()
                .as_slice(),
            [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        );
        let limit = Decision::response_body_limit(None);
        assert_eq!(
            encode_result(OPCODE_RESPONSE_EOS, None, Some(limit))
                .unwrap()
                .as_slice(),
            [4, 0, 2, 1, 1, 147, 0, 0, 0, 0, 0, 0]
        );
        assert!(encode_result(OPCODE_RESPONSE_HEADERS, None, Some(limit)).is_err());
        let failure = error(ErrorCode::Timeout, "timeout");
        assert!(encode_result(OPCODE_RESPONSE_EOS, Some(&failure), Some(limit)).is_err());
    }
}
