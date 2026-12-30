// SPDX-License-Identifier: Apache-2.0
//! Actual MSE1 executable/SDK tests. Wire OUTCOME is coordination, not host proof.
#![cfg(feature = "native-engine")]
#![forbid(unsafe_code)]

use modsecurity_connector_traefik::engine_request::{
    ClientError, Header as RequestHeader, RemoteError, RequestClient, RequestDecision, RequestHead,
};
use modsecurity_connector_traefik::engine_wire::{read_frame, write_frame, Frame};
use std::{
    fs::{self, DirBuilder, File},
    io::Read,
    os::unix::{fs::DirBuilderExt, net::UnixStream},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
    thread::sleep,
    time::{Duration, Instant},
};

const RULES: &str = concat!(
    "SecRuleEngine On\nSecRequestBodyAccess On\nSecResponseBodyAccess On\n",
    "SecResponseBodyMimeType text/plain\n",
    "SecRule REQUEST_HEADERS:X-Rust-Phase \"@streq 1\" \"id:9001,phase:1,deny,status:403\"\n",
    "SecRule ARGS:marker \"@streq rust-phase-2\" \"id:9002,phase:2,deny,status:403\"\n",
    "SecRule RESPONSE_HEADERS:X-Rust-Phase \"@streq 3\" \"id:9003,phase:3,deny,status:403\"\n",
    "SecRule RESPONSE_BODY \"@contains rust-phase-4\" \"id:9004,phase:4,deny,status:403\"\n",
);

struct Service {
    child: Child,
    root: PathBuf,
    socket: PathBuf,
}

impl Service {
    fn start(settings: &str, rules: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "me-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        DirBuilder::new().mode(0o700).create(&root).unwrap();
        let socket = root.join("e.sock");
        let rules_path = root.join("rules.conf");
        fs::write(&rules_path, rules).unwrap();
        let config = root.join("runtime.conf");
        fs::write(
            &config,
            format!(
                "enabled=on\nrules_file={}\n{settings}\n",
                rules_path.display()
            ),
        )
        .unwrap();
        let child = Command::new(env!("CARGO_BIN_EXE_traefik_engine_service"))
            .args(["--serve", "--config"])
            .arg(config)
            .arg("--socket")
            .arg(&socket)
            .args(["--max-connections", "1", "--run-id", "mse1-native-fixture"])
            .env_remove("TRAEFIK_ENGINE_RULES_FILE")
            .env_remove("TRAEFIK_ENGINE_SOCKET")
            .env_remove("TRAEFIK_ENGINE_PHASE4_MODE")
            .stdin(Stdio::null())
            .stdout(File::create(root.join("stdout")).unwrap())
            .stderr(File::create(root.join("stderr")).unwrap())
            .spawn()
            .unwrap();
        let mut service = Self {
            child,
            root,
            socket,
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        // bind() creates the socket path before listen() completes. Observe
        // the executable's post-listen readiness marker without consuming its
        // single admitted connection with a disposable readiness probe.
        while !service.socket.exists()
            || !fs::read_to_string(service.root.join("stdout")).is_ok_and(|output| {
                output
                    .lines()
                    .any(|line| line == "traefik_engine_service=ready")
            })
        {
            assert!(
                service.child.try_wait().unwrap().is_none(),
                "service startup"
            );
            assert!(Instant::now() < deadline, "service readiness deadline");
            sleep(Duration::from_millis(2));
        }
        service
    }

    fn connect(&self) -> UnixStream {
        let stream = UnixStream::connect(&self.socket).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        stream
    }

    fn stopped(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                assert!(status.success(), "service normal exit");
                break;
            }
            assert!(Instant::now() < deadline, "service cleanup deadline");
            sleep(Duration::from_millis(2));
        }
        assert!(!self.socket.exists());
        let stdout = fs::read_to_string(self.root.join("stdout")).unwrap();
        assert!(stdout.contains("traefik_engine_service=ready\n"));
        assert!(stdout.contains("\"run_id\":\"mse1-native-fixture\""));
        assert!(stdout.contains("\"runtime_values_observed\":true"));
        assert!(stdout.contains("\"full_effective_config_attested\":false"));
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn text(output: &mut Vec<u8>, value: &str) {
    output.extend_from_slice(&u16::try_from(value.len()).unwrap().to_be_bytes());
    output.extend_from_slice(value.as_bytes());
}

fn headers(output: &mut Vec<u8>, phase: &str, response: bool) {
    output.extend_from_slice(&3u16.to_be_bytes());
    for (name, value) in [
        ("host", "example.test"),
        (
            "content-type",
            if response {
                "text/plain"
            } else {
                "application/x-www-form-urlencoded"
            },
        ),
        ("x-rust-phase", phase),
    ] {
        text(output, name);
        text(output, value);
    }
}

fn begin(phase: &str) -> Vec<u8> {
    let mut payload = Vec::new();
    for value in ["POST", "/mse1", "HTTP/1.1", "example.test", "127.0.0.1"] {
        text(&mut payload, value);
    }
    payload.extend_from_slice(&12345u16.to_be_bytes());
    text(&mut payload, "127.0.0.1");
    payload.extend_from_slice(&80u16.to_be_bytes());
    text(&mut payload, "mse1-host-request");
    headers(&mut payload, phase, false);
    payload
}

fn response(phase: &str) -> Vec<u8> {
    let mut payload = 200u16.to_be_bytes().to_vec();
    text(&mut payload, "HTTP/1.1");
    headers(&mut payload, phase, true);
    payload
}

fn command(stream: &mut UnixStream, opcode: u8, payload: &[u8], code: u8, action: u8) -> Frame {
    write_frame(stream, opcode, payload).unwrap();
    let result = read_frame(stream).unwrap().expect("RESULT before EOF");
    assert_eq!(result.opcode, 128);
    assert!(result.payload.len() >= 14);
    assert_eq!(&result.payload[..3], &[opcode, code, action]);
    let strings: usize = [8, 10, 12]
        .iter()
        .map(|&offset| {
            usize::from(u16::from_be_bytes([
                result.payload[offset],
                result.payload[offset + 1],
            ]))
        })
        .sum();
    assert_eq!(result.payload.len(), 14 + strings);
    result
}

fn finish(stream: &mut UnixStream) {
    let finished = command(stream, 8, &[], 0, 0);
    assert_ne!(finished.payload[7] & (1 << 5), 0);
    let destroyed = command(stream, 9, &[], 0, 0);
    assert_ne!(destroyed.payload[7] & (1 << 6), 0);
    assert_eq!(&destroyed.payload[8..10], &[0, 0]);
    assert!(read_frame(stream).unwrap().is_none());
}

fn early_outcome(stream: &mut UnixStream) {
    command(stream, 10, &[2, 1, 1, 147], 0, 2);
    finish(stream);
}

fn native_phase(phase: u8) {
    let mut service = Service::start(
        "request_body_mode=streaming\nresponse_body_mode=streaming",
        RULES,
    );
    let mut stream = service.connect();
    command(
        &mut stream,
        1,
        &begin(if phase == 1 { "1" } else { "0" }),
        0,
        if phase == 1 { 2 } else { 0 },
    );
    if phase == 1 {
        early_outcome(&mut stream);
    } else {
        command(
            &mut stream,
            2,
            if phase == 2 {
                b"marker=rust-phase-2"
            } else {
                b"marker=ordinary"
            },
            0,
            0,
        );
        command(&mut stream, 3, &[], 0, if phase == 2 { 2 } else { 0 });
        if phase == 2 {
            early_outcome(&mut stream);
        } else {
            command(
                &mut stream,
                4,
                &response(if phase == 3 { "3" } else { "0" }),
                0,
                if phase == 3 { 2 } else { 0 },
            );
            if phase == 3 {
                early_outcome(&mut stream);
            } else {
                command(
                    &mut stream,
                    5,
                    if phase == 4 {
                        b"rust-phase-4"
                    } else {
                        b"ordinary response"
                    },
                    0,
                    0,
                );
                command(&mut stream, 6, &[], 0, if phase == 4 { 2 } else { 0 });
                if phase == 4 {
                    early_outcome(&mut stream);
                } else {
                    finish(&mut stream);
                }
            }
        }
    }
    drop(stream);
    service.stopped();
}

#[test]
fn actual_native_allow_finishes_destroys_and_exits_at_the_connection_quota() {
    native_phase(0);
}
#[test]
fn actual_native_p1_deny_uses_shared_outcome_and_cleanup() {
    native_phase(1);
}
#[test]
fn actual_native_p2_deny_uses_shared_stream_eos() {
    native_phase(2);
}
#[test]
fn actual_native_p3_deny_uses_shared_response_headers() {
    native_phase(3);
}
#[test]
fn actual_native_p4_deny_before_commit_keeps_its_status() {
    native_phase(4);
}

fn late_outcome(mode: &str, action: u8, applied: u8) {
    let mut service = Service::start(
        &format!("request_body_mode=streaming\nresponse_body_mode=streaming\nphase4_mode={mode}"),
        RULES,
    );
    let mut stream = service.connect();
    command(&mut stream, 1, &begin("0"), 0, 0);
    command(&mut stream, 3, &[], 0, 0);
    command(&mut stream, 4, &response("0"), 0, 0);
    command(&mut stream, 7, &[1, 1], 0, 0);
    command(&mut stream, 5, b"rust-phase-4", 0, 0);
    command(&mut stream, 6, &[], 0, 2);
    let acknowledged = command(&mut stream, 10, &[action, applied, 0, 200], 0, action);
    assert_ne!(acknowledged.payload[7] & (1 << 1), 0);
    finish(&mut stream);
    drop(stream);
    service.stopped();
}

#[test]
fn safe_late_rule_accepts_the_log_only_acknowledgement() {
    late_outcome("safe", 1, 0);
}
#[test]
fn strict_late_http1_rule_accepts_the_abort_acknowledgement() {
    late_outcome("strict", 5, 1);
}

#[test]
fn configured_no_body_modes_keep_the_eos_lifecycle() {
    let mut service = Service::start("request_body_mode=none\nresponse_body_mode=none", RULES);
    let mut stream = service.connect();
    command(&mut stream, 1, &begin("0"), 0, 0);
    command(&mut stream, 3, &[], 0, 0);
    command(&mut stream, 4, &response("0"), 0, 0);
    command(&mut stream, 6, &[], 0, 0);
    finish(&mut stream);
    drop(stream);
    service.stopped();
}

#[test]
fn actual_runtime_header_budget_returns_a_terminal_limit_result() {
    let mut service = Service::start("max_header_count=1", RULES);
    let mut stream = service.connect();
    command(&mut stream, 1, &begin("0"), 4, 0);
    assert!(read_frame(&mut stream).unwrap().is_none());
    drop(stream);
    service.stopped();
}

#[test]
fn committed_native_body_rejection_is_a_terminal_failure_under_safe_mode() {
    let mut service = Service::start("request_body_mode=streaming\nresponse_body_mode=streaming\nphase4_mode=safe", concat!(
        "SecRuleEngine On\nSecRequestBodyAccess On\nSecResponseBodyAccess On\n",
        "SecResponseBodyMimeType text/plain\nSecResponseBodyLimit 8\nSecResponseBodyLimitAction Reject\n"
    ));
    let mut stream = service.connect();
    command(&mut stream, 1, &begin("0"), 0, 0);
    command(&mut stream, 3, &[], 0, 0);
    command(&mut stream, 4, &response("0"), 0, 0);
    command(&mut stream, 7, &[1, 1], 0, 0);
    command(&mut stream, 5, b"abcdefghijklmnop", 0, 0);
    command(&mut stream, 6, &[], 3, 0);
    let mut end = [0; 1];
    assert_eq!(stream.read(&mut end).unwrap(), 0);
    drop(stream);
    service.stopped();
}

fn client_native_phase(phase: u8) {
    let mut service = Service::start(
        "request_body_mode=streaming\nresponse_body_mode=streaming",
        RULES,
    );
    let headers = [
        RequestHeader {
            name: b"host",
            value: b"example.test",
        },
        RequestHeader {
            name: b"content-type",
            value: b"application/x-www-form-urlencoded",
        },
        RequestHeader {
            name: b"x-rust-phase",
            value: if phase == 1 { b"1" } else { b"0" },
        },
    ];
    let head = RequestHead {
        method: "POST",
        uri: "/mse1",
        http_version: "HTTP/1.1",
        hostname: "example.test",
        client_address: "127.0.0.1",
        client_port: 12345,
        server_address: "127.0.0.1",
        server_port: 80,
        host_request_id: "mse1-client-host-request",
        headers: &headers,
    };
    let mut client = RequestClient::new(service.connect());
    let begin = client.begin(&head).unwrap();
    let id = client.transaction_id().unwrap().to_owned();
    if phase == 1 {
        assert_eq!(begin, RequestDecision::Deny { status: 403 });
        assert_eq!(client.end_request(), Err(ClientError::InvalidState));
    } else {
        assert_eq!(begin, RequestDecision::Allow);
        assert_eq!(
            client.append_chunk(if phase == 2 {
                b"marker=rust-phase-2"
            } else {
                b"marker=ordinary"
            }),
            Ok(RequestDecision::Allow)
        );
        assert_eq!(
            client.end_request(),
            Ok(if phase == 2 {
                RequestDecision::Deny { status: 403 }
            } else {
                RequestDecision::Allow
            })
        );
    }
    let handoff = client.handoff().unwrap();
    assert!(
        handoff.transaction_id() == id,
        "original native identity at handoff"
    );
    assert_eq!(handoff.intervention_pending(), phase != 0);
    let mut stream = handoff.into_transport();
    if phase == 0 {
        // Continue the original native transaction through P3/P4 and normal
        // finish/destroy. The request client has not ended it at request EOS.
        let response_result = command(&mut stream, 4, &response("0"), 0, 0);
        let id_len = usize::from(u16::from_be_bytes([
            response_result.payload[8],
            response_result.payload[9],
        ]));
        assert!(
            &response_result.payload[14..14 + id_len] == id.as_bytes(),
            "original native identity in response phase"
        );
        command(&mut stream, 5, b"ordinary response", 0, 0);
        command(&mut stream, 6, &[], 0, 0);
        finish(&mut stream);
    } else {
        // Coordination-only fixture acknowledgement: no actual Traefik host
        // decision or physical HTTP transport action is claimed by this test.
        early_outcome(&mut stream);
    }
    drop(stream);
    service.stopped();
}

#[test]
fn request_client_native_allow_preserves_transaction_for_response_and_cleanup() {
    client_native_phase(0);
}

#[test]
fn request_client_native_p1_deny_hands_off_pending_outcome() {
    client_native_phase(1);
}

#[test]
fn request_client_native_p2_deny_waits_for_eos_and_hands_off_pending_outcome() {
    client_native_phase(2);
}

#[test]
fn request_client_native_limit_is_a_terminal_remote_error() {
    let mut service = Service::start("max_header_count=1", RULES);
    let headers = [
        RequestHeader {
            name: b"host",
            value: b"example.test",
        },
        RequestHeader {
            name: b"content-type",
            value: b"text/plain",
        },
    ];
    let head = RequestHead {
        method: "POST",
        uri: "/mse1",
        http_version: "HTTP/1.1",
        hostname: "example.test",
        client_address: "127.0.0.1",
        client_port: 12345,
        server_address: "127.0.0.1",
        server_port: 80,
        host_request_id: "mse1-client-host-request",
        headers: &headers,
    };
    let mut client = RequestClient::new(service.connect());
    assert_eq!(
        client.begin(&head),
        Err(ClientError::Remote(RemoteError::Limit))
    );
    assert_eq!(client.end_request(), Err(ClientError::InvalidState));
    assert!(matches!(client.handoff(), Err(ClientError::InvalidState)));
    service.stopped();
}

fn client_no_body(deny: bool) {
    let rules = if deny {
        format!(
            "{RULES}SecRule REQUEST_METHOD \"@streq POST\" \"id:9005,phase:2,deny,status:403\"\n"
        )
    } else {
        RULES.to_owned()
    };
    let mut service = Service::start("request_body_mode=none\nresponse_body_mode=none", &rules);
    let head = RequestHead {
        method: "POST",
        uri: "/mse1",
        http_version: "HTTP/1.1",
        hostname: "example.test",
        client_address: "127.0.0.1",
        client_port: 12345,
        server_address: "127.0.0.1",
        server_port: 80,
        host_request_id: "mse1-no-body-client",
        headers: &[],
    };
    let mut client = RequestClient::new(service.connect());
    assert_eq!(
        client.begin(&head),
        Ok(if deny {
            RequestDecision::Deny { status: 403 }
        } else {
            RequestDecision::Allow
        })
    );
    let id = client.transaction_id().unwrap().to_owned();
    assert_eq!(
        client.append_chunk(b"unavailable"),
        Err(ClientError::InvalidState)
    );
    if deny {
        assert_eq!(client.end_request(), Err(ClientError::InvalidState));
    } else {
        assert_eq!(client.end_request(), Ok(RequestDecision::Allow));
    }
    let handoff = client.handoff().unwrap();
    assert!(
        handoff.transaction_id() == id,
        "original no-body native identity at handoff"
    );
    assert_eq!(handoff.intervention_pending(), deny);
    let mut stream = handoff.into_transport();
    if deny {
        // The next owner retains the pending Deny while acknowledging the
        // explicit MSE1 no-body EOS; the ACK is not a changed WAF decision.
        let ack = command(&mut stream, 3, &[], 0, 0);
        assert_ne!(ack.payload[7] & 4, 0);
        early_outcome(&mut stream);
    } else {
        let response_result = command(&mut stream, 4, &response("0"), 0, 0);
        let id_len = usize::from(u16::from_be_bytes([
            response_result.payload[8],
            response_result.payload[9],
        ]));
        assert!(
            &response_result.payload[14..14 + id_len] == id.as_bytes(),
            "original no-body native response identity"
        );
        command(&mut stream, 6, &[], 0, 0);
        finish(&mut stream);
    }
    drop(stream);
    service.stopped();
}

#[test]
fn request_client_native_no_body_allow_requires_wire_eos_and_preserves_response() {
    client_no_body(false);
}

#[test]
fn request_client_native_no_body_p2_deny_keeps_pending_outcome_through_wire_eos() {
    client_no_body(true);
}
