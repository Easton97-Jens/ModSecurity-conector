// SPDX-License-Identifier: Apache-2.0
//! End-to-end gRPC tests: the real tonic server on a loopback port, driven
//! by the generated `ExternalProcessor` client.

#![forbid(unsafe_code)]

use std::num::{NonZeroU32, NonZeroUsize};
use std::sync::Arc;
use std::time::Duration;

use envoy_types::pb::envoy::config::core::v3::{HeaderMap, HeaderValue};
use envoy_types::pb::envoy::service::ext_proc::v3::external_processor_client::ExternalProcessorClient;
use envoy_types::pb::envoy::service::ext_proc::v3::external_processor_server::ExternalProcessorServer;
use envoy_types::pb::envoy::service::ext_proc::v3::{
    processing_request, processing_response, HttpHeaders, ProcessingRequest,
};
use tokio_stream::wrappers::{ReceiverStream, TcpListenerStream};

use modsecurity_connector_envoy_ext_proc::decision::ModSecurityInspector;
use modsecurity_connector_envoy_ext_proc::server::{ExtProcProcessor, StreamLimits};

async fn start_server(processor: ExtProcProcessor) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind loopback");
    let addr = listener.local_addr().expect("local addr");
    tokio::spawn(async move {
        tonic::transport::Server::builder()
            .add_service(ExternalProcessorServer::new(processor))
            .serve_with_incoming(TcpListenerStream::new(listener))
            .await
            .expect("server");
    });
    format!("http://{addr}")
}

fn default_processor() -> ExtProcProcessor {
    ExtProcProcessor::new(Arc::new(ModSecurityInspector::new()))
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
    let url = start_server(default_processor()).await;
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
    let url = start_server(default_processor()).await;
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

#[tokio::test]
async fn stream_limit_spans_connections_and_releases_capacity_at_eof() {
    tokio::time::timeout(Duration::from_secs(5), async {
        let processor = ExtProcProcessor::with_stream_limits(
            Arc::new(ModSecurityInspector::new()),
            StreamLimits {
                max_active_streams: NonZeroUsize::new(1).unwrap(),
                ..StreamLimits::default()
            },
        );
        let url = start_server(processor).await;
        let mut first = ExternalProcessorClient::connect(url.clone()).await.unwrap();
        let mut second = ExternalProcessorClient::connect(url).await.unwrap();

        let (sender, receiver) = tokio::sync::mpsc::channel(1);
        sender
            .send(request_headers("txn-held", false))
            .await
            .unwrap();
        let mut admitted = first
            .process(ReceiverStream::new(receiver))
            .await
            .unwrap()
            .into_inner();
        assert!(admitted.message().await.unwrap().is_some());

        let rejected = second
            .process(tokio_stream::iter([request_headers("txn-rejected", false)]))
            .await;
        let status = match rejected {
            Ok(response) => response.into_inner().message().await.unwrap_err(),
            Err(status) => status,
        };
        assert_eq!(status.code(), tonic::Code::ResourceExhausted);

        drop(sender);
        assert!(admitted.message().await.unwrap().is_none());

        let mut next = second
            .process(tokio_stream::iter([request_headers("txn-next", false)]))
            .await
            .unwrap()
            .into_inner();
        assert!(next.message().await.unwrap().is_some());
        assert!(next.message().await.unwrap().is_none());
    })
    .await
    .expect("gRPC admission test timed out");
}

#[tokio::test]
async fn earlier_stream_deadline_closes_the_rpc_and_releases_capacity() {
    tokio::time::timeout(Duration::from_secs(5), async {
        for (idle, lifetime, expected) in [
            (500, 2_000, "ext_proc stream idle timeout"),
            (2_000, 500, "ext_proc stream maximum lifetime exceeded"),
        ] {
            let processor = ExtProcProcessor::with_stream_limits(
                Arc::new(ModSecurityInspector::new()),
                StreamLimits {
                    max_active_streams: NonZeroUsize::new(1).unwrap(),
                    idle_timeout_ms: NonZeroU32::new(idle).unwrap(),
                    max_lifetime_ms: NonZeroU32::new(lifetime).unwrap(),
                },
            );
            let url = start_server(processor).await;
            let mut client = ExternalProcessorClient::connect(url).await.unwrap();
            let (sender, receiver) = tokio::sync::mpsc::channel(1);
            sender
                .send(request_headers("txn-waiting", false))
                .await
                .unwrap();
            let mut inbound = client
                .process(ReceiverStream::new(receiver))
                .await
                .unwrap()
                .into_inner();
            assert!(inbound.message().await.unwrap().is_some());

            let status = inbound.message().await.unwrap_err();
            assert_eq!(status.code(), tonic::Code::DeadlineExceeded);
            assert_eq!(status.message(), expected);
            drop(sender);

            let mut next = client
                .process(tokio_stream::iter([request_headers("txn-fresh", false)]))
                .await
                .unwrap()
                .into_inner();
            assert!(next.message().await.unwrap().is_some());
            assert!(next.message().await.unwrap().is_none());
        }
    })
    .await
    .expect("gRPC deadline test timed out");
}
