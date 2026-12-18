//! End-to-end gRPC tests: the real tonic server on a loopback port, driven
//! by the generated `ExternalProcessor` client.

use std::sync::Arc;

use envoy_types::pb::envoy::config::core::v3::{HeaderMap, HeaderValue};
use envoy_types::pb::envoy::service::ext_proc::v3::external_processor_client::ExternalProcessorClient;
use envoy_types::pb::envoy::service::ext_proc::v3::external_processor_server::ExternalProcessorServer;
use envoy_types::pb::envoy::service::ext_proc::v3::{
    processing_request, processing_response, HttpHeaders, ProcessingRequest,
};
use tokio_stream::wrappers::TcpListenerStream;

use modsecurity_connector_envoy_ext_proc::decision::ModSecurityInspector;
use modsecurity_connector_envoy_ext_proc::server::ExtProcProcessor;

async fn start_server() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind loopback");
    let addr = listener.local_addr().expect("local addr");
    let processor = ExtProcProcessor::new(Arc::new(ModSecurityInspector::new()));
    tokio::spawn(async move {
        tonic::transport::Server::builder()
            .add_service(ExternalProcessorServer::new(processor))
            .serve_with_incoming(TcpListenerStream::new(listener))
            .await
            .expect("server");
    });
    format!("http://{addr}")
}

fn request_headers(request_id: &str, observability_mode: bool) -> ProcessingRequest {
    let mut header = HeaderValue::default();
    header.key = "x-request-id".to_string();
    header.raw_value = request_id.as_bytes().to_vec();
    let mut map = HeaderMap::default();
    map.headers = vec![header];
    let mut headers = HttpHeaders::default();
    headers.headers = Some(map);
    let mut request = ProcessingRequest::default();
    request.request = Some(processing_request::Request::RequestHeaders(headers));
    request.observability_mode = observability_mode;
    request
}

#[tokio::test]
async fn observed_messages_get_no_answer_and_others_one_each() {
    let url = start_server().await;
    let mut client = ExternalProcessorClient::connect(url)
        .await
        .expect("connect");
    let outbound = tokio_stream::iter(vec![
        request_headers("txn-observed", true),
        request_headers("txn-answered", false),
    ]);
    let mut inbound = client
        .process(outbound)
        .await
        .expect("process")
        .into_inner();

    let mut responses = Vec::new();
    while let Some(message) = inbound.message().await.expect("stream ok") {
        responses.push(message);
    }
    assert_eq!(
        responses.len(),
        1,
        "only the non-observed message is answered"
    );
    assert!(matches!(
        responses[0].response,
        Some(processing_response::Response::RequestHeaders(_))
    ));
}

#[tokio::test]
async fn unknown_request_case_ends_the_stream_with_unimplemented() {
    let url = start_server().await;
    let mut client = ExternalProcessorClient::connect(url)
        .await
        .expect("connect");
    let outbound = tokio_stream::iter(vec![ProcessingRequest::default()]);
    let mut inbound = client
        .process(outbound)
        .await
        .expect("process")
        .into_inner();

    let status = inbound
        .message()
        .await
        .expect_err("the stream must end with an error");
    assert_eq!(status.code(), tonic::Code::Unimplemented);
}
