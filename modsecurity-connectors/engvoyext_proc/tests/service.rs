//! Service-level tests for the ext_proc connector skeleton (SDK-free).

use envoy_types::pb::envoy::config::core::v3::{HeaderMap, HeaderValue};
use envoy_types::pb::envoy::r#type::v3::HttpStatus;
use envoy_types::pb::envoy::service::ext_proc::v3::{
    processing_request, processing_response, HttpBody, HttpHeaders, ProcessingRequest,
};

use modsecurity_connector_envoy_ext_proc::decision::ModSecurityInspector;
use modsecurity_connector_envoy_ext_proc::{
    handle_processing_request, immediate_response, Outcome, RequestInspector,
};

fn header_value(key: &str, value: &str) -> HeaderValue {
    let mut header = HeaderValue::default();
    header.key = key.to_string();
    header.value = value.to_string();
    header
}

fn request_headers(pairs: &[(&str, &str)], end_of_stream: bool) -> ProcessingRequest {
    let mut headers = HttpHeaders::default();
    let mut map = HeaderMap::default();
    map.headers = pairs
        .iter()
        .map(|(key, value)| header_value(key, value))
        .collect();
    headers.headers = Some(map);
    headers.end_of_stream = end_of_stream;

    let mut request = ProcessingRequest::default();
    request.request = Some(processing_request::Request::RequestHeaders(headers));
    request
}

/// Test double: blocks everything with the configured status.
struct BlockInspector(i32);

impl RequestInspector for BlockInspector {
    fn inspect_request_headers(&self, _headers: &HeaderMap) -> Outcome {
        Outcome::Block { status: self.0 }
    }
    fn transaction_id(&self, headers: &HeaderMap) -> Option<String> {
        headers
            .headers
            .iter()
            .find(|h| h.key == "x-request-id")
            .map(|h| h.value.clone())
    }
}

#[test]
fn request_headers_continue_response() {
    let inspector = ModSecurityInspector::new();
    let response = handle_processing_request(
        &inspector,
        &request_headers(&[("host", "example.com")], true),
    );

    let Some(processing_response::Response::RequestHeaders(headers)) = response.response else {
        panic!("expected request_headers response");
    };
    let Some(common) = headers.response else {
        panic!("expected common response");
    };
    assert_eq!(
        common.status,
        envoy_types::pb::envoy::service::ext_proc::v3::common_response::ResponseStatus::Continue
            as i32
    );
}

#[test]
fn request_headers_emit_transaction_id_metadata() {
    let inspector = ModSecurityInspector::new();
    let response = handle_processing_request(
        &inspector,
        &request_headers(&[("x-request-id", "txn-42"), ("host", "example.com")], true),
    );

    let metadata = response.dynamic_metadata.expect("dynamic metadata");
    let namespace = metadata
        .fields
        .get("msconnector")
        .expect("msconnector namespace");
    let Some(envoy_types::pb::google::protobuf::value::Kind::StructValue(struct_value)) =
        namespace.kind.as_ref()
    else {
        panic!("expected struct value in metadata");
    };
    let field = struct_value
        .fields
        .get("transaction.id")
        .expect("transaction.id");
    let Some(envoy_types::pb::google::protobuf::value::Kind::StringValue(id)) = field.kind.as_ref()
    else {
        panic!("expected string transaction id");
    };
    assert_eq!(id, "txn-42");
}

#[test]
fn blocking_inspector_turns_request_headers_into_immediate_response() {
    let inspector = BlockInspector(403);
    let response = handle_processing_request(
        &inspector,
        &request_headers(&[("x-request-id", "txn-7"), ("host", "example.com")], true),
    );

    let Some(processing_response::Response::ImmediateResponse(immediate)) = response.response
    else {
        panic!("a block outcome must produce an immediate response");
    };
    assert_eq!(immediate.status.expect("http status").code, 403);
    assert!(immediate.details.contains("transaction_id=txn-7"));
    // A blocked request carries no continue-path metadata.
    assert!(response.dynamic_metadata.is_none());
}

#[test]
fn blocking_inspector_does_not_affect_later_phases() {
    // The block decision belongs to the request-headers phase; a body chunk
    // still gets the protocol-correct continue answer.
    let inspector = BlockInspector(403);
    let mut body = HttpBody::default();
    body.body = b"payload".to_vec();
    let mut request = ProcessingRequest::default();
    request.request = Some(processing_request::Request::RequestBody(body));

    let response = handle_processing_request(&inspector, &request);
    assert!(matches!(
        response.response,
        Some(processing_response::Response::RequestBody(_))
    ));
}

#[test]
fn immediate_response_carries_block_status() {
    let response = immediate_response(403, Some("txn-42"));

    let Some(processing_response::Response::ImmediateResponse(immediate)) = response.response
    else {
        panic!("expected immediate response");
    };
    let Some(HttpStatus { code, .. }) = immediate.status else {
        panic!("expected http status");
    };
    assert_eq!(code, 403);
    assert!(immediate.details.contains("transaction_id=txn-42"));
    assert!(immediate.body.starts_with(b"Request blocked"));

    let headers = immediate.headers.expect("header mutation");
    assert_eq!(headers.set_headers.len(), 1);
    assert_eq!(
        headers.set_headers[0].header.as_ref().expect("header").key,
        "content-type"
    );
}

#[test]
fn body_phase_continues() {
    let inspector = ModSecurityInspector::new();
    let mut body = HttpBody::default();
    body.body = b"hello".to_vec();
    body.end_of_stream = true;
    let mut request = ProcessingRequest::default();
    request.request = Some(processing_request::Request::RequestBody(body));

    let response = handle_processing_request(&inspector, &request);

    let Some(processing_response::Response::RequestBody(body)) = response.response else {
        panic!("expected request_body response");
    };
    let Some(common) = body.response else {
        panic!("expected common response");
    };
    assert_eq!(
        common.status,
        envoy_types::pb::envoy::service::ext_proc::v3::common_response::ResponseStatus::Continue
            as i32
    );
}

#[test]
fn response_headers_phase_continues() {
    let inspector = ModSecurityInspector::new();
    let mut request = ProcessingRequest::default();
    request.request = Some(processing_request::Request::ResponseHeaders(
        HttpHeaders::default(),
    ));

    let response = handle_processing_request(&inspector, &request);
    assert!(matches!(
        response.response,
        Some(processing_response::Response::ResponseHeaders(_))
    ));
}

#[test]
fn flow_control_only_request_gets_neutral_response() {
    let inspector = ModSecurityInspector::new();
    let request = ProcessingRequest::default();
    let response = handle_processing_request(&inspector, &request);
    assert!(response.response.is_none());
}
