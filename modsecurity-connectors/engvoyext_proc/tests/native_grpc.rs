// SPDX-License-Identifier: Apache-2.0
#![cfg(feature = "native-engine")]
#![forbid(unsafe_code)]

use std::{
    os::unix::fs::DirBuilderExt,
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
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .unwrap();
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
        .env_remove("ENGVOYEXT_PROC_RUNTIME_CONFIG")
        .env_remove("MSCONNECTOR_ENVOY_NATIVE_RUN_ID")
        .env("ENGVOYEXT_PROC_LISTEN", "127.0.0.1:0")
        .env("ENGVOYEXT_PROC_MAX_ACTIVE_STREAMS", "1")
        .env("ENGVOYEXT_PROC_COMPOSITE", "0")
        .env("ENGVOYEXT_PROC_STREAM_IDLE_TIMEOUT_MS", "30000")
        .env("ENGVOYEXT_PROC_STREAM_MAX_LIFETIME_MS", "300000")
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
    assert!(stderr.contains("native Runtime configuration/rules startup failed"));
    assert!(!stderr.contains("InvalidConnectorTestDirective"));
    assert!(!stderr.contains(rules.to_str().unwrap()));
    assert!(!stderr.contains("serving ext_proc on"));
}

fn configured(fixture: &Fixture, rules: &str, mode: &str, extra: &str) -> Command {
    let path = fixture.0.join("rules.conf");
    let config = fixture.0.join("runtime.conf");
    std::fs::write(&path, rules).unwrap();
    std::fs::write(&config, format!(
        "enabled=on\nrules_file={}\ntransaction_id_header=x-request-id\nrequest_body_mode=streaming\nresponse_body_mode=streaming\nphase4_mode={mode}\nevent_path={}\n{extra}\n",
        path.display(), fixture.0.join("events.jsonl").display(),
    )).unwrap();
    let mut command = start(&path);
    command
        .env_remove("ENGVOYEXT_PROC_RULES_FILE")
        .env("ENGVOYEXT_PROC_RUNTIME_CONFIG", config)
        .env("MSCONNECTOR_ENVOY_NATIVE_RUN_ID", "operator-native-fixture");
    command
}

async fn stop(child: &mut Child) {
    assert!(child.try_wait().unwrap().is_none());
    let signaled = Command::new("/bin/kill")
        .arg("-TERM")
        .arg(child.id().unwrap().to_string())
        .status()
        .await
        .unwrap();
    assert!(signaled.success());
    let status = tokio::time::timeout(Duration::from_secs(8), child.wait())
        .await
        .expect("native service graceful shutdown deadline")
        .unwrap();
    assert!(status.success());
}

fn events(fixture: &Fixture) -> Vec<serde_json::Value> {
    let input = std::fs::read_to_string(fixture.0.join("events.jsonl")).unwrap();
    let rows: Vec<serde_json::Value> = input
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let mut previous = 0;
    for row in &rows {
        assert_eq!(row["connector"], "envoy");
        assert_eq!(row["integration_mode"], "ext_proc");
        assert_eq!(row["run_id"], "operator-native-fixture");
        // Check the emitted links; independent hash recomputation is a
        // separate Framework check, not claimed by this JSON reader.
        assert_eq!(row["previous_event_hash"].as_u64().unwrap(), previous);
        previous = row["event_hash"].as_u64().unwrap();
        assert_ne!(previous, 0);
    }
    assert_eq!(
        rows.iter()
            .filter(|row| row["event"] == "transaction_cleanup")
            .count(),
        1
    );
    rows
}

async fn finish_empty_response(
    sender: &mpsc::Sender<ProcessingRequest>,
    inbound: &mut Streaming<ProcessingResponse>,
) {
    assert!(matches!(
        exchange(
            sender,
            inbound,
            event(processing_request::Request::ResponseHeaders(headers(
                &[(":status", "200")],
                true
            ),))
        )
        .await,
        processing_response::Response::ResponseHeaders(_)
    ));
    assert!(inbound.message().await.unwrap().is_none());
}

#[tokio::test]
async fn actual_runtime_configuration_owns_native_events_and_run_identity() {
    let fixture = Fixture::new();
    let mut child = configured(&fixture, "SecRuleEngine On\n", "off", "")
        .spawn()
        .unwrap();
    let address = ready(&mut child).await;
    let mut client = ExternalProcessorClient::connect(address).await.unwrap();
    let (sender, mut inbound) = open(&mut client).await;
    let mut message = request_headers("configured-native-id", "allow", true);
    if let Some(processing_request::Request::RequestHeaders(head)) = &mut message.request {
        let mut spoof = HeaderValue::default();
        spoof.key = "x-msconnector-run-id".to_owned();
        spoof.raw_value = b"client-spoof".to_vec();
        head.headers.as_mut().unwrap().headers.push(spoof);
    }
    exchange(&sender, &mut inbound, message).await;
    finish_empty_response(&sender, &mut inbound).await;
    drop((sender, inbound, client));
    stop(&mut child).await;
    let rows = events(&fixture);
    assert_eq!(rows.len(), 5);
    assert!(rows
        .iter()
        .all(|row| row["transaction_id"] == "configured-native-id"));
    assert_eq!(rows.last().unwrap()["cleanup_reason"], "normal");
    assert!(!std::fs::read_to_string(fixture.0.join("events.jsonl"))
        .unwrap()
        .contains("client-spoof"));
}

#[tokio::test]
async fn configured_header_budget_rejects_before_native_begin_and_releases_admission() {
    let fixture = Fixture::new();
    let mut child = configured(&fixture, "SecRuleEngine On\n", "off", "max_header_count=1")
        .spawn()
        .unwrap();
    let address = ready(&mut child).await;
    let mut client = ExternalProcessorClient::connect(address).await.unwrap();
    let (sender, mut inbound) = open(&mut client).await;
    sender
        .send(request_headers("over-budget", "allow", true))
        .await
        .unwrap();
    assert_eq!(
        inbound.message().await.unwrap_err().code(),
        tonic::Code::ResourceExhausted
    );
    assert!(std::fs::read_to_string(fixture.0.join("events.jsonl"))
        .unwrap()
        .is_empty());
    drop((sender, inbound));
    let (sender, mut inbound) = open(&mut client).await;
    let mut minimal = request_headers("unused", "allow", true);
    if let Some(processing_request::Request::RequestHeaders(head)) = &mut minimal.request {
        head.headers
            .as_mut()
            .unwrap()
            .headers
            .retain(|header| header.key.starts_with(':'));
    }
    exchange(&sender, &mut inbound, minimal).await;
    finish_empty_response(&sender, &mut inbound).await;
    drop((sender, inbound, client));
    stop(&mut child).await;
    assert_eq!(events(&fixture).last().unwrap()["cleanup_reason"], "normal");
}

#[tokio::test]
async fn configured_native_response_reject_terminates_the_rpc_under_safe_mode() {
    let fixture = Fixture::new();
    let mut child = configured(&fixture, concat!(
        "SecRuleEngine On\nSecRequestBodyAccess On\nSecResponseBodyAccess On\n",
        "SecResponseBodyMimeType text/plain\nSecResponseBodyLimit 8\nSecResponseBodyLimitAction Reject\n"
    ), "safe", "").spawn().unwrap();
    let address = ready(&mut child).await;
    let mut client = ExternalProcessorClient::connect(address).await.unwrap();
    let (sender, mut inbound) = open(&mut client).await;
    exchange(
        &sender,
        &mut inbound,
        request_headers("native-response-reject", "allow", true),
    )
    .await;
    exchange(
        &sender,
        &mut inbound,
        event(processing_request::Request::ResponseHeaders(headers(
            &[(":status", "200"), ("content-type", "text/plain")],
            false,
        ))),
    )
    .await;
    sender
        .send(event(processing_request::Request::ResponseBody(body(
            b"abcdefghijklmnop",
        ))))
        .await
        .unwrap();
    assert_eq!(
        inbound.message().await.unwrap_err().code(),
        tonic::Code::FailedPrecondition
    );
    drop((sender, inbound, client));
    stop(&mut child).await;
    let rows = events(&fixture);
    assert!(rows
        .iter()
        .any(|row| row["phase"] == "response_body" && row["action"] == "deny"));
    assert!(!rows.iter().any(|row| row["action"] == "log_only"));
}

#[tokio::test]
async fn native_request_reject_keeps_the_canonical_body_eos_boundary() {
    let fixture = Fixture::new();
    let mut child = configured(
        &fixture,
        concat!(
        "SecRuleEngine On\nSecRequestBodyAccess On\n",
        "SecRequestBodyLimit 8\nSecRequestBodyNoFilesLimit 8\nSecRequestBodyLimitAction Reject\n"
    ),
        "off",
        "",
    )
    .spawn()
    .unwrap();
    let address = ready(&mut child).await;
    let mut client = ExternalProcessorClient::connect(address).await.unwrap();
    let (sender, mut inbound) = open(&mut client).await;
    exchange(
        &sender,
        &mut inbound,
        request_headers("native-request-reject", "allow", false),
    )
    .await;
    let mut chunk = body(b"abcdefghijklmnop");
    chunk.end_of_stream = false;
    assert!(matches!(
        exchange(
            &sender,
            &mut inbound,
            event(processing_request::Request::RequestBody(chunk))
        )
        .await,
        processing_response::Response::RequestBody(_)
    ));
    assert!(!std::fs::read_to_string(fixture.0.join("events.jsonl"))
        .unwrap()
        .contains("transaction_cleanup"));
    assert_blocked(
        exchange(
            &sender,
            &mut inbound,
            event(processing_request::Request::RequestBody(body(b""))),
        )
        .await,
        403,
    );
    assert!(inbound.message().await.unwrap().is_none());
    drop((sender, inbound, client));
    stop(&mut child).await;
    let rows = events(&fixture);
    assert_eq!(rows.last().unwrap()["cleanup_reason"], "transaction_error");
    assert!(rows.iter().any(|row| row["body_limit_outcome"] == "reject"));
    assert!(!rows
        .iter()
        .any(|row| row["event"] == "protocol_error" || row["event"] == "connector_error"));
}

#[tokio::test]
async fn configured_strict_late_rule_stops_the_rpc_without_claiming_a_physical_abort() {
    let fixture = Fixture::new();
    let mut child = configured(&fixture, concat!(
        "SecRuleEngine On\nSecRequestBodyAccess On\nSecResponseBodyAccess On\nSecResponseBodyMimeType text/plain\n",
        "SecRule RESPONSE_BODY \"@contains late marker\" \"id:9404,phase:4,deny,status:403\"\n"
    ), "strict", "").spawn().unwrap();
    let address = ready(&mut child).await;
    let mut client = ExternalProcessorClient::connect(address).await.unwrap();
    let (sender, mut inbound) = open(&mut client).await;
    exchange(
        &sender,
        &mut inbound,
        request_headers("strict-native-rule", "allow", true),
    )
    .await;
    exchange(
        &sender,
        &mut inbound,
        event(processing_request::Request::ResponseHeaders(headers(
            &[(":status", "200"), ("content-type", "text/plain")],
            false,
        ))),
    )
    .await;
    sender
        .send(event(processing_request::Request::ResponseBody(body(
            b"late marker",
        ))))
        .await
        .unwrap();
    assert_eq!(
        inbound.message().await.unwrap_err().code(),
        tonic::Code::Aborted
    );
    drop((sender, inbound, client));
    stop(&mut child).await;
    let rows = events(&fixture);
    assert!(rows.iter().any(|row| row["rule_id"] == "9404"));
    assert!(!rows
        .iter()
        .any(|row| row["event"] == "host_action" || row["connection_aborted"] == true));
}

#[tokio::test]
async fn observability_mode_finishes_native_state_once_without_sending_a_deny() {
    let fixture = Fixture::new();
    let mut child = configured(&fixture,
        "SecRuleEngine On\nSecRule REQUEST_HEADERS:X-Connector-Test \"@streq deny\" \"id:9401,phase:1,deny,status:403\"\n",
        "off", "").spawn().unwrap();
    let address = ready(&mut child).await;
    let mut client = ExternalProcessorClient::connect(address).await.unwrap();
    let (sender, mut inbound) = open(&mut client).await;
    let mut message = request_headers("native-observed", "deny", true);
    message.observability_mode = true;
    sender.send(message).await.unwrap();
    drop(sender);
    assert!(inbound.message().await.unwrap().is_none());
    drop((inbound, client));
    stop(&mut child).await;
    let rows = events(&fixture);
    assert!(rows.iter().any(|row| row["rule_id"] == "9401"));
    assert!(!rows.iter().any(|row| row["event"] == "host_action"));
}

#[tokio::test]
async fn safe_late_rule_keeps_rpc_continue_after_completed_native_phase4() {
    let fixture = Fixture::new();
    let mut child = configured(&fixture, concat!(
        "SecRuleEngine On\nSecRequestBodyAccess On\nSecResponseBodyAccess On\nSecResponseBodyMimeType text/plain\n",
        "SecRule RESPONSE_BODY \"@contains late marker\" \"id:9404,phase:4,deny,status:403\"\n"
    ), "safe", "").spawn().unwrap();
    let address = ready(&mut child).await;
    let mut client = ExternalProcessorClient::connect(address).await.unwrap();
    let (sender, mut inbound) = open(&mut client).await;
    exchange(
        &sender,
        &mut inbound,
        request_headers("safe-native-rule", "allow", true),
    )
    .await;
    exchange(
        &sender,
        &mut inbound,
        event(processing_request::Request::ResponseHeaders(headers(
            &[(":status", "200"), ("content-type", "text/plain")],
            false,
        ))),
    )
    .await;
    assert!(matches!(
        exchange(
            &sender,
            &mut inbound,
            event(processing_request::Request::ResponseBody(body(
                b"late marker"
            )))
        )
        .await,
        processing_response::Response::ResponseBody(_)
    ));
    assert!(inbound.message().await.unwrap().is_none());
    drop((sender, inbound, client));
    stop(&mut child).await;
    let rows = events(&fixture);
    assert!(rows.iter().any(|row| row["rule_id"] == "9404"));
    assert!(!rows
        .iter()
        .any(|row| row["event"] == "host_action" || row["connection_aborted"] == true));
}

#[tokio::test]
async fn idle_rpc_timeout_reaches_the_original_native_transaction() {
    let fixture = Fixture::new();
    let mut command = configured(&fixture, "SecRuleEngine On\n", "off", "");
    command.env("ENGVOYEXT_PROC_STREAM_IDLE_TIMEOUT_MS", "150");
    let mut child = command.spawn().unwrap();
    let address = ready(&mut child).await;
    let mut client = ExternalProcessorClient::connect(address).await.unwrap();
    let (sender, mut inbound) = open(&mut client).await;
    exchange(
        &sender,
        &mut inbound,
        request_headers("native-idle-timeout", "allow", false),
    )
    .await;
    assert_eq!(
        inbound.message().await.unwrap_err().code(),
        tonic::Code::DeadlineExceeded
    );
    drop((sender, inbound, client));
    stop(&mut child).await;
    let rows = events(&fixture);
    assert!(rows.iter().any(|row| row["event"] == "engine_timeout"));
    assert_eq!(rows.last().unwrap()["cleanup_reason"], "transaction_error");
    assert!(rows
        .iter()
        .all(|row| row["client_disconnected"] == false && row["upstream_disconnected"] == false));
}

#[tokio::test]
async fn actual_configuration_refuses_a_nonstreaming_response_body_mode() {
    let fixture = Fixture::new();
    let mut command = configured(&fixture, "SecRuleEngine On\n", "off", "");
    let path = fixture.0.join("runtime.conf");
    let content = std::fs::read_to_string(&path).unwrap().replace(
        "response_body_mode=streaming",
        "response_body_mode=buffered",
    );
    std::fs::write(path, content).unwrap();
    let output = tokio::time::timeout(Duration::from_secs(10), command.output())
        .await
        .unwrap()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("streaming response bodies"));
    assert!(!stderr.contains("serving ext_proc on"));
}

#[tokio::test]
async fn composite_grpc_keeps_one_runtime_transaction_across_authorization_and_response() {
    use envoy_types::pb::envoy::{
        config::core::v3::{address, socket_address, Address, Metadata, SocketAddress},
        service::auth::v3::{
            attribute_context::{self, Peer},
            authorization_client::AuthorizationClient,
            AttributeContext, CheckRequest,
        },
    };
    fn peer(ip: &str, port: u32) -> Peer {
        let mut endpoint = SocketAddress::default();
        endpoint.address = ip.to_owned();
        endpoint.port_specifier = Some(socket_address::PortSpecifier::PortValue(port));
        let mut address = Address::default();
        address.address = Some(address::Address::SocketAddress(endpoint));
        let mut peer = Peer::default();
        peer.address = Some(address);
        peer
    }
    let fixture = Fixture::new();
    let mut command = configured(&fixture, "SecRuleEngine On\n", "off", "");
    command.env("ENGVOYEXT_PROC_COMPOSITE", "1");
    let mut child = command.spawn().unwrap();
    let address = ready(&mut child).await;
    let mut authorization = AuthorizationClient::connect(address.clone()).await.unwrap();
    let mut client = ExternalProcessorClient::connect(address).await.unwrap();
    let mut http = attribute_context::HttpRequest::default();
    http.method = "GET".to_owned();
    http.path = "/native-composite".to_owned();
    http.host = "example.test".to_owned();
    http.scheme = "http".to_owned();
    http.protocol = "HTTP/1.1".to_owned();
    http.headers
        .insert("x-request-id".to_owned(), "native-composite-id".to_owned());
    let mut request = attribute_context::Request::default();
    request.http = Some(http);
    let mut attributes = AttributeContext::default();
    attributes.request = Some(request);
    attributes.source = Some(peer("192.0.2.10", 41000));
    attributes.destination = Some(peer("192.0.2.20", 8080));
    let mut check = CheckRequest::default();
    check.attributes = Some(attributes);
    let checked = authorization.check(check).await.unwrap().into_inner();
    assert_eq!(checked.status.unwrap().code, 0);
    let association = checked.dynamic_metadata.unwrap();
    let mut metadata = Metadata::default();
    metadata.filter_metadata.insert(
        modsecurity_connector_envoy_ext_proc::authz::METADATA_NAMESPACE.to_owned(),
        association,
    );
    let mut first = event(processing_request::Request::ResponseHeaders(headers(
        &[(":status", "200")],
        true,
    )));
    first.metadata_context = Some(metadata);
    // Composite admission needs the first response metadata before it can
    // return stream headers. Queue it before awaiting the streaming RPC.
    let (sender, receiver) = mpsc::channel(1);
    sender.send(first).await.unwrap();
    let mut inbound = client
        .process(ReceiverStream::new(receiver))
        .await
        .unwrap()
        .into_inner();
    assert!(matches!(
        inbound.message().await.unwrap().unwrap().response,
        Some(processing_response::Response::ResponseHeaders(_))
    ));
    assert!(inbound.message().await.unwrap().is_none());
    drop((sender, inbound, client, authorization));
    stop(&mut child).await;
    let rows = events(&fixture);
    assert_eq!(rows.len(), 5);
    assert!(rows
        .iter()
        .all(|row| row["transaction_id"] == "native-composite-id"));
    assert_eq!(rows.last().unwrap()["cleanup_reason"], "normal");
}

#[tokio::test]
async fn configured_buffered_request_keeps_native_phase2_enforcement() {
    use envoy_types::pb::envoy::{
        extensions::filters::http::ext_proc::v3::processing_mode::BodySendMode,
        service::ext_proc::v3::ProtocolConfiguration,
    };
    let fixture = Fixture::new();
    let mut command = configured(
        &fixture,
        concat!(
            "SecRuleEngine On\nSecRequestBodyAccess On\n",
            "SecRule ARGS_POST:probe \"@streq body-deny\" \"id:9402,phase:2,deny,status:403\"\n"
        ),
        "off",
        "",
    );
    let path = fixture.0.join("runtime.conf");
    let content = std::fs::read_to_string(&path)
        .unwrap()
        .replace("request_body_mode=streaming", "request_body_mode=buffered");
    std::fs::write(path, content).unwrap();
    let mut child = command.spawn().unwrap();
    let address = ready(&mut child).await;
    let mut client = ExternalProcessorClient::connect(address).await.unwrap();
    let (sender, mut inbound) = open(&mut client).await;
    let mut head = request_headers("native-buffered-request", "allow", false);
    let mut protocol = ProtocolConfiguration::default();
    protocol.request_body_mode = BodySendMode::Buffered as i32;
    protocol.response_body_mode = BodySendMode::Streamed as i32;
    head.protocol_config = Some(protocol);
    exchange(&sender, &mut inbound, head).await;
    assert_blocked(
        exchange(
            &sender,
            &mut inbound,
            event(processing_request::Request::RequestBody(body(
                b"probe=body-deny",
            ))),
        )
        .await,
        403,
    );
    assert!(inbound.message().await.unwrap().is_none());
    drop((sender, inbound, client));
    stop(&mut child).await;
    let rows = events(&fixture);
    assert!(rows.iter().any(|row| row["rule_id"] == "9402"));
    assert_eq!(rows.last().unwrap()["cleanup_reason"], "normal");
}
