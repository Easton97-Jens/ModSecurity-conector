//! # engvoyext_proc
//!
//! Envoy `ext_proc` (gRPC external processing) connector skeleton for the
//! Rust migration of the ModSecurity connector.
//!
//! Wire types come from the `envoy-types` crate (generated from the official
//! Envoy protos), so the gRPC contract matches Envoy exactly. The request
//! header phase is wired to the ModSecurity decision path through the
//! [`RequestInspector`] seam; the remaining phases answer with protocol-correct
//! continue responses until the engine-backed inspection lands.
//!
//! The transaction id is resolved through `modsecurity-core` (ported Common
//! logic) and emitted as `dynamic_metadata` under the `msconnector` namespace.
//!
//! The generated Envoy messages are `#[non_exhaustive]`, so every message in
//! this module is built through `Default::default()` plus field assignment.

#![deny(clippy::all)]
#![warn(missing_docs)]

use envoy_types::pb::envoy::config::core::v3::HeaderMap;
use envoy_types::pb::envoy::service::ext_proc::v3::{ProcessingRequest, ProcessingResponse};

pub mod decision;
pub mod server;

/// Outcome of inspecting one phase of a transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Let the data plane continue processing.
    Continue,
    /// Interrupt with a locally generated response carrying this status.
    /// The status must be one of the Common block-status table entries; the
    /// connector normalizes before constructing the response.
    Block {
        /// The normalized block status for the local response.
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

/// Protocol-correct answer for one inbound [`ProcessingRequest`].
///
/// Pure function of the request plus the inspector, so it is unit-testable
/// without a gRPC runtime.
#[must_use]
pub fn handle_processing_request(
    inspector: &dyn RequestInspector,
    request: &ProcessingRequest,
) -> ProcessingResponse {
    use envoy_types::pb::envoy::service::ext_proc::v3::{
        processing_request, processing_response, BodyResponse, HeadersResponse,
    };

    match &request.request {
        Some(processing_request::Request::RequestTrailers(_)) => {
            let trailers =
                envoy_types::pb::envoy::service::ext_proc::v3::TrailersResponse::default();
            let mut response = ProcessingResponse::default();
            response.response = Some(processing_response::Response::RequestTrailers(trailers));
            response
        }
        Some(processing_request::Request::ResponseTrailers(_)) => {
            let trailers =
                envoy_types::pb::envoy::service::ext_proc::v3::TrailersResponse::default();
            let mut response = ProcessingResponse::default();
            response.response = Some(processing_response::Response::ResponseTrailers(trailers));
            response
        }
        Some(processing_request::Request::RequestHeaders(headers)) => {
            let header_map = headers.headers.clone().unwrap_or_default();
            match inspector.inspect_request_headers(&header_map) {
                Outcome::Continue => {
                    let mut response = continue_headers_response();
                    if let Some(id) = inspector.transaction_id(&header_map) {
                        response.dynamic_metadata = Some(transaction_metadata(&id));
                    }
                    response
                }
                Outcome::Block { status } => {
                    immediate_response(status, inspector.transaction_id(&header_map).as_deref())
                }
            }
        }
        // The remaining phases continue until the engine-backed inspection
        // covers them; each answer keeps the required oneof shape so the
        // data plane never stalls.
        Some(processing_request::Request::RequestBody(_)) => {
            let mut body = BodyResponse::default();
            body.response = Some(continue_common_response());
            let mut response = ProcessingResponse::default();
            response.response = Some(processing_response::Response::RequestBody(body));
            response
        }
        Some(processing_request::Request::ResponseHeaders(_)) => {
            let mut headers = HeadersResponse::default();
            headers.response = Some(continue_common_response());
            let mut response = ProcessingResponse::default();
            response.response = Some(processing_response::Response::ResponseHeaders(headers));
            response
        }
        Some(processing_request::Request::ResponseBody(_)) => {
            let mut body = BodyResponse::default();
            body.response = Some(continue_common_response());
            let mut response = ProcessingResponse::default();
            response.response = Some(processing_response::Response::ResponseBody(body));
            response
        }
        // Requests without a case (flow-control-only messages) get the
        // neutral response; the data plane documents this shape for
        // FULL_DUPLEX_STREAMED control messages.
        None => ProcessingResponse::default(),
        // The generated oneof enums are non-exhaustive; envoy-types requires
        // a wildcard arm even when every current variant is handled. Unknown
        // future variants get the neutral response rather than an error.
        _ => ProcessingResponse::default(),
    }
}

fn continue_common_response() -> envoy_types::pb::envoy::service::ext_proc::v3::CommonResponse {
    use envoy_types::pb::envoy::service::ext_proc::v3::common_response;

    let mut response = envoy_types::pb::envoy::service::ext_proc::v3::CommonResponse::default();
    response.status = common_response::ResponseStatus::Continue as i32;
    response
}

fn continue_headers_response() -> ProcessingResponse {
    use envoy_types::pb::envoy::service::ext_proc::v3::{processing_response, HeadersResponse};

    let mut headers_response = HeadersResponse::default();
    headers_response.response = Some(continue_common_response());
    let mut response = ProcessingResponse::default();
    response.response = Some(processing_response::Response::RequestHeaders(
        headers_response,
    ));
    response
}

/// `dynamic_metadata` namespace carrying the resolved transaction id as
/// `msconnector.transaction.id`.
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

/// Build the `ImmediateResponse` for a disruptive intervention: the Common
/// block-status table supplies reason phrase and default message, the
/// transaction id (when known) rides in the response `details`.
#[must_use]
pub fn immediate_response(status: i32, transaction_id: Option<&str>) -> ProcessingResponse {
    use envoy_types::pb::envoy::config::core::v3::{HeaderValue, HeaderValueOption};
    use envoy_types::pb::envoy::r#type::v3::HttpStatus;
    use envoy_types::pb::envoy::service::ext_proc::v3::{
        processing_response, HeaderMutation, ImmediateResponse,
    };
    use modsecurity_core::http_status;

    let reason = http_status::reason_phrase(status);
    let message = http_status::default_message(status);
    let mut details = format!("engvoyext_proc: modsecurity intervention ({reason})");
    if let Some(id) = transaction_id {
        details.push_str(" transaction_id=");
        details.push_str(id);
    }

    let mut header_value = HeaderValue::default();
    header_value.key = "content-type".to_string();
    header_value.value = "text/plain".to_string();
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

    let mut response = ProcessingResponse::default();
    response.response = Some(processing_response::Response::ImmediateResponse(immediate));
    response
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
            value: Some(header.value.as_bytes()),
        })
        .collect()
}
