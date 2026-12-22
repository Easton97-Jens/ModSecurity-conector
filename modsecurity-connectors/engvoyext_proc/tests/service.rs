// SPDX-License-Identifier: Apache-2.0
//! Service-level tests for the ext_proc connector skeleton (SDK-free).
//!
//! Headers are built in Envoy's wire form: values travel in `raw_value`.

#![forbid(unsafe_code)]

use std::sync::atomic::{AtomicUsize, Ordering};

use envoy_types::pb::envoy::config::core::v3::{HeaderMap, HeaderValue};
use envoy_types::pb::envoy::service::ext_proc::v3::{
    body_mutation, common_response, processing_request, processing_response, HttpBody, HttpHeaders,
    HttpTrailers, ProcessingRequest, ProcessingResponse, ProtocolConfiguration,
};

use modsecurity_connector_envoy_ext_proc::decision::ModSecurityInspector;
use modsecurity_connector_envoy_ext_proc::{
    handle_processing_request, immediate_response, Outcome, Reply, RequestInspector, StreamState,
    BODY_SEND_MODE_FULL_DUPLEX_STREAMED,
};

fn header_value(key: &str, value: &str) -> HeaderValue {
    let mut header = HeaderValue::default();
    header.key = key.to_string();
    header.raw_value = value.as_bytes().to_vec();
    header
}

fn request_headers(pairs: &[(&str, &str)]) -> ProcessingRequest {
    let mut map = HeaderMap::default();
    map.headers = pairs
        .iter()
        .map(|(key, value)| header_value(key, value))
        .collect();
    let mut headers = HttpHeaders::default();
    headers.headers = Some(map);
    headers.end_of_stream = true;
    let mut request = ProcessingRequest::default();
    request.request = Some(processing_request::Request::RequestHeaders(headers));
    request
}

fn body_chunk(request_side: bool, bytes: &[u8], end_of_stream: bool) -> ProcessingRequest {
    let mut body = HttpBody::default();
    body.body = bytes.to_vec();
    body.end_of_stream = end_of_stream;
    let mut request = ProcessingRequest::default();
    request.request = Some(if request_side {
        processing_request::Request::RequestBody(body)
    } else {
        processing_request::Request::ResponseBody(body)
    });
    request
}

fn sent(reply: Reply) -> ProcessingResponse {
    match reply {
        Reply::Send(response) => *response,
        other => panic!("expected a response, got {other:?}"),
    }
}

fn metadata_transaction_id(response: &ProcessingResponse) -> Option<String> {
    use envoy_types::pb::google::protobuf::value::Kind;
    let metadata = response.dynamic_metadata.as_ref()?;
    let Some(Kind::StructValue(namespace)) = metadata.fields.get("msconnector")?.kind.as_ref()
    else {
        return None;
    };
    match namespace.fields.get("transaction.id")?.kind.as_ref() {
        Some(Kind::StringValue(id)) => Some(id.clone()),
        _ => None,
    }
}

/// Test double: blocks every request with the configured status and reads
/// the transaction id through the same core path as the default inspector.
struct BlockInspector(i32);

impl RequestInspector for BlockInspector {
    fn inspect_request_headers(&self, _headers: &HeaderMap) -> Outcome {
        Outcome::Block { status: self.0 }
    }
    fn transaction_id(&self, headers: &HeaderMap) -> Option<String> {
        ModSecurityInspector::new().transaction_id(headers)
    }
}

fn block(status: i32) -> ProcessingResponse {
    let mut state = StreamState::default();
    sent(handle_processing_request(
        &BlockInspector(status),
        &mut state,
        &request_headers(&[("x-request-id", "txn-7"), ("host", "example.com")]),
    ))
}

fn immediate_status(response: &ProcessingResponse) -> i32 {
    let Some(processing_response::Response::ImmediateResponse(immediate)) = &response.response
    else {
        panic!("expected an immediate response, got {response:?}");
    };
    immediate.status.as_ref().expect("http status").code
}

#[test]
fn request_headers_continue_with_transaction_id_metadata() {
    let mut state = StreamState::default();
    let response = sent(handle_processing_request(
        &ModSecurityInspector::new(),
        &mut state,
        &request_headers(&[("x-request-id", "txn-42"), ("host", "example.com")]),
    ));
    let Some(processing_response::Response::RequestHeaders(headers)) = &response.response else {
        panic!("expected request_headers response");
    };
    assert_eq!(
        headers.response.as_ref().expect("common response").status,
        common_response::ResponseStatus::Continue as i32
    );
    assert_eq!(
        metadata_transaction_id(&response).as_deref(),
        Some("txn-42")
    );
}

#[test]
fn blocking_inspector_yields_immediate_response_with_metadata() {
    let response = block(403);
    assert_eq!(immediate_status(&response), 403);
    // Blocked requests carry the transaction id for log correlation.
    assert_eq!(metadata_transaction_id(&response).as_deref(), Some("txn-7"));
    let Some(processing_response::Response::ImmediateResponse(immediate)) = &response.response
    else {
        unreachable!();
    };
    assert!(immediate.details.contains("transaction_id=txn-7"));
    assert!(immediate.body.starts_with(b"Request blocked"));
}

#[test]
fn block_status_is_normalized_with_the_common_table() {
    // C rule (block_statuses::normalize): 0 -> 403, invalid or not allowed
    // as a block status -> 500, allowed statuses pass through.
    assert_eq!(immediate_status(&block(0)), 403);
    assert_eq!(immediate_status(&block(200)), 500);
    assert_eq!(immediate_status(&block(302)), 500);
    assert_eq!(immediate_status(&block(-1)), 500);
    assert_eq!(immediate_status(&block(600)), 500);
    assert_eq!(immediate_status(&block(429)), 429);
}

#[test]
fn immediate_response_sets_content_type_through_raw_value() {
    let response = immediate_response(403, None);
    let Some(processing_response::Response::ImmediateResponse(immediate)) = &response.response
    else {
        panic!("expected immediate response");
    };
    let mutation = immediate.headers.as_ref().expect("header mutation");
    let header = mutation.set_headers[0].header.as_ref().expect("header");
    assert_eq!(header.key, "content-type");
    assert_eq!(header.raw_value, b"text/plain");
    assert!(header.value.is_empty(), "Envoy reads raw_value only");
}

#[test]
fn observability_mode_inspects_headers_without_answering() {
    #[derive(Default)]
    struct ObservedInspector(AtomicUsize);

    impl RequestInspector for ObservedInspector {
        fn inspect_request_headers(&self, headers: &HeaderMap) -> Outcome {
            assert_eq!(headers.headers[0].raw_value, b"example.com");
            self.0.fetch_add(1, Ordering::Relaxed);
            Outcome::Block { status: 403 }
        }

        fn transaction_id(&self, _headers: &HeaderMap) -> Option<String> {
            None
        }
    }

    let inspector = ObservedInspector::default();
    let mut request = request_headers(&[("host", "example.com")]);
    request.observability_mode = true;
    let mut state = StreamState::default();
    assert_eq!(
        handle_processing_request(&inspector, &mut state, &request),
        Reply::Silent
    );
    assert_eq!(inspector.0.load(Ordering::Relaxed), 1);
}

#[test]
fn full_duplex_body_chunks_are_returned_as_streamed_responses() {
    let inspector = ModSecurityInspector::new();
    let mut state = StreamState::default();

    // Envoy announces the body modes on the first message of the stream.
    let mut first = request_headers(&[("host", "example.com")]);
    let mut config = ProtocolConfiguration::default();
    config.request_body_mode = BODY_SEND_MODE_FULL_DUPLEX_STREAMED;
    config.response_body_mode = BODY_SEND_MODE_FULL_DUPLEX_STREAMED;
    first.protocol_config = Some(config);
    sent(handle_processing_request(&inspector, &mut state, &first));

    for (request_side, chunk, eos) in [
        (true, &b"chunk-1"[..], false),
        (true, &b"chunk-2"[..], true),
        (false, &b"answer"[..], true),
    ] {
        let response = sent(handle_processing_request(
            &inspector,
            &mut state,
            &body_chunk(request_side, chunk, eos),
        ));
        let body_response = match response.response {
            Some(processing_response::Response::RequestBody(body)) if request_side => body,
            Some(processing_response::Response::ResponseBody(body)) if !request_side => body,
            other => panic!("unexpected response case: {other:?}"),
        };
        let common = body_response.response.expect("common response");
        let Some(body_mutation::Mutation::StreamedResponse(streamed)) =
            common.body_mutation.and_then(|mutation| mutation.mutation)
        else {
            panic!("full duplex needs a streamed body response");
        };
        assert_eq!(streamed.body, chunk);
        assert_eq!(streamed.end_of_stream, eos);
    }
}

#[test]
fn buffered_body_chunks_get_a_plain_continue() {
    let mut state = StreamState::default();
    let response = sent(handle_processing_request(
        &ModSecurityInspector::new(),
        &mut state,
        &body_chunk(true, b"payload", true),
    ));
    let Some(processing_response::Response::RequestBody(body)) = response.response else {
        panic!("expected request_body response");
    };
    let common = body.response.expect("common response");
    assert_eq!(
        common.status,
        common_response::ResponseStatus::Continue as i32
    );
    assert!(common.body_mutation.is_none());
}

#[test]
fn blocking_does_not_affect_later_phases() {
    let mut state = StreamState::default();
    let response = sent(handle_processing_request(
        &BlockInspector(403),
        &mut state,
        &body_chunk(true, b"payload", true),
    ));
    assert!(matches!(
        response.response,
        Some(processing_response::Response::RequestBody(_))
    ));
}

#[test]
fn response_headers_and_trailers_continue() {
    let inspector = ModSecurityInspector::new();
    let mut state = StreamState::default();

    let mut headers = ProcessingRequest::default();
    headers.request = Some(processing_request::Request::ResponseHeaders(
        HttpHeaders::default(),
    ));
    assert!(matches!(
        sent(handle_processing_request(&inspector, &mut state, &headers)).response,
        Some(processing_response::Response::ResponseHeaders(_))
    ));

    let mut trailers = ProcessingRequest::default();
    trailers.request = Some(processing_request::Request::RequestTrailers(
        HttpTrailers::default(),
    ));
    assert!(matches!(
        sent(handle_processing_request(&inspector, &mut state, &trailers)).response,
        Some(processing_response::Response::RequestTrailers(_))
    ));
}

#[test]
fn flow_control_only_message_gets_no_answer() {
    let mut request = ProcessingRequest::default();
    request.client_window_update = Some(Default::default());
    let mut state = StreamState::default();
    assert_eq!(
        handle_processing_request(&ModSecurityInspector::new(), &mut state, &request),
        Reply::Silent
    );
}

#[test]
fn message_without_a_known_case_ends_the_stream() {
    let mut state = StreamState::default();
    assert!(matches!(
        handle_processing_request(
            &ModSecurityInspector::new(),
            &mut state,
            &ProcessingRequest::default()
        ),
        Reply::Reject(_)
    ));
}
