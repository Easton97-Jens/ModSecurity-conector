// SPDX-License-Identifier: Apache-2.0
//! Cooperative body input; all native work remains on the Runtime owner.

use super::{error, nonzero, PendingReply, Reply, Service, BODY_CHUNK};
use crate::body_policy::BodyMode;
use crate::decision::OwnedDecision;
use crate::decision_action::{self, DecisionAction};
use crate::error::{Error, ErrorCode};
use crate::headers::Header;
use crate::limits::MAX_HEADER_COUNT;
use crate::request::Request;
use crate::runtime::connector_runtime::{RuntimeOps, RuntimeTransaction};
use crate::transaction_contract::ErrorClass;

/// One owner-thread authorization, paused between borrowed body chunks.
/// The immutable original request head must outlive this session. Its private
/// selector is retained only for completion; native P1 sees the stripped head.
/// No body buffer or I/O operation is owned here. Runtime/native auto-traits
/// remain authoritative, and no Send/Sync implementation is added.
///
/// Call [`Self::finish`] after the declared entity, or [`Self::abort`] after a
/// transport failure. Dropping the session cleans its native transaction and
/// revokes any unpublished reply; it does not attest a nonexistent HTTP reply.
#[must_use = "finish, abort or drop the authorization on its Runtime owner"]
pub struct Authorization<'q, 's, 'r, O: RuntimeOps> {
    service: Service<'s, 'r, O>,
    request: Request<'q>,
    transaction: Option<RuntimeTransaction<'r, O>>,
    decision: OwnedDecision,
    remaining: u64,
    reply: Option<Reply<'s, 'r, O>>,
    attested: bool,
}

impl<'s, 'r, O: RuntimeOps> Service<'s, 'r, O> {
    /// Claim private provenance and start the native request without reading a
    /// body. P1 denial/failure is immediately ready for [`Authorization::finish`].
    /// In body mode none, Runtime may also finish P2 during request start.
    /// Otherwise, supply 1..=16 KiB chunks up to the exact declared length.
    /// Retain the immutable original head while interleaving other owner work;
    /// metadata is borrowed unchanged, without another allocation or limit.
    pub fn begin<'q>(&self, request: &Request<'q>, body_size: u64) -> Authorization<'q, 's, 'r, O> {
        let mut authorization = Authorization {
            service: Self {
                runtime: self.runtime,
                registry: self.registry,
                binding: self.binding,
                terminal_marker: self.terminal_marker,
            },
            request: *request,
            transaction: None,
            decision: OwnedDecision::new(),
            remaining: body_size,
            reply: None,
            attested: false,
        };
        if request.body.size() != 0 || request.headers.len() > MAX_HEADER_COUNT {
            authorization.set_reply(self.failure(ErrorCode::HostApiFailure, Some(400)));
            return authorization;
        }
        let attestation = match self.binding {
            Some(binding) => match binding.claim(request) {
                Ok(attestation) => {
                    authorization.attested = true;
                    Some(attestation)
                }
                Err(failure) => {
                    authorization.set_reply(self.failure(nonzero(failure.code), None));
                    return authorization;
                }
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
        let begun = if let Some(attestation) = attestation {
            self.runtime
                .transaction_begin_request_stream_with_trusted_provenance(
                    &mapped,
                    None,
                    &attestation.view(),
                    &mut authorization.decision,
                )
        } else {
            self.runtime.transaction_begin_request_stream(
                &mapped,
                None,
                &mut authorization.decision,
            )
        };
        let mut transaction = match begun {
            Ok(transaction) => transaction,
            Err(failure) => {
                authorization.set_reply(self.failure(nonzero(failure.code), None));
                return authorization;
            }
        };
        if decision_action::is_disruptive(decision_action::from_decision(Some(
            &authorization.decision.view(),
        ))) {
            let reply = self.reply_from_transaction(transaction, &authorization.decision);
            authorization.set_reply(reply);
        } else if body_size != 0
            && self.runtime.configuration().request_body_mode() == BodyMode::None
        {
            let _ = transaction.fail(ErrorClass::Connector);
            drop(transaction);
            authorization.set_reply(self.failure(ErrorCode::UnsupportedPhase, None));
        } else {
            authorization.transaction = Some(transaction);
        }
        authorization
    }

    fn reply_from_transaction(
        &self,
        mut transaction: RuntimeTransaction<'r, O>,
        decision: &OwnedDecision,
    ) -> Reply<'s, 'r, O> {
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
}

impl<'s, 'r, O: RuntimeOps> Authorization<'_, 's, 'r, O> {
    /// Remaining declared bytes; zero also means a P1/failure reply is ready.
    /// Once zero, call finish without waiting for more network input.
    #[must_use]
    pub const fn remaining(&self) -> u64 {
        self.remaining
    }

    /// Inspect one borrowed chunk synchronously on the native owner, then
    /// return control to the adapter. No chunk is retained by this session.
    ///
    /// # Errors
    /// Empty, oversized or excess input, native failure, or an already terminal
    /// session. A first input/native failure immediately cleans native state
    /// and is retained for finish; later appends cannot change that result.
    pub fn append(&mut self, chunk: &[u8]) -> Result<(), Error> {
        if self.reply.is_some() {
            return Err(error(
                ErrorCode::Internal,
                "authorization is already terminal",
            ));
        }
        if chunk.is_empty() || chunk.len() > BODY_CHUNK || chunk.len() as u64 > self.remaining {
            let failure = error(
                ErrorCode::HostApiFailure,
                "authorization body chunk exceeds the declared input",
            );
            self.fail_input(failure.code);
            return Err(failure);
        }
        let transaction = self
            .transaction
            .as_mut()
            .expect("active authorization transaction");
        if let Err(failure) = transaction.append_request_body_chunk(chunk) {
            self.set_reply(self.service.failure(nonzero(failure.code), None));
            return Err(failure);
        }
        self.remaining -= chunk.len() as u64;
        Ok(())
    }

    /// Stop an unfinished body after an I/O failure. Timeout maps to408 and
    /// other read failures to400, as in the synchronous adapter. A previously
    /// terminal decision is retained. Completes only the original binding.
    #[must_use]
    pub fn abort(mut self, failure: Error) -> Reply<'s, 'r, O> {
        if self.reply.is_none() {
            self.fail_input(nonzero(failure.code));
        }
        self.finish()
    }

    /// Require the declared entity, evaluate P2 once, complete the original
    /// private binding and return its reply/lease. Premature finish fails400;
    /// consuming the session prevents a second finish or metadata substitution.
    #[must_use]
    pub fn finish(mut self) -> Reply<'s, 'r, O> {
        if self.reply.is_none() && self.remaining != 0 {
            self.fail_input(ErrorCode::HostApiFailure);
        }
        let mut reply = if let Some(reply) = self.reply.take() {
            reply
        } else {
            let mut transaction = self
                .transaction
                .take()
                .expect("active authorization transaction");
            if self.service.runtime.configuration().request_body_mode() != BodyMode::None {
                if let Err(failure) = transaction.finish_request_body(&mut self.decision) {
                    self.set_reply(self.service.failure(nonzero(failure.code), None));
                }
            }
            if let Some(reply) = self.reply.take() {
                drop(transaction);
                reply
            } else {
                self.service
                    .reply_from_transaction(transaction, &self.decision)
            }
        };
        if self.attested {
            if let Some(binding) = self.service.binding {
                if let Err(failure) =
                    binding.complete(&self.request, reply.status, reply.response_handle())
                {
                    drop(reply);
                    reply = self.service.failure(nonzero(failure.code), None);
                }
            }
        }
        reply
    }

    fn fail_input(&mut self, code: ErrorCode) {
        if let Some(transaction) = self.transaction.as_mut() {
            let _ = transaction.fail(ErrorClass::Protocol);
        }
        self.set_reply(self.service.failure(
            code,
            Some(if code == ErrorCode::Timeout { 408 } else { 400 }),
        ));
    }

    fn set_reply(&mut self, reply: Reply<'s, 'r, O>) {
        self.transaction = None;
        self.remaining = 0;
        self.reply = Some(reply);
    }
}
