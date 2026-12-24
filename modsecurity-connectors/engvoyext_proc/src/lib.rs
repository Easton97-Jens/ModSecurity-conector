// SPDX-License-Identifier: Apache-2.0
//! # engvoyext_proc
//!
//! Native Envoy gRPC application and compatibility protocol helpers.
//!
//! The production entry points share bounded startup, the native Runtime owner
//! and graceful shutdown. Direct ext_proc drives P1-P4; canonical composite
//! ext_authz transfers the original P1/P2 transaction through Core
//! CompanionRegistry to the response-only P3/P4 observer. SDK calls use the
//! native-engine bridge and modsecurity-rs.
//!
//! Wire types come from envoy-types, generated from the official Envoy protos.
//! The RequestInspector compatibility seam supplies deterministic protocol
//! helpers for tests and embedding. Its transaction metadata uses the shared
//! core ID resolver and the msconnector namespace.
//!
//! Protocol rules this module follows (envoy-types 0.8 doc comments and the
//! Envoy filter implementation):
//! - header values arrive in `HeaderValue.raw_value`; `value` is only a
//!   fallback for senders that use the string field;
//! - with `observability_mode` set, the server must not answer;
//! - in `FULL_DUPLEX_STREAMED` body mode Envoy drops each body chunk after
//!   sending it and expects it back as a `StreamedBodyResponse`; the body
//!   mode is announced in `protocol_config` on the first message of the
//!   stream, which [`StreamState`] records;
//! - an answer without a response case is spurious for Envoy (a local 500 by
//!   default), so messages that need no answer get none, and messages this
//!   server cannot interpret end the stream with an explicit error.
//!
//! The generated Envoy messages are `#[non_exhaustive]`, so every message in
//! this module is built through `Default::default()` plus field assignment.

#![deny(clippy::all)]
#![warn(missing_docs)]
#![forbid(unsafe_code)]

use envoy_types::pb::envoy::config::core::v3::{HeaderMap, HeaderValue};
use envoy_types::pb::envoy::service::ext_proc::v3::{
    processing_request, processing_response, BodyResponse, CommonResponse, HeadersResponse,
    HttpBody, ProcessingRequest, ProcessingResponse, TrailersResponse,
};

#[cfg(feature = "native-engine")]
pub mod application;
#[cfg(feature = "native-engine")]
pub mod authz;
pub mod decision;
#[cfg(feature = "native-engine")]
mod http_authz;
#[cfg(feature = "native-engine")]
pub mod native;
pub mod request_head;
pub mod server;
#[cfg(feature = "native-engine")]
mod worker_pool;

/// `BodySendMode::FULL_DUPLEX_STREAMED` from the ext_proc filter config
/// (`envoy.extensions.filters.http.ext_proc.v3.ProcessingMode`).
pub const BODY_SEND_MODE_FULL_DUPLEX_STREAMED: i32 = 4;

/// Outcome of inspecting one phase of a transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Let the data plane continue processing.
    Continue,
    /// Interrupt with a locally generated response. The connector normalizes
    /// the status with the Common block-status table before sending it
    /// (`0` becomes 403; invalid or not-allowed codes become 500).
    Block {
        /// The status the inspector requested.
        status: i32,
    },
}

/// Per-request inspection seam.
///
/// The engine-backed implementation (libmodsecurity transaction driving the
/// phases) plugs in here; tests use deterministic doubles. Implementations
/// must be `Send + Sync` because one service instance serves concurrent
/// streams.
pub trait RequestInspector: Send + Sync {
    /// Inspect the request headers phase.
    fn inspect_request_headers(&self, headers: &HeaderMap) -> Outcome;
    /// Resolve the transaction id for this request, when a source exists.
    fn transaction_id(&self, headers: &HeaderMap) -> Option<String>;
}

/// Per-stream protocol state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StreamState {
    /// Request body send mode announced in `protocol_config`.
    pub request_body_mode: i32,
    /// Response body send mode announced in `protocol_config`.
    pub response_body_mode: i32,
}

impl StreamState {
    /// Record the `protocol_config` that Envoy sends on the first message of
    /// a stream. Later messages do not carry it.
    pub fn observe(&mut self, request: &ProcessingRequest) {
        if let Some(config) = &request.protocol_config {
            self.request_body_mode = config.request_body_mode;
            self.response_body_mode = config.response_body_mode;
        }
    }
}

/// What the server does with one inbound message.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    /// Send this response.
    Send(Box<ProcessingResponse>),
    /// Send nothing (observability mode, flow-control-only messages).
    Silent,
    /// End the stream with an explicit error; the text names the reason.
    Reject(&'static str),
}

impl Reply {
    fn send(response: ProcessingResponse) -> Self {
        Self::Send(Box::new(response))
    }
}

/// Protocol-correct reply for one inbound [`ProcessingRequest`].
///
/// Pure function of the request, the per-stream state and the inspector, so
/// it is unit-testable without a gRPC runtime. The caller must pass the same
/// [`StreamState`] for every message of a stream.
#[must_use]
pub fn handle_processing_request(
    inspector: &dyn RequestInspector,
    state: &mut StreamState,
    request: &ProcessingRequest,
) -> Reply {
    let Some(processing_request::Request::RequestHeaders(headers)) = &request.request else {
        return protocol_reply(state, request, None);
    };
    let empty_headers = HeaderMap::default();
    let header_map = headers.headers.as_ref().unwrap_or(&empty_headers);
    let transaction_id = (!request.observability_mode)
        .then(|| inspector.transaction_id(header_map))
        .flatten();
    let outcome = inspector.inspect_request_headers(header_map);
    if let (false, Outcome::Block { status }) = (request.observability_mode, outcome) {
        state.observe(request);
        let mut response = immediate_response(status, transaction_id.as_deref());
        set_transaction_id(&mut response, transaction_id.as_deref());
        return Reply::send(response);
    }
    protocol_reply(state, request, transaction_id.as_deref())
}

fn protocol_reply(
    state: &mut StreamState,
    request: &ProcessingRequest,
    transaction_id: Option<&str>,
) -> Reply {
    state.observe(request);
    if request.observability_mode {
        return Reply::Silent;
    }
    match &request.request {
        Some(processing_request::Request::RequestHeaders(_)) => {
            let mut headers_response = HeadersResponse::default();
            headers_response.response = Some(continue_common_response());
            let mut response = response_with(processing_response::Response::RequestHeaders(
                headers_response,
            ));
            set_transaction_id(&mut response, transaction_id);
            Reply::send(response)
        }
        Some(processing_request::Request::ResponseHeaders(_)) => {
            let mut headers_response = HeadersResponse::default();
            headers_response.response = Some(continue_common_response());
            Reply::send(response_with(
                processing_response::Response::ResponseHeaders(headers_response),
            ))
        }
        Some(processing_request::Request::RequestBody(body)) => {
            Reply::send(response_with(processing_response::Response::RequestBody(
                body_response(state.request_body_mode, body),
            )))
        }
        Some(processing_request::Request::ResponseBody(body)) => {
            Reply::send(response_with(processing_response::Response::ResponseBody(
                body_response(state.response_body_mode, body),
            )))
        }
        Some(processing_request::Request::RequestTrailers(_)) => Reply::send(response_with(
            processing_response::Response::RequestTrailers(TrailersResponse::default()),
        )),
        Some(processing_request::Request::ResponseTrailers(_)) => Reply::send(response_with(
            processing_response::Response::ResponseTrailers(TrailersResponse::default()),
        )),
        // A message that carries only a flow-control window update needs no
        // answer.
        None if request.client_window_update.is_some() => Reply::Silent,
        // prost decodes a request case unknown to envoy-types as `None`.
        None => Reply::Reject("ProcessingRequest without a known request case"),
        // The generated oneof is non-exhaustive; a case added to envoy-types
        // later is rejected explicitly instead of being answered wrongly.
        Some(_) => Reply::Reject("unsupported ProcessingRequest case"),
    }
}

fn response_with(response: processing_response::Response) -> ProcessingResponse {
    let mut processing_response = ProcessingResponse::default();
    processing_response.response = Some(response);
    processing_response
}

fn continue_common_response() -> CommonResponse {
    use envoy_types::pb::envoy::service::ext_proc::v3::common_response;

    let mut response = CommonResponse::default();
    response.status = common_response::ResponseStatus::Continue as i32;
    response
}

/// Body answer for one chunk. In `FULL_DUPLEX_STREAMED` mode Envoy no longer
/// holds the chunk, so the unchanged chunk goes back as a streamed body
/// mutation; in the other modes a plain continue suffices.
fn body_response(body_send_mode: i32, chunk: &HttpBody) -> BodyResponse {
    use envoy_types::pb::envoy::service::ext_proc::v3::{
        body_mutation, BodyMutation, StreamedBodyResponse,
    };

    let mut common = continue_common_response();
    if body_send_mode == BODY_SEND_MODE_FULL_DUPLEX_STREAMED {
        let mut streamed = StreamedBodyResponse::default();
        streamed.body = chunk.body.clone();
        streamed.end_of_stream = chunk.end_of_stream;
        let mut mutation = BodyMutation::default();
        mutation.mutation = Some(body_mutation::Mutation::StreamedResponse(streamed));
        common.body_mutation = Some(mutation);
    }
    let mut response = BodyResponse::default();
    response.response = Some(common);
    response
}

/// `dynamic_metadata` namespace carrying the resolved transaction id as
/// `msconnector.transaction.id`.
fn set_transaction_id(response: &mut ProcessingResponse, id: Option<&str>) {
    if let Some(id) = id {
        response.dynamic_metadata = Some(transaction_metadata(id));
    }
}

fn transaction_metadata(id: &str) -> envoy_types::pb::google::protobuf::Struct {
    let mut transaction = std::collections::HashMap::new();
    transaction.insert("transaction.id".to_string(), string_value(id));
    let mut namespace = envoy_types::pb::google::protobuf::Struct::default();
    namespace.fields = transaction;

    let mut fields = std::collections::HashMap::new();
    fields.insert("msconnector".to_string(), struct_value(namespace));
    let mut metadata = envoy_types::pb::google::protobuf::Struct::default();
    metadata.fields = fields;
    metadata
}

fn string_value(text: &str) -> envoy_types::pb::google::protobuf::Value {
    use envoy_types::pb::google::protobuf::value::Kind;

    let mut value = envoy_types::pb::google::protobuf::Value::default();
    value.kind = Some(Kind::StringValue(text.to_string()));
    value
}

fn struct_value(
    inner: envoy_types::pb::google::protobuf::Struct,
) -> envoy_types::pb::google::protobuf::Value {
    use envoy_types::pb::google::protobuf::value::Kind;

    let mut value = envoy_types::pb::google::protobuf::Value::default();
    value.kind = Some(Kind::StructValue(inner));
    value
}

/// Build the `ImmediateResponse` for a disruptive intervention.
///
/// The requested status is normalized with the Common block-status table
/// (`modsecurity_core::block_statuses::normalize`), which also supplies the
/// response text. The transaction id, when known, rides in `details`; the
/// caller attaches it as dynamic metadata as well. Header values are set
/// through `raw_value`, the field Envoy reads for header mutations.
#[must_use]
pub fn immediate_response(status: i32, transaction_id: Option<&str>) -> ProcessingResponse {
    use envoy_types::pb::envoy::config::core::v3::HeaderValueOption;
    use envoy_types::pb::envoy::r#type::v3::HttpStatus;
    use envoy_types::pb::envoy::service::ext_proc::v3::{HeaderMutation, ImmediateResponse};
    use modsecurity_core::{block_statuses, http_status};

    let status = block_statuses::normalize(status);
    let reason = http_status::reason_phrase(status);
    let message = http_status::default_message(status);
    let mut details = format!("engvoyext_proc: modsecurity intervention ({reason})");
    if let Some(id) = transaction_id {
        details.push_str(" transaction_id=");
        details.push_str(id);
    }

    let mut header_value = HeaderValue::default();
    header_value.key = "content-type".to_string();
    header_value.raw_value = b"text/plain".to_vec();
    let mut header_option = HeaderValueOption::default();
    header_option.header = Some(header_value);

    let mut mutation = HeaderMutation::default();
    mutation.set_headers = vec![header_option];

    let mut response_status = HttpStatus::default();
    response_status.code = status;

    let mut immediate = ImmediateResponse::default();
    immediate.status = Some(response_status);
    immediate.headers = Some(mutation);
    immediate.body = format!("{message}\r\n").into_bytes();
    immediate.details = details;

    response_with(processing_response::Response::ImmediateResponse(immediate))
}

/// The bytes of one header value as Envoy sends them: `raw_value` when it is
/// set, otherwise the string field `value`.
#[must_use]
pub fn header_value_bytes(header: &HeaderValue) -> &[u8] {
    if header.raw_value.is_empty() {
        header.value.as_bytes()
    } else {
        &header.raw_value
    }
}

/// Shared header conversion: Envoy `HeaderMap` into the core `Header` views
/// used by the ported Common logic.
#[must_use]
pub fn to_core_headers(headers: &HeaderMap) -> Vec<modsecurity_core::headers::Header<'_>> {
    headers
        .headers
        .iter()
        .map(|header| modsecurity_core::headers::Header {
            name: header.key.as_bytes(),
            value: Some(header_value_bytes(header)),
        })
        .collect()
}
