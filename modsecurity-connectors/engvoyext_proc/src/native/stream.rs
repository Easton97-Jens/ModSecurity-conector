// SPDX-License-Identifier: Apache-2.0
//! One Envoy stream mapped to one Core native transaction.

use envoy_types::pb::envoy::{
    config::core::v3::{HeaderMap, HeaderValue, HeaderValueOption},
    service::ext_proc::v3::{
        processing_request, processing_response, HttpHeaders, ProcessingRequest,
    },
};
use modsecurity_connector_native_engine::NativeOps;
use modsecurity_core::{
    decision::{self, OwnedDecision},
    error::{Error, ErrorCode},
    options::Phase4Mode,
    request::{Bytes, Request},
    response::Response,
    runtime::connector_runtime::{CompanionRegistry, CompanionSession, ResponseHandle},
    transaction_contract::ErrorClass,
};
use tonic::Status;
use zeroize::Zeroizing;

use super::{metadata, runtime::Backend, transaction::Transaction};
use crate::{protocol_reply, request_head, set_transaction_id, Reply, StreamState};

pub(crate) struct StreamReply {
    pub(crate) reply: Reply,
    pub(crate) complete: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    RequestHeaders,
    RequestBody,
    ResponseHeaders,
    ResponseBody,
    ObservedTerminal,
    Complete,
}

/// Transport state only. The Core registry owns the original native transaction
/// between handoff and claim; this value contains no native handle or policy.
pub(super) struct PendingStream {
    canonical_id: Zeroizing<String>,
    protocol: StreamState,
    id: Option<Zeroizing<String>>,
    http_version: String,
    observability: Option<bool>,
}

impl PendingStream {
    pub(super) fn canonical_id(&self) -> &str {
        self.canonical_id.as_str()
    }
}

pub(super) struct Stream<'a, 's> {
    engine: &'a Backend,
    transaction: Option<Transaction<'s, 'a>>,
    protocol: StreamState,
    stage: Stage,
    id: Option<Zeroizing<String>>,
    http_version: String,
    observability: Option<bool>,
}

impl<'a, 's> Stream<'a, 's> {
    pub(super) fn new(engine: &'a Backend) -> Self {
        Self {
            engine,
            transaction: None,
            protocol: StreamState::default(),
            stage: Stage::RequestHeaders,
            id: None,
            http_version: String::new(),
            observability: None,
        }
    }

    pub(super) fn handoff(
        &mut self,
        registry: &CompanionRegistry<'a, NativeOps>,
        ttl_ms: u64,
    ) -> Result<(ResponseHandle, PendingStream), Status> {
        if self.stage != Stage::ResponseHeaders
            || !matches!(self.transaction.as_ref(), Some(Transaction::Direct(_)))
        {
            return Err(Status::failed_precondition(
                "Envoy response handoff requires the completed original request",
            ));
        }
        let transaction = self
            .transaction
            .take()
            .ok_or_else(|| Status::failed_precondition("missing original Envoy transaction"))?
            .into_direct()
            .map_err(|error| engine_error(&error))?;
        let canonical_id = Zeroizing::new(transaction.snapshot().contract.canonical_transaction_id);
        let handle = registry
            .handoff(transaction, ttl_ms)
            .map_err(|error| engine_error(&error))?;
        self.stage = Stage::Complete;
        Ok((
            handle,
            PendingStream {
                canonical_id,
                protocol: std::mem::take(&mut self.protocol),
                id: self.id.take(),
                http_version: std::mem::take(&mut self.http_version),
                observability: self.observability.take(),
            },
        ))
    }

    pub(super) fn from_observer(
        engine: &'a Backend,
        session: CompanionSession<'s, 'a, NativeOps>,
        pending: PendingStream,
    ) -> Self {
        Self {
            engine,
            transaction: Some(Transaction::Observer(session)),
            protocol: pending.protocol,
            stage: Stage::ResponseHeaders,
            id: pending.id,
            http_version: pending.http_version,
            observability: pending.observability,
        }
    }

    pub(super) fn handle(&mut self, message: &ProcessingRequest) -> Result<StreamReply, Status> {
        use processing_request::Request as Event;

        let Some(event) = &message.request else {
            return Ok(StreamReply {
                reply: protocol_reply(&mut self.protocol, message, None),
                complete: false,
            });
        };
        if *self.observability.get_or_insert(message.observability_mode)
            != message.observability_mode
        {
            return Err(Status::invalid_argument(
                "Envoy observability mode changed during the stream",
            ));
        }
        if self.stage == Stage::ObservedTerminal {
            return Ok(StreamReply {
                reply: Reply::Silent,
                complete: false,
            });
        }
        let phase_before = self.stage;
        let outcome = match event {
            Event::RequestHeaders(headers) if self.stage == Stage::RequestHeaders => {
                self.start_request(message, headers)?
            }
            Event::RequestBody(body) if self.stage == Stage::RequestBody => {
                self.body_chunk(false, &body.body, body.end_of_stream)?
            }
            Event::RequestTrailers(_) if self.stage == Stage::RequestBody => {
                self.finish_body(false)?
            }
            Event::ResponseHeaders(headers) if self.stage == Stage::ResponseHeaders => {
                self.start_response(headers)?
            }
            Event::ResponseBody(body) if self.stage == Stage::ResponseBody => {
                self.body_chunk(true, &body.body, body.end_of_stream)?
            }
            Event::ResponseTrailers(_) if self.stage == Stage::ResponseBody => {
                self.mark_response_commit(false)?;
                self.finish_body(true)?
            }
            _ => {
                return Err(Status::failed_precondition(
                    "Envoy event does not match the active ModSecurity phase",
                ))
            }
        };
        let view = outcome.view();
        if decision::is_disruptive(Some(&view)) {
            let logging = self.log_and_cleanup();
            if message.observability_mode {
                logging?;
                self.stage = Stage::ObservedTerminal;
                return Ok(StreamReply {
                    reply: Reply::Silent,
                    complete: false,
                });
            }
            if phase_before != Stage::ResponseBody {
                // A failed audit call must not discard an enforceable deny.
                // log_and_cleanup already reported the logging error.
                self.stage = Stage::Complete;
                return Ok(StreamReply {
                    reply: self.intervention_reply(&view),
                    complete: true,
                });
            }
            if self.engine.runtime.configuration().phase4_mode() == Phase4Mode::Strict {
                // This stops the gRPC stream. Actual downstream HTTP reset is
                // a separate host observation, never asserted by this reply.
                logging?;
                return Err(Status::aborted("late native rule requires stream stop"));
            }
            logging?;
            // Legacy phase-4 mode `off` still evaluates and logs the rule.
            // A response already allowed through Envoy cannot be rewritten here.
            log::info!("engvoyext_proc: phase 4 intervention after response headers");
        } else if self.stage == Stage::Complete {
            self.log_and_cleanup()?;
        }
        let id = (phase_before == Stage::RequestHeaders)
            .then_some(self.id.as_ref().map(|value| value.as_str()))
            .flatten();
        Ok(StreamReply {
            reply: protocol_reply(&mut self.protocol, message, id),
            complete: self.stage == Stage::Complete,
        })
    }

    pub(super) fn eof(&mut self) -> Result<(), Status> {
        if self.transaction.is_some() {
            self.fail(ErrorClass::Protocol);
            return Err(Status::failed_precondition(
                "Envoy ended the stream before the native transaction completed",
            ));
        }
        Ok(())
    }

    fn start_request(
        &mut self,
        message: &ProcessingRequest,
        headers: &HttpHeaders,
    ) -> Result<OwnedDecision, Status> {
        let map = header_map(headers)?;
        let head = request_head::decode(map).map_err(Status::invalid_argument)?;
        let transport = metadata::transport(message)?;
        let native_headers = metadata::ordinary_headers_with_limits(
            map,
            Some(head.hostname),
            &self.engine.runtime.configuration().limits(),
        )?;
        let request = Request {
            method: Some(head.method),
            uri: Some(head.target.as_bytes()),
            http_version: Some(transport.protocol.as_bytes()),
            hostname: Some(head.hostname.as_bytes()),
            client: transport.client,
            server: transport.server,
            headers: &native_headers,
            body: Bytes::EMPTY,
        };
        self.http_version = transport.protocol.to_owned();
        let mut decision = OwnedDecision::new();
        let transaction = if let Some(run_id) = &self.engine.run_id {
            self.engine
                .runtime
                .transaction_begin_request_stream_with_trusted_run_id(
                    &request,
                    None,
                    run_id,
                    &mut decision,
                )
        } else {
            self.engine
                .runtime
                .transaction_begin_request_stream(&request, None, &mut decision)
        }
        .map_err(|error| engine_error(&error))?;
        self.id = Some(Zeroizing::new(transaction.transaction_id().to_owned()));
        self.transaction = Some(Transaction::Direct(transaction));
        self.stage = Stage::RequestBody;
        if headers.end_of_stream && !decision::is_disruptive(Some(&decision.view())) {
            self.finish_body(false)
        } else {
            Ok(decision)
        }
    }

    fn start_response(&mut self, headers: &HttpHeaders) -> Result<OwnedDecision, Status> {
        let map = header_map(headers)?;
        let native_headers = metadata::ordinary_headers_with_limits(
            map,
            None,
            &self.engine.runtime.configuration().limits(),
        )?;
        let response = Response {
            status: metadata::response_status(map)?,
            http_version: Some(self.http_version.as_bytes()),
            headers: &native_headers,
            body: Bytes::EMPTY,
        };
        let mut decision = OwnedDecision::new();
        self.transaction
            .as_mut()
            .ok_or_else(|| {
                Status::failed_precondition("native request transaction has not started")
            })?
            .process_response_headers(&response, &mut decision)
            .map_err(|error| engine_error(&error))?;
        self.stage = Stage::ResponseBody;
        if headers.end_of_stream && !decision::is_disruptive(Some(&decision.view())) {
            self.finish_body(true)
        } else {
            Ok(decision)
        }
    }

    fn body_chunk(
        &mut self,
        response: bool,
        bytes: &[u8],
        eos: bool,
    ) -> Result<OwnedDecision, Status> {
        if response {
            self.mark_response_commit(!bytes.is_empty())?;
            self.transaction()?.append_response_body_chunk(bytes)
        } else {
            self.transaction()?.append_request_body_chunk(bytes)
        }
        .map_err(|error| engine_error(&error))?;
        // The canonical Common bridge completes the body decision at EOS.
        // A pending native append intervention must not invent an earlier EOS.
        if eos {
            self.finish_body(response)
        } else {
            Ok(OwnedDecision::new())
        }
    }

    fn finish_body(&mut self, response: bool) -> Result<OwnedDecision, Status> {
        let mut decision = OwnedDecision::new();
        if response {
            self.transaction()?.finish_response_body(&mut decision)
        } else {
            self.transaction()?.finish_request_body(&mut decision)
        }
        .map_err(|error| engine_error(&error))?;
        if response && decision.view().body_limit != 0 {
            self.fail(ErrorClass::BodyLimit);
            return Err(Status::failed_precondition(
                "native response body Reject cannot continue after response headers",
            ));
        }
        self.stage = if response {
            Stage::Complete
        } else {
            Stage::ResponseHeaders
        };
        Ok(decision)
    }

    fn log_and_cleanup(&mut self) -> Result<(), Status> {
        if let Some(transaction) = self.transaction.take() {
            transaction.finish().map_err(|error| engine_error(&error))?;
        }
        Ok(())
    }

    fn transaction(&mut self) -> Result<&mut Transaction<'s, 'a>, Status> {
        self.transaction.as_mut().ok_or_else(|| {
            Status::failed_precondition("native request transaction has not started")
        })
    }

    fn mark_response_commit(&mut self, body_started: bool) -> Result<(), Status> {
        let transaction = self.transaction()?;
        let started = body_started
            || transaction
                .snapshot()
                .map_err(|error| engine_error(&error))?
                .response_body_started;
        transaction
            .set_response_commit_state(true, started)
            .map_err(|error| engine_error(&error))
    }

    pub(super) fn timed_out(&mut self) {
        if let Some(transaction) = self.transaction.as_mut() {
            let _ = transaction.timeout();
        }
    }

    pub(super) fn fail(&mut self, cause: ErrorClass) {
        if let Some(transaction) = self.transaction.as_mut() {
            if transaction
                .snapshot()
                .is_ok_and(|snapshot| snapshot.contract.error_class == ErrorClass::None)
            {
                let _ = transaction.fail(cause);
            }
        }
    }

    fn intervention_reply(&self, decision: &decision::Decision<'_>) -> Reply {
        let id = self.id.as_ref().map(|value| value.as_str());
        let mut response = if let Some(url) = decision.redirect_url.filter(|url| {
            !url.is_empty()
                && url.len() <= 2048
                && !url.chars().any(|c| c.is_control() || c.is_whitespace())
        }) {
            let mut response = crate::immediate_response(403, id);
            if let Some(processing_response::Response::ImmediateResponse(immediate)) =
                &mut response.response
            {
                if let Some(status) = &mut immediate.status {
                    status.code = decision.http_status;
                }
                immediate.body.clear();
                if let Some(headers) = &mut immediate.headers {
                    let mut header = HeaderValue::default();
                    header.key = "location".to_owned();
                    header.raw_value = url.as_bytes().to_vec();
                    let mut option = HeaderValueOption::default();
                    option.header = Some(header);
                    headers.set_headers = vec![option];
                }
            }
            response
        } else {
            crate::immediate_response(
                if decision.redirect_url.is_some() {
                    403
                } else {
                    decision.http_status
                },
                id,
            )
        };
        set_transaction_id(&mut response, id);
        Reply::send(response)
    }
}

impl Drop for Stream<'_, '_> {
    fn drop(&mut self) {
        self.fail(ErrorClass::Connector);
    }
}

fn header_map(headers: &HttpHeaders) -> Result<&HeaderMap, Status> {
    headers
        .headers
        .as_ref()
        .ok_or_else(|| Status::invalid_argument("missing Envoy header map"))
}

fn engine_error(error: &Error) -> Status {
    log::warn!("engvoyext_proc: native operation failed ({:?})", error.code);
    match error.code {
        ErrorCode::HeaderTooLarge | ErrorCode::BodyTooLarge | ErrorCode::EventTooLarge => {
            Status::resource_exhausted("ModSecurity transaction resource limit")
        }
        _ => Status::internal("ModSecurity transaction processing failed"),
    }
}
