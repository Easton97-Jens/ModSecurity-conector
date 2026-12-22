// SPDX-License-Identifier: Apache-2.0
//! Request authorization and reply ownership from http_authorization_service.c.
//!
//! This is the Runtime-backed authorization pipeline with a bounded HTTP head
//! parser, owner-thread TCP adapter and bounded loopback listener API. Controller/
//! CLI integration, worker scheduling and shutdown orchestration remain open.
//! A successful authorization keeps the original live
//! transaction in the response registry. The reply owns an unclaimed handle
//! until its complete authorization response has been written successfully.

use super::connector_runtime::{
    error_http_status, CompanionRegistry, ResponseHandle, Runtime, RuntimeOps, TrustedProvenance,
};
use crate::body_policy::BodyMode;
use crate::decision::{Decision, OwnedDecision};
use crate::decision_action::{self, DecisionAction};
use crate::error::{Error, ErrorCode};
use crate::headers::Header;
use crate::http_status;
use crate::limits::MAX_HEADER_COUNT;
use crate::request::{Bytes, Request};
use crate::transaction_contract::{
    ErrorClass, PHASE_MASK_P1, PHASE_MASK_P2, PHASE_MASK_P3, PHASE_MASK_P4,
};
use std::fmt::Write;
use zeroize::Zeroizing;

pub mod request_head;
pub mod tcp;

const SOURCE: &str = "http_authorization_service";
const RESPONSE_SIZE: usize = 2048;
const REDIRECT_SIZE: usize = 1024;
const BODY_CHUNK: usize = 16384;

/// Authoritative identifiers from a private one-time binding, never HTTP fields.
pub struct Attestation {
    /// Trusted run identity.
    pub run_id: Zeroizing<String>,
    /// Trusted transport case identity.
    pub transport_case_id: Zeroizing<String>,
    /// Trusted connection identity.
    pub connection_id: Zeroizing<String>,
    /// Trusted reuse observation.
    pub connection_reused: bool,
}
impl Attestation {
    fn view(&self) -> TrustedProvenance<'_> {
        TrustedProvenance {
            run_id: &self.run_id,
            transport_case_id: &self.transport_case_id,
            connection_id: &self.connection_id,
            connection_reused: self.connection_reused,
        }
    }
}

/// An adapter-owned private reservation resolver. Implementations must atomically
/// claim a one-time reservation; HTTP fields may select a capability but must
/// not supply the authoritative identifiers returned by claim.
pub trait TrustedBinding {
    /// Fixed private capability header to strip before native P1.
    fn token_header(&self) -> &'static str;
    /// Authenticate and atomically claim the private reservation.
    fn claim(&self, request: &Request<'_>) -> Result<Attestation, Error>;
    /// Optional reply attestation after native decisions, before writing HTTP.
    /// This attests to an authorization reply, not physical client delivery.
    fn complete(
        &self,
        _request: &Request<'_>,
        _status: i32,
        _response_handle: Option<&str>,
    ) -> Result<(), Error> {
        Ok(())
    }
}

/// Immutable service configuration and existing Runtime/registry ownership.
pub struct Service<'s, 'r, O: RuntimeOps> {
    runtime: &'r Runtime<O>,
    registry: &'s CompanionRegistry<'r, O>,
    binding: Option<&'s dyn TrustedBinding>,
    terminal_marker: Option<(&'static str, &'static str)>,
}

impl<'s, 'r, O: RuntimeOps> Service<'s, 'r, O> {
    /// Build a request-only service with the explicitly selected P1/P2 +
    /// companion P3/P4 profile. It never resolves profiles from HTTP headers.
    ///
    /// # Errors
    /// Missing/wrong phase route, invalid private-header/marker contract or TTL.
    pub fn new(
        runtime: &'r Runtime<O>,
        registry: &'s CompanionRegistry<'r, O>,
        binding: Option<&'s dyn TrustedBinding>,
        terminal_marker: Option<(&'static str, &'static str)>,
    ) -> Result<Self, Error> {
        let valid_profile = runtime.profile().is_some_and(|profile| {
            profile.direct_phase_mask == (PHASE_MASK_P1 | PHASE_MASK_P2)
                && profile.companion_phase_mask == (PHASE_MASK_P3 | PHASE_MASK_P4)
        });
        if !valid_profile || runtime.configuration().response_companion_ttl_ms() == 0 {
            return Err(error(
                ErrorCode::InvalidConfig,
                "authorization requires an explicit request/response-companion profile and TTL",
            ));
        }
        let capacities = registry.stats()?;
        if capacities.pending_capacity > runtime.configuration().response_companion_pending_limit()
            || capacities.total_capacity > runtime.configuration().response_companion_total_limit()
        {
            return Err(error(
                ErrorCode::InvalidConfig,
                "authorization registry exceeds the Runtime admission limits",
            ));
        }
        if binding.is_some_and(|binding| !valid_name(binding.token_header())) {
            return Err(error(
                ErrorCode::InvalidConfig,
                "authorization private header is invalid",
            ));
        }
        if terminal_marker.is_some_and(|(name, value)| {
            !valid_name(name)
                || !valid_value(value)
                || name.len() + value.len() + 4 >= RESPONSE_SIZE / 4
        }) {
            return Err(error(
                ErrorCode::InvalidConfig,
                "authorization terminal marker is invalid or too large",
            ));
        }
        Ok(Self {
            runtime,
            registry,
            binding,
            terminal_marker,
        })
    }

    /// Evaluate an already mapped borrowed request, using the same streaming
    /// pipeline as the HTTP adapter. No independent engine or synthetic rules.
    #[must_use]
    pub fn authorize_buffered(&self, request: &Request<'_>) -> Reply<'s, 'r, O> {
        if request.body.is_missing_data() {
            return self.failure(ErrorCode::HostApiFailure, Some(400));
        }
        let body = request.body.data().unwrap_or_default();
        let mut offset = 0;
        let headers_only = Request {
            body: Bytes::EMPTY,
            ..*request
        };
        self.authorize_stream(&headers_only, body.len() as u64, |output| {
            let size = output.len().min(body.len() - offset);
            output[..size].copy_from_slice(&body[offset..offset + size]);
            offset += size;
            Ok(size)
        })
    }

    /// Evaluate P1 then the complete declared body and P2. The reader receives
    /// at most 16 KiB, must honor its own absolute I/O deadline, and must return
    /// 1..=output.len() bytes until the declared length is consumed. P1 denial
    /// never reads the body. Core/native limits remain authoritative.
    #[must_use]
    pub fn authorize_stream(
        &self,
        request: &Request<'_>,
        body_size: u64,
        mut read: impl FnMut(&mut [u8]) -> Result<usize, Error>,
    ) -> Reply<'s, 'r, O> {
        if request.body.size() != 0 || request.headers.len() > MAX_HEADER_COUNT {
            return self.failure(ErrorCode::HostApiFailure, Some(400));
        }
        let attestation = match self.binding {
            Some(binding) => match binding.claim(request) {
                Ok(attestation) => Some(attestation),
                Err(failure) => return self.failure(nonzero(failure.code), None),
            },
            None => None,
        };
        let filtered: Vec<_> = request
            .headers
            .iter()
            .filter(|header| {
                !self.binding.is_some_and(|binding| {
                    header
                        .name
                        .eq_ignore_ascii_case(binding.token_header().as_bytes())
                })
            })
            .map(|header| Header {
                name: header.name,
                value: header.value,
            })
            .collect();
        let mapped = Request {
            headers: &filtered,
            ..*request
        };
        let mut reply = self.evaluate(&mapped, body_size, &mut read, attestation.as_ref());
        if attestation.is_some() {
            if let Some(binding) = self.binding {
                if let Err(failure) =
                    binding.complete(request, reply.status, reply.response_handle())
                {
                    // Dropping the unpublished reply revokes its pending lease.
                    drop(reply);
                    reply = self.failure(nonzero(failure.code), None);
                }
            }
        }
        reply
    }

    fn evaluate(
        &self,
        request: &Request<'_>,
        body_size: u64,
        read: &mut impl FnMut(&mut [u8]) -> Result<usize, Error>,
        attestation: Option<&Attestation>,
    ) -> Reply<'s, 'r, O> {
        let mut decision = OwnedDecision::new();
        let begun = if let Some(attestation) = attestation {
            self.runtime
                .transaction_begin_request_stream_with_trusted_provenance(
                    request,
                    None,
                    &attestation.view(),
                    &mut decision,
                )
        } else {
            self.runtime
                .transaction_begin_request_stream(request, None, &mut decision)
        };
        let mut transaction = match begun {
            Ok(transaction) => transaction,
            Err(failure) => return self.failure(nonzero(failure.code), None),
        };
        if !decision_action::is_disruptive(decision_action::from_decision(Some(&decision.view()))) {
            let no_body = self.runtime.configuration().request_body_mode() == BodyMode::None;
            if no_body && body_size != 0 {
                let _ = transaction.fail(ErrorClass::Connector);
                return self.failure(ErrorCode::UnsupportedPhase, None);
            }
            let mut remaining = body_size;
            let mut scratch = Zeroizing::new([0u8; BODY_CHUNK]);
            while remaining != 0 {
                let capacity =
                    usize::try_from(remaining.min(BODY_CHUNK as u64)).expect("bounded body chunk");
                let size = match read(&mut scratch[..capacity]) {
                    Ok(size) if size != 0 && size <= capacity => size,
                    result => {
                        let _ = transaction.fail(ErrorClass::Protocol);
                        let code = result
                            .err()
                            .map_or(ErrorCode::HostApiFailure, |failure| nonzero(failure.code));
                        return self.failure(
                            code,
                            Some(if code == ErrorCode::Timeout { 408 } else { 400 }),
                        );
                    }
                };
                if let Err(failure) = transaction.append_request_body_chunk(&scratch[..size]) {
                    return self.failure(nonzero(failure.code), None);
                }
                remaining -= size as u64;
            }
            if !no_body {
                if let Err(failure) = transaction.finish_request_body(&mut decision) {
                    return self.failure(nonzero(failure.code), None);
                }
            }
        }
        let mut reply = match Reply::from_decision(&decision.view(), self.terminal_marker) {
            Ok(reply) => reply,
            Err(failure) => {
                let _ = transaction.fail(ErrorClass::Connector);
                return self.failure(failure.code, None);
            }
        };
        if matches!(
            decision_action::from_decision(Some(&decision.view())),
            DecisionAction::Allow | DecisionAction::LogOnly
        ) {
            match self.registry.handoff(
                transaction,
                self.runtime.configuration().response_companion_ttl_ms(),
            ) {
                Ok(handle) => {
                    reply.pending = Some(PendingReply {
                        registry: self.registry,
                        handle,
                        published: false,
                    });
                    reply.terminal_marker = None;
                }
                Err(failure) => return self.failure(nonzero(failure.code), None),
            }
        } else if let Err(failure) = transaction.finalize_and_snapshot() {
            return self.failure(nonzero(failure.code), None);
        }
        reply
    }

    fn failure(&self, code: ErrorCode, status: Option<i32>) -> Reply<'s, 'r, O> {
        let status =
            status.unwrap_or_else(|| error_http_status(Some(self.runtime.configuration()), code));
        Reply {
            status: if http_status::is_valid(status) {
                status
            } else {
                500
            },
            decision_name: "runtime_error",
            error_code: code,
            redirect: None,
            pending: None,
            terminal_marker: self.terminal_marker,
        }
    }
}

struct PendingReply<'s, 'r, O: RuntimeOps> {
    registry: &'s CompanionRegistry<'r, O>,
    handle: ResponseHandle,
    published: bool,
}
impl<O: RuntimeOps> Drop for PendingReply<'_, '_, O> {
    fn drop(&mut self) {
        if !self.published {
            let _ = self.registry.revoke_handle(&self.handle);
        }
    }
}

/// Authorization result and one-time ownership of a pending companion reply.
/// Debug is deliberately absent. Dropping an unwritten reply revokes its handle.
pub struct Reply<'s, 'r, O: RuntimeOps> {
    status: i32,
    decision_name: &'static str,
    error_code: ErrorCode,
    redirect: Option<Zeroizing<String>>,
    pending: Option<PendingReply<'s, 'r, O>>,
    terminal_marker: Option<(&'static str, &'static str)>,
}

/// Bounded owned HTTP authorization bytes, wiped on drop. This contains no
/// native handle and may move to an I/O worker. Debug is deliberately absent.
/// Keep its matching [`WriteReceipt`] on the Runtime/registry owner until the
/// complete socket write has been acknowledged. Encoding proves no delivery.
pub struct EncodedReply(Zeroizing<String>);
impl EncodedReply {
    /// Borrow the complete response, including private capability fields.
    /// Never log these bytes; the I/O adapter must honor its absolute deadline.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

/// Owner-side lifetime of one prepared authorization reply. Native auto-traits
/// follow its actual registry; no Send/Sync is asserted. Drop revokes an
/// unclaimed unpublished handle. An already claimed observer retains ownership.
/// This object must outlive the corresponding complete transport write.
pub struct WriteReceipt<'s, 'r, O: RuntimeOps> {
    reply: Reply<'s, 'r, O>,
}
impl<O: RuntimeOps> WriteReceipt<'_, '_, O> {
    /// Record the I/O adapter's acknowledgement of a complete authorization
    /// response write, then release this guard on its registry owner thread.
    /// Never call this after a partial/failed/abandoned write. It does not
    /// establish delivery of an eventual upstream response to the end client.
    pub fn written(mut self) {
        if let Some(pending) = self.reply.pending.as_mut() {
            pending.published = true;
        }
    }
}

impl<'s, 'r, O: RuntimeOps> Reply<'s, 'r, O> {
    fn from_decision(
        decision: &Decision<'_>,
        marker: Option<(&'static str, &'static str)>,
    ) -> Result<Self, Error> {
        let action = decision_action::from_decision(Some(decision));
        let status = if matches!(action, DecisionAction::Allow | DecisionAction::LogOnly) {
            200
        } else if http_status::is_valid(decision.http_status) {
            decision.http_status
        } else if action == DecisionAction::Error {
            500
        } else {
            403
        };
        let redirect = if action == DecisionAction::Redirect {
            let target = decision
                .redirect_url
                .filter(|target| {
                    !target.is_empty()
                        && target.len() + 1 < REDIRECT_SIZE
                        && valid_value(target)
                        && !target.starts_with(' ')
                        && !target.ends_with(' ')
                })
                .ok_or_else(|| {
                    error(
                        ErrorCode::Internal,
                        "authorization redirect is invalid or too large",
                    )
                })?;
            Some(Zeroizing::new(target.to_owned()))
        } else {
            None
        };
        Ok(Self {
            status,
            decision_name: decision_action::name(action),
            error_code: ErrorCode::None,
            redirect,
            pending: None,
            terminal_marker: marker,
        })
    }
    /// Authorization-service HTTP status, not proof of the eventual host outcome.
    #[must_use]
    pub const fn status(&self) -> i32 {
        self.status
    }
    /// Bounded classification for diagnostics, without payload/capability data.
    #[must_use]
    pub const fn error_code(&self) -> ErrorCode {
        self.error_code
    }
    /// Static decision classification.
    #[must_use]
    pub const fn decision_name(&self) -> &'static str {
        self.decision_name
    }
    /// Borrow the private capability for the trusted adapter; never log it.
    #[must_use]
    pub fn response_handle(&self) -> Option<&str> {
        self.pending.as_ref().map(|pending| pending.handle.as_str())
    }

    /// Prepare bounded owned bytes and a separate owner-side write receipt.
    /// Only the bytes may be transferred to an I/O worker. Keep the receipt on
    /// the Runtime owner until the complete actual authorization socket write
    /// succeeds, then call [`WriteReceipt::written`]. Drop it on failure.
    /// Unclaimed handles remain revocable until that acknowledgement; claimed
    /// observers still own their native transaction through release/TTL.
    ///
    /// # Errors
    /// Response encoding or its fixed size bound failed. The consumed reply
    /// then drops and revokes its unpublished pending handle.
    pub fn prepare(self) -> Result<(WriteReceipt<'s, 'r, O>, EncodedReply), Error> {
        let bytes = self.encode()?;
        Ok((WriteReceipt { reply: self }, EncodedReply(bytes)))
    }

    /// Serialize and write one complete bounded authorization response. The
    /// writer must honor an absolute deadline and return success only after all
    /// bytes are written. A failure/drop revokes an unclaimed pending handle;
    /// a claimed observer remains its sole owner until release/TTL.
    ///
    /// # Errors
    /// Bounded response encoding or the supplied transport writer failed.
    pub fn write_with(self, write: impl FnOnce(&[u8]) -> Result<(), Error>) -> Result<(), Error> {
        let (receipt, bytes) = self.prepare()?;
        write(bytes.as_bytes())?;
        receipt.written();
        Ok(())
    }

    fn encode(&self) -> Result<Zeroizing<String>, Error> {
        let body = if self.status >= 400 {
            "request denied\n"
        } else {
            "request allowed\n"
        };
        let mut bytes = Zeroizing::new(String::with_capacity(RESPONSE_SIZE));
        write!(&mut *bytes, "HTTP/1.1 {} {}\r\ncontent-type: text/plain\r\ncontent-length: {}\r\nconnection: close\r\nx-msconnector-decision: {}\r\n",
            self.status, http_status::reason_phrase(self.status), body.len(), self.decision_name)
            .map_err(|_| error(ErrorCode::Internal, "authorization response encoding failed"))?;
        if let Some(handle) = self.response_handle() {
            write!(&mut *bytes, "x-msconnector-response-handle: {handle}\r\n").map_err(|_| {
                error(
                    ErrorCode::Internal,
                    "authorization capability encoding failed",
                )
            })?;
        }
        if let Some(target) = self.redirect.as_ref() {
            write!(&mut *bytes, "location: {}\r\n", target.as_str()).map_err(|_| {
                error(
                    ErrorCode::Internal,
                    "authorization redirect encoding failed",
                )
            })?;
        }
        if let Some((name, value)) = self.terminal_marker {
            write!(&mut *bytes, "{name}: {value}\r\n")
                .map_err(|_| error(ErrorCode::Internal, "authorization marker encoding failed"))?;
        }
        write!(&mut *bytes, "\r\n{body}")
            .map_err(|_| error(ErrorCode::Internal, "authorization body encoding failed"))?;
        if bytes.len() >= RESPONSE_SIZE {
            return Err(error(
                ErrorCode::Internal,
                "authorization reply exceeds its bounded buffer",
            ));
        }
        Ok(bytes)
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 256
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte))
}
fn valid_value(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte >= 32 && byte != 127)
}
fn nonzero(code: ErrorCode) -> ErrorCode {
    if code == ErrorCode::None {
        ErrorCode::Internal
    } else {
        code
    }
}
fn error(code: ErrorCode, message: &str) -> Error {
    Error::with(code, message, SOURCE)
}
