// SPDX-License-Identifier: Apache-2.0
//! Response and completion on the original MSE1 connection and transaction.
//!
//! This synchronous library continues a validated request handoff. The transport
//! owner still establishes peer identity and read/write deadlines. Response bytes
//! are offered in bounded chunks; the client neither writes an HTTP response nor
//! chooses a socket, timer, Wasm API or native context.
//!
//! `commit` reports actual commitment of the original response. `acknowledge_outcome`
//! reports an action the caller actually took; neither operation is automatic.
//! Safe/Strict policy remains the service's authority. MSE1 v1 cannot acknowledge
//! a Strict HTTP/2 stream reset. A body mode of None has no wire capability bit:
//! callers using that configuration send response EOS without offering chunks.
//! Dropping an incomplete owner only drops its transport, without inventing
//! OUTCOME, FINISH or DESTROY. Successful `finish` checks both final replies.

mod payload;
pub use crate::engine_request::{ClientError, Header, RequestDecision as ResponseDecision};
use crate::{
    engine_request::{classify_read, HandoffState, PendingDecision, RequestHandoff},
    engine_wire::{read_frame, write_frame, Frame},
};
use std::io::{Read, Write};
use zeroize::Zeroizing;

/// Borrowed response metadata with the existing MSE1 v1 field limits.
pub struct ResponseHead<'a> {
    /// Origin status, in the native wire range 100 through 999.
    pub status: u16,
    /// Required protocol version, at most 32 bytes.
    pub http_version: &'a str,
    /// At most 128 byte-preserving headers, within the 64 KiB frame limit.
    pub headers: &'a [Header<'a>],
}

/// The action the caller reports as actually taken, never an inferred action.
pub enum HostOutcome {
    /// The caller applied the pending denial and this visible status.
    Denied { status: u16 },
    /// The caller applied the pending redirect and this visible status.
    Redirected { status: u16 },
    /// The caller continued a committed response under the service's Safe policy.
    LogOnly { visible_status: u16 },
    /// The caller observed an actual HTTP/1 connection abort under Strict policy.
    Http1ConnectionAborted { visible_status: u16 },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    AwaitResponse,
    Response,
    Complete,
    Intervened,
    Finished,
    Failed,
}

/// The response owner of the same transport and native transaction.
pub struct ResponseClient<T> {
    transport: T,
    id: Zeroizing<String>,
    context: HandoffState,
    stage: Stage,
    lifecycle: u16,
    commit: [bool; 2],
    visible_status: u16,
}

impl<T: Read + Write> ResponseClient<T> {
    /// Takes the existing validated request handoff without opening a connection.
    pub fn new(handoff: RequestHandoff<T>) -> Self {
        let (transport, id, context) = handoff.into_parts();
        let stage = if context.pending.is_some() {
            Stage::Intervened
        } else {
            Stage::AwaitResponse
        };
        let lifecycle = if context.request_eos { 4 } else { 0 };
        Self {
            transport,
            id,
            context,
            stage,
            lifecycle,
            commit: [false, false],
            visible_status: 0,
        }
    }

    /// Original native transaction identity, retained until the owner is consumed.
    pub fn transaction_id(&self) -> &str {
        self.id.as_str()
    }

    /// Whether a genuine intervention still needs the caller's outcome.
    pub fn intervention_pending(&self) -> bool {
        self.context.pending.is_some()
    }

    /// Whether a pending NoBody P2 BEGIN still needs the separate wire EOS.
    /// This query neither sends EOS nor acknowledges a host intervention.
    pub fn request_eos_pending(&self) -> bool {
        self.context.no_body_request
            && !self.context.request_eos
            && self.context.pending.as_ref().is_some_and(|p| p.phase == 3)
    }

    /// Sends bounded response metadata after a completed allowed request.
    ///
    /// # Errors
    /// Rejects invalid metadata/order or a failed service exchange.
    pub fn begin_response(
        &mut self,
        head: &ResponseHead<'_>,
    ) -> Result<ResponseDecision, ClientError> {
        self.require(Stage::AwaitResponse)?;
        let bytes = payload::encode_headers_command(head)?;
        let decision = self.decision(4, &bytes, self.lifecycle | 8, Stage::Response)?;
        self.visible_status = head.status;
        Ok(decision)
    }

    /// Offers at most 32 KiB without collecting a response body. Configuration
    /// None requires EOS directly; the service rejects chunks for that mode.
    ///
    /// # Errors
    /// Rejects oversized chunks, invalid order or a failed service exchange.
    pub fn append_chunk(&mut self, chunk: &[u8]) -> Result<ResponseDecision, ClientError> {
        self.require(Stage::Response)?;
        if chunk.len() > 32768 {
            return Err(ClientError::InvalidInput);
        }
        self.decision(5, chunk, self.lifecycle, Stage::Response)
    }

    /// Sends the one response EOS, including explicitly unobserved NoBody EOS.
    ///
    /// # Errors
    /// Rejects invalid order or a failed service exchange.
    pub fn end_response(&mut self) -> Result<ResponseDecision, ClientError> {
        self.require(Stage::Response)?;
        self.decision(6, &[], self.lifecycle | 16, Stage::Complete)
    }

    /// Reports actual monotonic commitment of the original response. It does not
    /// mark a replacement deny/redirect as already-sent origin bytes.
    ///
    /// # Errors
    /// Rejects commitment before P3, reversal, body without headers, or a failed
    /// service exchange. The caller must not report unobserved writes.
    pub fn commit(&mut self, headers_sent: bool, body_started: bool) -> Result<(), ClientError> {
        if !matches!(
            self.stage,
            Stage::Response | Stage::Complete | Stage::Intervened
        ) || self.lifecycle & 8 == 0
        {
            return Err(ClientError::InvalidState);
        }
        if ((self.commit[0] || body_started) && !headers_sent) || (self.commit[1] && !body_started)
        {
            return Err(ClientError::InvalidInput);
        }
        let previous = self.stage;
        let frame = self.exchange(7, &[u8::from(headers_sent), u8::from(body_started)])?;
        self.check_allow(&frame, 7, 4, self.lifecycle, false)?;
        self.commit = [headers_sent, body_started];
        self.stage = previous;
        Ok(())
    }

    /// Acknowledges wire EOS for the specifically validated pending NoBody P2
    /// BEGIN handoff, keeping its original Deny/Redirect pending.
    ///
    /// # Errors
    /// Rejects missing/ineligible/repeated request EOS or a failed exchange.
    pub fn acknowledge_request_eos(&mut self) -> Result<(), ClientError> {
        self.require(Stage::Intervened)?;
        if !self.context.no_body_request
            || self.context.request_eos
            || self.context.pending.as_ref().is_none_or(|p| p.phase != 3)
        {
            return Err(ClientError::InvalidState);
        }
        let frame = self.exchange(3, &[])?;
        self.check_allow(&frame, 3, 3, self.lifecycle | 4, false)?;
        self.context.request_eos = true;
        self.lifecycle |= 4;
        self.stage = Stage::Intervened;
        Ok(())
    }

    /// Reports the caller's actual outcome once. Early actions must match the
    /// pending denial/redirect. Late actions retain the origin visible status;
    /// only the service's configured Safe/Strict policy can accept them.
    ///
    /// # Errors
    /// Rejects inconsistent/repeated outcomes, HTTP/1 abort on another request
    /// protocol, or a failed/invalid service acknowledgement.
    pub fn acknowledge_outcome(&mut self, outcome: HostOutcome) -> Result<(), ClientError> {
        self.require(Stage::Intervened)?;
        let pending = self
            .context
            .pending
            .as_ref()
            .ok_or(ClientError::InvalidState)?;
        let encoded = payload::encode_outcome(
            outcome,
            payload::OutcomeContext {
                pending,
                committed: self.commit[0] || self.commit[1],
                http1: self.context.http1,
                visible_status: self.visible_status,
                flags: self.lifecycle,
            },
        )?;
        let frame = self.exchange(10, &encoded.data)?;
        payload::check_ack(&frame, encoded.acknowledgement(&self.id))?;
        self.context.pending = None;
        self.stage = Stage::Intervened;
        Ok(())
    }

    /// Consumes the owner, validating FINISH and then DESTROY exactly once.
    /// The FINISH ID must remain original; the DESTROY ID must be empty. This
    /// does not prove a physical host action and does not invent an outcome.
    ///
    /// # Errors
    /// Rejects incomplete response/unacknowledged intervention before writing.
    /// A failed FINISH never sends DESTROY; a failed exchange cannot be retried.
    pub fn finish(mut self) -> Result<(), ClientError> {
        if !matches!(self.stage, Stage::Complete | Stage::Intervened)
            || self.context.pending.is_some()
        {
            return Err(ClientError::InvalidState);
        }
        let frame = self.exchange(8, &[])?;
        self.check_allow(&frame, 8, 6, self.lifecycle | 32, false)?;
        self.stage = Stage::Finished;
        let frame = self.exchange(9, &[])?;
        self.check_allow(&frame, 9, 6, self.lifecycle | 32 | 64, true)
    }

    fn require(&self, expected: Stage) -> Result<(), ClientError> {
        if self.stage == expected {
            Ok(())
        } else {
            Err(ClientError::InvalidState)
        }
    }
    fn exchange(&mut self, command: u8, data: &[u8]) -> Result<Frame, ClientError> {
        self.stage = Stage::Failed;
        write_frame(&mut self.transport, command, data)
            .and_then(|()| self.transport.flush())
            .map_err(|error| ClientError::Transport(error.kind()))?;
        read_frame(&mut self.transport)
            .map_err(classify_read)?
            .ok_or(ClientError::Protocol)
    }
    fn decision(
        &mut self,
        command: u8,
        data: &[u8],
        flags: u16,
        next: Stage,
    ) -> Result<ResponseDecision, ClientError> {
        let frame = self.exchange(command, data)?;
        let parsed = payload::parse_decision(
            &frame,
            command,
            flags,
            self.context.connection_begin,
            self.commit[0] || self.commit[1],
        )?;
        if parsed.id != self.id.as_str() {
            return Err(ClientError::Protocol);
        }
        self.context.pending = PendingDecision::capture(&parsed.decision, parsed.phase);
        self.lifecycle = flags;
        self.stage = if self.context.pending.is_some() {
            Stage::Intervened
        } else {
            next
        };
        Ok(parsed.decision)
    }
    fn check_allow(
        &self,
        frame: &Frame,
        command: u8,
        phase: u8,
        flags: u16,
        destroyed: bool,
    ) -> Result<(), ClientError> {
        payload::check_ack(
            frame,
            payload::Ack {
                command,
                action: 0,
                phase,
                status: 0,
                flags,
                id: if destroyed { "" } else { self.id.as_str() },
                redirect: "",
            },
        )
    }
}

#[cfg(test)]
mod tests;
