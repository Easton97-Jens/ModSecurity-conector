// SPDX-License-Identifier: Apache-2.0
//! One Envoy stream mapped to one Core native transaction.

use envoy_types::pb::envoy::{
    config::core::v3::{HeaderMap, HeaderValue, HeaderValueOption},
    service::ext_proc::v3::{
        processing_request, processing_response, HttpHeaders, ProcessingRequest,
    },
};
use modsecurity_connector_native_engine::{LoadedEngine, NativeOps};
use modsecurity_core::{
    decision::{self, OwnedDecision},
    error::{Error, ErrorCode},
    modsecurity_engine::Transaction,
    request::{Bytes, Request},
    response::Response,
};
use tonic::Status;

use super::metadata;
use crate::{
    decision::ModSecurityInspector, protocol_reply, request_head, set_transaction_id, Reply,
    RequestInspector, StreamState,
};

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

pub(super) struct Stream<'a> {
    engine: &'a LoadedEngine,
    transaction: Transaction<'a, NativeOps>,
    protocol: StreamState,
    stage: Stage,
    id: Option<String>,
    http_version: String,
    observability: Option<bool>,
}

impl<'a> Stream<'a> {
    pub(super) fn new(engine: &'a LoadedEngine) -> Self {
        Self {
            engine,
            transaction: Transaction::default(),
            protocol: StreamState::default(),
            stage: Stage::RequestHeaders,
            id: None,
            http_version: String::new(),
            observability: None,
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
        let mut append_rejected = false;
        let outcome = match event {
            Event::RequestHeaders(headers) if self.stage == Stage::RequestHeaders => {
                self.start_request(message, headers)?
            }
            Event::RequestBody(body) if self.stage == Stage::RequestBody => {
                self.body_chunk(false, &body.body, body.end_of_stream, &mut append_rejected)?
            }
            Event::RequestTrailers(_) if self.stage == Stage::RequestBody => {
                self.finish_body(false)?
            }
            Event::ResponseHeaders(headers) if self.stage == Stage::ResponseHeaders => {
                self.start_response(headers)?
            }
            Event::ResponseBody(body) if self.stage == Stage::ResponseBody => {
                self.body_chunk(true, &body.body, body.end_of_stream, &mut append_rejected)?
            }
            Event::ResponseTrailers(_) if self.stage == Stage::ResponseBody => {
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
            if append_rejected {
                return Err(Status::failed_precondition(
                    "native response body append was rejected after response headers",
                ));
            }
            logging?;
            // Legacy phase-4 mode `off` still evaluates and logs the rule.
            // A response already allowed through Envoy cannot be rewritten here.
            log::info!("engvoyext_proc: phase 4 intervention after response headers");
        } else if self.stage == Stage::Complete {
            self.log_and_cleanup()?;
        }
        let id = (phase_before == Stage::RequestHeaders)
            .then_some(self.id.as_deref())
            .flatten();
        Ok(StreamReply {
            reply: protocol_reply(&mut self.protocol, message, id),
            complete: self.stage == Stage::Complete,
        })
    }

    pub(super) fn eof(&self) -> Result<(), Status> {
        if self.transaction.has_native() {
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
        let native_headers = metadata::ordinary_headers(map, Some(head.hostname))?;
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
        self.id = ModSecurityInspector::new().transaction_id(map);
        let mut error = Error::new(ErrorCode::None);
        let mut decision = OwnedDecision::new();
        if !self.transaction.init(
            Some(self.engine.engine()),
            self.id.as_deref(),
            Some(&mut error),
        ) || !self.transaction.process_connection(
            Some(&request),
            Some(&mut decision),
            Some(&mut error),
        ) {
            return Err(engine_error(&error));
        }
        if decision::is_disruptive(Some(&decision.view())) {
            return Ok(decision);
        }
        if !self.transaction.process_request_headers(
            Some(&request),
            Some(&mut decision),
            Some(&mut error),
        ) {
            return Err(engine_error(&error));
        }
        self.stage = Stage::RequestBody;
        if headers.end_of_stream && !decision::is_disruptive(Some(&decision.view())) {
            self.finish_body(false)
        } else {
            Ok(decision)
        }
    }

    fn start_response(&mut self, headers: &HttpHeaders) -> Result<OwnedDecision, Status> {
        let map = header_map(headers)?;
        let native_headers = metadata::ordinary_headers(map, None)?;
        let response = Response {
            status: metadata::response_status(map)?,
            http_version: Some(self.http_version.as_bytes()),
            headers: &native_headers,
            body: Bytes::EMPTY,
        };
        let mut decision = OwnedDecision::new();
        let mut error = Error::new(ErrorCode::None);
        if !self.transaction.process_response_headers(
            Some(&response),
            Some(&mut decision),
            Some(&mut error),
        ) {
            return Err(engine_error(&error));
        }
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
        rejected: &mut bool,
    ) -> Result<OwnedDecision, Status> {
        let mut error = Error::new(ErrorCode::None);
        let accepted = if response {
            self.transaction
                .append_response_body(bytes, Some(&mut error))
        } else {
            self.transaction
                .append_request_body(bytes, Some(&mut error))
        };
        if !accepted {
            return Err(engine_error(&error));
        }
        *rejected = self
            .transaction
            .engine_and_native()
            .is_some_and(|(_, native)| native.has_pending_append_decision());
        if eos || *rejected {
            self.finish_body(response)
        } else {
            Ok(OwnedDecision::new())
        }
    }

    fn finish_body(&mut self, response: bool) -> Result<OwnedDecision, Status> {
        let mut decision = OwnedDecision::new();
        let mut error = Error::new(ErrorCode::None);
        let completed = if response {
            self.transaction
                .finish_response_body(Some(&mut decision), Some(&mut error))
        } else {
            self.transaction
                .finish_request_body(Some(&mut decision), Some(&mut error))
        };
        if !completed {
            return Err(engine_error(&error));
        }
        self.stage = if response {
            Stage::Complete
        } else {
            Stage::ResponseHeaders
        };
        Ok(decision)
    }

    fn log_and_cleanup(&mut self) -> Result<(), Status> {
        let mut error = Error::new(ErrorCode::None);
        let logged = self.transaction.process_logging(Some(&mut error));
        self.transaction.cleanup();
        if logged {
            Ok(())
        } else {
            Err(engine_error(&error))
        }
    }

    fn intervention_reply(&self, decision: &decision::Decision<'_>) -> Reply {
        let id = self.id.as_deref();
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

impl Drop for Stream<'_> {
    fn drop(&mut self) {
        self.transaction.cleanup();
    }
}

fn header_map(headers: &HttpHeaders) -> Result<&HeaderMap, Status> {
    headers
        .headers
        .as_ref()
        .ok_or_else(|| Status::invalid_argument("missing Envoy header map"))
}

fn engine_error(error: &Error) -> Status {
    log::warn!(
        "engvoyext_proc: native operation failed ({:?}): {}",
        error.code,
        error.message.as_deref().unwrap_or("no error text")
    );
    Status::internal("ModSecurity transaction processing failed")
}
