// SPDX-License-Identifier: Apache-2.0
//! Bounded request-side MSE1 client over [`std::io::Read`] and [`std::io::Write`].
//!
//! The transport owner must establish peer identity and set read/write deadlines
//! before constructing this synchronous client. No socket, timer, async runtime
//! or Wasm host API is selected here. Each command waits for one validated RESULT;
//! request bodies are supplied as bounded chunks rather than collected.
//!
//! A successful request EOS does not finish the native transaction. [`crate::engine_request::RequestClient::handoff`]
//! transfers the same connection and transaction ID to response handling, or to the
//! host that must apply and acknowledge an intervention. No OUTCOME, FINISH or
//! DESTROY command is fabricated by this request-side adapter.

pub(crate) mod payload;

use crate::engine_wire::{read_frame, write_frame};
use std::{
    fmt,
    io::{self, Read, Write},
};
use zeroize::Zeroizing;

/// Maximum request-body chunk accepted by MSE1 v1.
pub const MAX_REQUEST_CHUNK: usize = 32768;

/// One byte-preserving request header. Header names must be HTTP tokens and
/// values cannot contain line breaks or other forbidden control bytes.
pub struct Header<'a> {
    /// Header name, at most 256 bytes.
    pub name: &'a [u8],
    /// Header value, at most 8192 bytes. Non-UTF-8 field bytes are retained.
    pub value: &'a [u8],
}

/// Borrowed BEGIN metadata. Its wire limits match the native MSE1 decoder.
pub struct RequestHead<'a> {
    /// Required method, at most 32 bytes.
    pub method: &'a str,
    /// Required request target, at most 4096 bytes.
    pub uri: &'a str,
    /// Required protocol version, at most 32 bytes.
    pub http_version: &'a str,
    /// Optional hostname, at most 255 bytes.
    pub hostname: &'a str,
    /// Client IP address, at most 255 bytes.
    pub client_address: &'a str,
    /// Client port in host byte order.
    pub client_port: u16,
    /// Server IP address or native-service hostname, at most 255 bytes.
    pub server_address: &'a str,
    /// Server port in host byte order.
    pub server_port: u16,
    /// Optional trusted host request ID, at most 256 bytes.
    pub host_request_id: &'a str,
    /// At most 128 headers; the complete BEGIN payload is at most 64 KiB.
    pub headers: &'a [Header<'a>],
}

/// Engine decision for this request phase. A chunk Allow is not an EOS decision.
#[derive(PartialEq, Eq)]
pub enum RequestDecision {
    /// Continue the current request phase.
    Allow,
    /// Non-disruptive logging decision; continue without claiming a host action.
    LogOnly,
    /// The host must apply this denial and acknowledge it on the same connection.
    Deny { status: u16 },
    /// The host must apply this redirect and acknowledge it on the same connection.
    /// The location is retained exactly, including an empty native redirect.
    Redirect {
        status: u16,
        location: Zeroizing<String>,
    },
}

impl fmt::Debug for RequestDecision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Allow => f.write_str("Allow"),
            Self::LogOnly => f.write_str("LogOnly"),
            Self::Deny { status } => f.debug_struct("Deny").field("status", status).finish(),
            Self::Redirect { status, .. } => f
                .debug_struct("Redirect")
                .field("status", status)
                .field("location", &"[redacted]")
                .finish(),
        }
    }
}

impl RequestDecision {
    fn intervenes(&self) -> bool {
        matches!(self, Self::Deny { .. } | Self::Redirect { .. })
    }
}

/// Known terminal error classifications returned by the MSE1 service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteError {
    Protocol,
    State,
    Runtime,
    Limit,
    Internal,
}

/// Fixed, payload-free client errors. Protocol/transport/remote failures poison
/// the client; invalid input or command order is rejected before any wire write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientError {
    InvalidInput,
    InvalidState,
    Protocol,
    Transport(io::ErrorKind),
    Remote(RemoteError),
}

impl fmt::Display for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidInput => "invalid MSE1 request input",
            Self::InvalidState => "invalid MSE1 request client state",
            Self::Protocol => "invalid MSE1 request result",
            Self::Transport(_) => "MSE1 request transport failed",
            Self::Remote(_) => "MSE1 service rejected request command",
        })
    }
}
impl std::error::Error for ClientError {}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Start,
    Request,
    RequestNoBody,
    Complete,
    Intervened,
    Failed,
}

#[derive(Default)]
pub(crate) struct HandoffState {
    pub(crate) request_eos: bool,
    pub(crate) no_body_request: bool,
    pub(crate) http1: bool,
    pub(crate) connection_begin: bool,
    pub(crate) pending: Option<PendingDecision>,
}

pub(crate) struct PendingDecision {
    pub(crate) phase: u8,
    pub(crate) decision: RequestDecision,
}

impl PendingDecision {
    pub(crate) fn capture(decision: &RequestDecision, phase: u8) -> Option<Self> {
        let decision = match decision {
            RequestDecision::Deny { status } => RequestDecision::Deny { status: *status },
            RequestDecision::Redirect { status, location } => RequestDecision::Redirect {
                status: *status,
                location: location.clone(),
            },
            _ => return None,
        };
        Some(Self { phase, decision })
    }
}

/// One request and one native transaction on a caller-configured transport.
pub struct RequestClient<T> {
    transport: T,
    stage: Stage,
    id: Zeroizing<String>,
    context: HandoffState,
}

impl<T: Read + Write> RequestClient<T> {
    /// Uses an already authenticated transport with caller-managed deadlines.
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            stage: Stage::Start,
            id: Zeroizing::new(String::new()),
            context: HandoffState::default(),
        }
    }

    /// Sends bounded request metadata and validates the BEGIN decision. Native
    /// No-Body mode may already return a body-phase decision, while the separate
    /// MSE1 request EOS is still required before an allowed request can hand off.
    ///
    /// # Errors
    /// Rejects invalid metadata/order or a failed/invalid service exchange.
    pub fn begin(&mut self, head: &RequestHead<'_>) -> Result<RequestDecision, ClientError> {
        self.require(Stage::Start)?;
        let payload = payload::encode_begin(head)?;
        let decision = self.exchange(1, &payload, Stage::Request)?;
        self.context.http1 = matches!(head.http_version, "HTTP/1.0" | "HTTP/1.1");
        Ok(decision)
    }

    /// Sends at most [`MAX_REQUEST_CHUNK`] bytes without accumulating a body.
    ///
    /// # Errors
    /// Rejects oversized chunks, invalid order or a failed service exchange.
    pub fn append_chunk(&mut self, chunk: &[u8]) -> Result<RequestDecision, ClientError> {
        self.require(Stage::Request)?;
        if chunk.len() > MAX_REQUEST_CHUNK {
            return Err(ClientError::InvalidInput);
        }
        self.exchange(2, chunk, Stage::Request)
    }

    /// Sends the one request EOS and validates the request-body decision.
    ///
    /// # Errors
    /// Rejects invalid order or a failed/invalid service exchange.
    pub fn end_request(&mut self) -> Result<RequestDecision, ClientError> {
        if !matches!(self.stage, Stage::Request | Stage::RequestNoBody) {
            return Err(ClientError::InvalidState);
        }
        self.exchange(3, &[], Stage::Complete)
    }

    /// Original native transaction ID, available after a successful BEGIN.
    pub fn transaction_id(&self) -> Option<&str> {
        (!self.id.is_empty()).then_some(self.id.as_str())
    }

    /// Transfers the exact connection after EOS or a genuine intervention.
    /// The receiver owns response/host-outcome handling and normal finalization.
    ///
    /// # Errors
    /// An incomplete or poisoned client cannot hand off a usable transaction.
    pub fn handoff(self) -> Result<RequestHandoff<T>, ClientError> {
        if !matches!(self.stage, Stage::Complete | Stage::Intervened) {
            return Err(ClientError::InvalidState);
        }
        Ok(RequestHandoff {
            transport: self.transport,
            id: self.id,
            context: self.context,
        })
    }

    fn require(&self, expected: Stage) -> Result<(), ClientError> {
        if self.stage != expected {
            return Err(ClientError::InvalidState);
        }
        Ok(())
    }

    fn exchange(
        &mut self,
        command: u8,
        data: &[u8],
        next: Stage,
    ) -> Result<RequestDecision, ClientError> {
        // Any partial exchange is terminal. Only a completely checked RESULT
        // restores a usable state; no following command can consume stale bytes.
        self.stage = Stage::Failed;
        write_frame(&mut self.transport, command, data)
            .and_then(|()| self.transport.flush())
            .map_err(|error| ClientError::Transport(error.kind()))?;
        let frame = read_frame(&mut self.transport)
            .map_err(classify_read)?
            .ok_or(ClientError::Protocol)?;
        let result = payload::parse_result(&frame, command)?;
        if command == 3 && result.phase == 0 && !self.context.connection_begin {
            return Err(ClientError::Protocol);
        }
        if self.id.is_empty() {
            self.id.push_str(result.transaction_id);
        } else if self.id.as_str() != result.transaction_id {
            return Err(ClientError::Protocol);
        }
        if command == 1 {
            self.context.connection_begin = result.phase == 0;
            self.context.no_body_request = result.no_body_begin;
        }
        self.context.request_eos |= command == 3;
        self.context.pending = PendingDecision::capture(&result.decision, result.phase);
        self.stage = if result.decision.intervenes() {
            Stage::Intervened
        } else if result.no_body_begin {
            // Native body processing has finished without a body path. Do not
            // send chunks or infer that the separate wire EOS already happened.
            Stage::RequestNoBody
        } else {
            next
        };
        Ok(result.decision)
    }
}

pub(crate) fn classify_read(error: io::Error) -> ClientError {
    match error.kind() {
        io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof => ClientError::Protocol,
        kind => ClientError::Transport(kind),
    }
}

/// Verified transfer of the still-live original transaction. This is neither
/// proof that a host applied a decision nor a native FINISH/DESTROY operation.
pub struct RequestHandoff<T> {
    transport: T,
    id: Zeroizing<String>,
    context: HandoffState,
}

impl<T> RequestHandoff<T> {
    /// Original native transaction identity for the next protocol owner.
    pub fn transaction_id(&self) -> &str {
        self.id.as_str()
    }

    /// Whether a Deny/Redirect still requires the host's actual outcome.
    pub fn intervention_pending(&self) -> bool {
        self.context.pending.is_some()
    }

    /// Gives the next protocol owner the unchanged connection. That owner must
    /// retain this handoff's transaction ID before consuming it when needed.
    pub fn into_transport(self) -> T {
        self.transport
    }

    pub(crate) fn into_parts(self) -> (T, Zeroizing<String>, HandoffState) {
        (self.transport, self.id, self.context)
    }
}

#[cfg(test)]
mod tests;
