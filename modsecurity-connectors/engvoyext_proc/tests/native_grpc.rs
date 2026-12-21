// SPDX-License-Identifier: Apache-2.0
#![cfg(feature = "native-engine")]
#![forbid(unsafe_code)]

use std::{
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use envoy_types::pb::{
    envoy::{
        config::core::v3::{HeaderMap, HeaderValue},
        service::ext_proc::v3::{
            external_processor_client::ExternalProcessorClient, processing_request,
            processing_response, HttpBody, HttpHeaders, ProcessingRequest, ProcessingResponse,
        },
    },
    google::protobuf::{value::Kind, Struct, Value},
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::{Child, Command},
    sync::mpsc,
};
use tokio_stream::wrappers::ReceiverStream;
use tonic::{transport::Channel, Streaming};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("envoy-native-{}-{stamp}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn start(rules: &std::path::Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_engvoyext_proc"));
    command
        .env("ENGVOYEXT_PROC_RULES_FILE", rules)
        .env("ENGVOYEXT_PROC_LISTEN", "127.0.0.1:0")
        .env("ENGVOYEXT_PROC_MAX_ACTIVE_STREAMS", "1")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    command
}

async fn ready(child: &mut Child) -> String {
    let mut lines = BufReader::new(child.stderr.take().unwrap()).lines();
    let mut linked = false;
    let mut last_line = String::new();
    while let Some(line) = lines.next_line().await.unwrap() {
        if line.contains("loaded ModSecurity v") {
            linked = true;
        }
        if let Some(address) = line
            .split("serving ext_proc on ")
            .nth(1)
            .and_then(|tail| tail.split_whitespace().next())
        {
            assert!(
                linked,
                "the binary must start a native engine before serving"
            );
            // Continue draining stderr while the child runs.
            tokio::spawn(async move {
                while let Ok(Some(line)) = lines.next_line().await {
                    if line.contains("native operation failed") {
                        eprintln!("{line}");
                    }
                }
            });
            return format!("http://{address}");
        }
        if !line.is_empty() {
            last_line = line;
        }
    }
    panic!("the native binary exited before serving: {last_line}");
}

fn headers(pairs: &[(&str, &str)], eos: bool) -> HttpHeaders {
    let mut map = HeaderMap::default();
    for (name, value) in pairs {
        let mut header = HeaderValue::default();
        header.key = (*name).to_owned();
        header.raw_value = value.as_bytes().to_vec();
        map.headers.push(header);
    }
    let mut headers = HttpHeaders::default();
    headers.headers = Some(map);
    headers.end_of_stream = eos;
    headers
}

fn request_headers(id: &str, marker: &str, eos: bool) -> ProcessingRequest {
    let mut request = event(processing_request::Request::RequestHeaders(headers(
        &[
            (":method", "POST"),
            (":scheme", "http"),
            (":authority", "example.test"),
            (":path", "/connector-probe"),
            ("content-type", "application/x-www-form-urlencoded"),
            ("x-request-id", id),
            ("x-connector-test", marker),
        ],
        eos,
    )));
    let mut attributes = Struct::default();
    for (key, kind) in [
        ("request.protocol", Kind::StringValue("HTTP/1.1".into())),
        (
            "source.address",
            Kind::StringValue("192.0.2.10:41000".into()),
        ),
        (
            "destination.address",
            Kind::StringValue("192.0.2.20:8080".into()),
        ),
        ("source.port", Kind::NumberValue(41000.0)),
        ("destination.port", Kind::NumberValue(8080.0)),
    ] {
        let mut value = Value::default();
        value.kind = Some(kind);
        attributes.fields.insert(key.into(), value);
    }
    request
        .attributes
        .insert("envoy.filters.http.ext_proc".into(), attributes);
    request
}

fn event(event: processing_request::Request) -> ProcessingRequest {
    let mut request = ProcessingRequest::default();
    request.request = Some(event);
    request
}

fn body(bytes: &[u8]) -> HttpBody {
    let mut body = HttpBody::default();
    body.body = bytes.to_vec();
    body.end_of_stream = true;
    body
}

async fn open(
    client: &mut ExternalProcessorClient<Channel>,
) -> (
    mpsc::Sender<ProcessingRequest>,
    Streaming<ProcessingResponse>,
) {
    let (sender, receiver) = mpsc::channel(1);
    let inbound = client
        .process(ReceiverStream::new(receiver))
        .await
        .unwrap()
        .into_inner();
    (sender, inbound)
}

async fn exchange(
    sender: &mpsc::Sender<ProcessingRequest>,
    inbound: &mut Streaming<ProcessingResponse>,
    request: ProcessingRequest,
) -> processing_response::Response {
    let phase = match request.request.as_ref() {
        Some(processing_request::Request::RequestHeaders(_)) => "request headers",
        Some(processing_request::Request::RequestBody(_)) => "request body",
        Some(processing_request::Request::ResponseHeaders(_)) => "response headers",
        Some(processing_request::Request::ResponseBody(_)) => "response body",
        _ => "other event",
    };
    sender.send(request).await.unwrap();
    inbound
        .message()
        .await
        .unwrap_or_else(|status| panic!("{phase}: {status}"))
        .unwrap()
        .response
        .unwrap()
}

fn assert_blocked(reply: processing_response::Response, status: i32) {
    let processing_response::Response::ImmediateResponse(reply) = reply else {
        panic!("native engine did not generate an immediate response");
    };
    assert_eq!(reply.status.unwrap().code, status);
}

#[tokio::test]
async fn production_binary_enforces_rules_and_evaluates_all_four_phases() {
    tokio::time::timeout(Duration::from_secs(20), async {
        let fixture = Fixture::new();
        let rules = fixture.0.join("rules.conf");
        let audit = fixture.0.join("audit.log");
        std::fs::write(&rules, format!(r#"
SecRuleEngine On
SecRequestBodyAccess On
SecResponseBodyAccess On
SecResponseBodyMimeType text/plain
SecAuditEngine On
SecAuditLogParts AHZ
SecAuditLog "{}"
SecRule REQUEST_PROTOCOL "!@streq HTTP/1.1" "id:1005,phase:1,deny,status:400"
SecRule REQUEST_HEADERS:X-Connector-Test "@streq deny" "id:1001,phase:1,deny,status:403"
SecRule ARGS_POST:probe "@streq body-deny" "id:1002,phase:2,deny,status:403"
SecRule RESPONSE_HEADERS:X-Connector-Test "@streq response-deny" "id:1003,phase:3,deny,status:403"
SecRule RESPONSE_BODY "@contains ordinary response" "id:1004,phase:4,pass,log,msg:'native phase four'"
SecRule RESPONSE_BODY "@streq late deny marker" "id:1006,phase:4,deny,status:403,log"
"#, audit.display())).unwrap();
        let mut child = start(&rules).spawn().unwrap();
        let address = ready(&mut child).await;
        let mut client = ExternalProcessorClient::connect(address).await.unwrap();

        let (sender, mut inbound) = open(&mut client).await;
        assert_blocked(exchange(&sender, &mut inbound, request_headers("txn-p1", "deny", true)).await, 403);
        assert!(inbound.message().await.unwrap().is_none());

        let (sender, mut inbound) = open(&mut client).await;
        assert!(matches!(exchange(&sender, &mut inbound, request_headers("txn-p2", "allow", false)).await,
            processing_response::Response::RequestHeaders(_)));
        assert_blocked(exchange(&sender, &mut inbound, event(processing_request::Request::RequestBody(body(b"probe=body-deny")))).await, 403);
        assert!(inbound.message().await.unwrap().is_none());

        let (sender, mut inbound) = open(&mut client).await;
        assert!(matches!(exchange(&sender, &mut inbound, request_headers("txn-p3", "allow", true)).await,
            processing_response::Response::RequestHeaders(_)));
        let blocked_response = headers(&[(":status", "200"), ("x-connector-test", "response-deny")], true);
        assert_blocked(exchange(&sender, &mut inbound, event(processing_request::Request::ResponseHeaders(blocked_response))).await, 403);
        assert!(inbound.message().await.unwrap().is_none());

        let (sender, mut inbound) = open(&mut client).await;
        assert!(matches!(exchange(&sender, &mut inbound, request_headers("txn-allowed", "allow", false)).await,
            processing_response::Response::RequestHeaders(_)));
        assert!(matches!(exchange(&sender, &mut inbound, event(processing_request::Request::RequestBody(body(b"probe=ordinary")))).await,
            processing_response::Response::RequestBody(_)));
        let allowed_response = headers(&[(":status", "200"), ("content-type", "text/plain")], false);
        assert!(matches!(exchange(&sender, &mut inbound, event(processing_request::Request::ResponseHeaders(allowed_response))).await,
            processing_response::Response::ResponseHeaders(_)));
        assert!(matches!(exchange(&sender, &mut inbound, event(processing_request::Request::ResponseBody(body(b"ordinary response")))).await,
            processing_response::Response::ResponseBody(_)));
        assert!(inbound.message().await.unwrap().is_none());
        assert!(std::fs::read_to_string(&audit).unwrap().contains("[id \"1004\"]"));

        // The native profile uses the legacy P4 off mode after header commit.
        // ModSecurity must still report the late intervention in the audit log.
        let (sender, mut inbound) = open(&mut client).await;
        let request = request_headers("txn-p4-deny", "allow", true);
        assert!(matches!(
            exchange(&sender, &mut inbound, request).await,
            processing_response::Response::RequestHeaders(_)
        ));
        let head = headers(&[(":status", "200"), ("content-type", "text/plain")], false);
        let response_head = event(processing_request::Request::ResponseHeaders(head));
        assert!(matches!(
            exchange(&sender, &mut inbound, response_head).await,
            processing_response::Response::ResponseHeaders(_)
        ));
        let response_body = event(processing_request::Request::ResponseBody(body(b"late deny marker")));
        assert!(matches!(
            exchange(&sender, &mut inbound, response_body).await,
            processing_response::Response::ResponseBody(_)
        ));
        assert!(inbound.message().await.unwrap().is_none());
        assert!(std::fs::read_to_string(&audit).unwrap().contains("[id \"1006\"]"));
        child.kill().await.unwrap();
    }).await.expect("native binary regression timed out");
}

#[tokio::test]
async fn production_binary_rejects_an_invalid_rules_file() {
    let fixture = Fixture::new();
    let rules = fixture.0.join("invalid.conf");
    std::fs::write(&rules, "InvalidConnectorTestDirective On\n").unwrap();
    let output = tokio::time::timeout(Duration::from_secs(10), start(&rules).output())
        .await
        .unwrap()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("InvalidConnectorTestDirective"));
    assert!(!stderr.contains("serving ext_proc on"));
}
