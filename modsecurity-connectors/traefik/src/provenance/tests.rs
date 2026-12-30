// SPDX-License-Identifier: Apache-2.0
//! Functional MTP1 ownership checks on real local Unix sockets.

use super::*;
use modsecurity_connector_native_engine::NativeOps;
use modsecurity_core::headers::Header;
use std::{
    fs::{self, DirBuilder},
    io::Write,
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};

type Controller<'s, 'r> = Provenance<'s, 'r, NativeOps>;

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "mtp-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        DirBuilder::new().mode(0o700).create(&path).unwrap();
        Self(path)
    }
    fn socket(&self) -> PathBuf {
        self.0.join("private.sock")
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

struct Wiped<const N: usize>([u8; N]);
impl<const N: usize> Drop for Wiped<N> {
    fn drop(&mut self) {
        memory::secure_zero(&mut self.0);
    }
}

fn receive<const N: usize>(server: &Controller<'_, '_>, client: &mut UnixStream) -> Wiped<N> {
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut result = Wiped([0; N]);
    let mut used = 0;
    while used < N {
        server.poll().unwrap();
        match client.read(&mut result.0[used..]) {
            Ok(0) => panic!("private control session closed before its reply"),
            Ok(size) => used += size,
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                assert!(Instant::now() < deadline, "private reply deadline");
                std::thread::sleep(Duration::from_millis(1));
            }
            Err(_) => panic!("private reply read failed"),
        }
    }
    result
}

fn connect(path: &Path) -> UnixStream {
    let stream = UnixStream::connect(path).unwrap();
    stream.set_nonblocking(true).unwrap();
    stream
}

fn reserve(server: &Controller<'_, '_>, path: &Path, case: &str) -> (UnixStream, ResponseHandle) {
    let mut client = connect(path);
    let frame = wire::encode_reservation(&wire::Metadata {
        run_id: "mtp-run",
        transport_case_id: case,
        connection_id: "private-connection",
        connection_reused: false,
    })
    .unwrap();
    client.write_all(frame.as_bytes()).unwrap();
    let reply = receive::<77>(server, &mut client);
    let token = wire::decode_reservation_result(&reply.0).unwrap();
    let token = ResponseHandle::try_from(std::str::from_utf8(token).unwrap()).unwrap();
    (client, token)
}

fn headers(token: &ResponseHandle) -> [Header<'_>; 1] {
    [Header {
        name: b"x-msconnector-trusted-reservation",
        value: Some(token.as_str().as_bytes()),
    }]
}

fn expect_closed(server: &Controller<'_, '_>, client: &mut UnixStream) {
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut byte = [0];
    loop {
        server.poll().unwrap();
        match client.read(&mut byte) {
            Ok(0) => break,
            Ok(_) => panic!("unexpected private control output"),
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                assert!(Instant::now() < deadline, "private close deadline");
                std::thread::sleep(Duration::from_millis(1));
            }
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted
                ) =>
            {
                break
            }
            Err(_) => panic!("private control close failed"),
        }
    }
    memory::secure_zero(&mut byte);
}

#[test]
fn terminal_reply_requires_one_claim_completion_and_query() {
    let scratch = Scratch::new();
    let registry = CompanionRegistry::<NativeOps>::new();
    let mut server = Provenance::bind(&registry, &scratch.socket()).unwrap();
    let (mut client, token) = reserve(&server, &scratch.socket(), "terminal");
    let selected = headers(&token);
    let request = Request {
        headers: &selected,
        ..Request::new()
    };
    assert!(server.complete(&request, 403, None).is_err());
    let duplicate = [selected[0], selected[0]];
    assert!(server
        .claim(&Request {
            headers: &duplicate,
            ..request
        })
        .is_err());
    assert!(server.claim(&Request::new()).is_err());
    let wrong = [Header {
        name: TOKEN_HEADER.as_bytes(),
        value: Some(&[b'0'; 64]),
    }];
    assert!(server
        .claim(&Request {
            headers: &wrong,
            ..request
        })
        .is_err());
    let metadata = server.claim(&request).unwrap();
    assert!(metadata.run_id.as_str() == "mtp-run");
    assert!(metadata.transport_case_id.as_str() == "terminal");
    assert!(metadata.connection_id.as_str() == "private-connection");
    assert!(!metadata.connection_reused);
    assert!(server.claim(&request).is_err());
    assert!(server.complete(&request, 600, None).is_err());
    assert!(server.complete(&request, 403, Some("invalid")).is_err());
    assert!(server.complete(&request, 403, None).is_ok());
    assert!(server.complete(&request, 403, None).is_err());
    client
        .write_all(wire::encode_query().unwrap().as_bytes())
        .unwrap();
    let response = receive::<79>(&server, &mut client);
    let reply = wire::decode_completion(&response.0).unwrap();
    assert_eq!(reply.status, 403);
    assert!(reply.handle.is_none());
    assert_eq!(registry.stats().unwrap().occupied, 0);
    assert_eq!(server.poll().unwrap().occupied, 1);
    client
        .write_all(wire::encode_query().unwrap().as_bytes())
        .unwrap();
    expect_closed(&server, &mut client);
    assert_eq!(server.poll().unwrap().occupied, 0);
    server.stop().unwrap();
    assert!(!scratch.socket().exists());
}

#[test]
fn early_query_and_closed_private_peer_cannot_be_claimed() {
    let scratch = Scratch::new();
    let registry = CompanionRegistry::<NativeOps>::new();
    let server = Provenance::bind(&registry, &scratch.socket()).unwrap();
    let (mut client, token) = reserve(&server, &scratch.socket(), "early");
    client
        .write_all(wire::encode_query().unwrap().as_bytes())
        .unwrap();
    let selected = headers(&token);
    assert!(server
        .claim(&Request {
            headers: &selected,
            ..Request::new()
        })
        .is_err());
    expect_closed(&server, &mut client);
    let (client, token) = reserve(&server, &scratch.socket(), "closed");
    drop(client);
    let selected = headers(&token);
    assert!(server
        .claim(&Request {
            headers: &selected,
            ..Request::new()
        })
        .is_err());
    assert_eq!(server.poll().unwrap().occupied, 0);
}

#[test]
fn closed_or_early_query_after_claim_cannot_be_completed() {
    let scratch = Scratch::new();
    let registry = CompanionRegistry::<NativeOps>::new();
    let server = Provenance::bind(&registry, &scratch.socket()).unwrap();
    for early_query in [true, false] {
        let (mut client, token) = reserve(&server, &scratch.socket(), "claim-peer");
        let selected = headers(&token);
        let request = Request {
            headers: &selected,
            ..Request::new()
        };
        server.claim(&request).unwrap();
        if early_query {
            client
                .write_all(wire::encode_query().unwrap().as_bytes())
                .unwrap();
            assert!(server.complete(&request, 200, None).is_err());
            expect_closed(&server, &mut client);
        } else {
            drop(client);
            assert!(server.complete(&request, 200, None).is_err());
        }
        assert_eq!(server.poll().unwrap().occupied, 0);
    }
}

#[test]
fn partial_reservation_does_not_block_an_independent_session() {
    let scratch = Scratch::new();
    let registry = CompanionRegistry::<NativeOps>::new();
    let server = Provenance::bind(&registry, &scratch.socket()).unwrap();
    let mut partial = connect(&scratch.socket());
    partial.write_all(b"MTP").unwrap();
    assert_eq!(server.poll().unwrap().accepted, 1);
    let (client, token) = reserve(&server, &scratch.socket(), "independent");
    let selected = headers(&token);
    assert!(server
        .claim(&Request {
            headers: &selected,
            ..Request::new()
        })
        .is_ok());
    expect_closed(&server, &mut partial);
    assert_eq!(server.poll().unwrap().occupied, 1);
    drop(client);
    assert_eq!(server.poll().unwrap().occupied, 0);
}

#[test]
fn admission_is_bounded_and_stop_closes_all_sessions() {
    let scratch = Scratch::new();
    let registry = CompanionRegistry::<NativeOps>::new();
    let mut server = Provenance::bind(&registry, &scratch.socket()).unwrap();
    let mut clients = Vec::new();
    // Reserve all slots with complete requests, so their five-second lifetime
    // cannot be confused with the one-second initial input deadline.
    for case in 0..CAPACITY {
        let (client, _) = reserve(&server, &scratch.socket(), &format!("capacity-{case}"));
        clients.push(client);
    }
    let mut excess = connect(&scratch.socket());
    let progress = server.poll().unwrap();
    assert_eq!(progress.occupied, 128);
    assert_eq!(progress.accepted, 0);
    assert_eq!(progress.closed, 1);
    expect_closed(&server, &mut excess);
    drop(clients.pop());
    assert_eq!(server.poll().unwrap().occupied, 127);
    let (client, _) = reserve(&server, &scratch.socket(), "replacement");
    clients.push(client);
    assert_eq!(server.poll().unwrap().occupied, 128);
    server.stop().unwrap();
    assert!(!scratch.socket().exists());
    for mut client in clients {
        let mut byte = [0];
        assert_eq!(client.read(&mut byte).unwrap(), 0);
    }
    assert!(server.poll().is_err());
}

#[test]
fn reservation_expires_while_its_private_connection_stays_open() {
    let scratch = Scratch::new();
    let registry = CompanionRegistry::<NativeOps>::new();
    let server = Provenance::bind(&registry, &scratch.socket()).unwrap();
    let (mut client, token) = reserve(&server, &scratch.socket(), "expiry");
    std::thread::sleep(Duration::from_millis(TTL_MS + 20));
    let selected = headers(&token);
    assert!(server
        .claim(&Request {
            headers: &selected,
            ..Request::new()
        })
        .is_err());
    expect_closed(&server, &mut client);
    assert_eq!(server.poll().unwrap().occupied, 0);
}

#[test]
fn partial_query_has_its_own_deadline_and_publishes_no_completion() {
    let scratch = Scratch::new();
    let registry = CompanionRegistry::<NativeOps>::new();
    let server = Provenance::bind(&registry, &scratch.socket()).unwrap();
    let (mut client, token) = reserve(&server, &scratch.socket(), "partial-query");
    let selected = headers(&token);
    let request = Request {
        headers: &selected,
        ..Request::new()
    };
    server.claim(&request).unwrap();
    server.complete(&request, 403, None).unwrap();
    client.write_all(b"MTP").unwrap();
    expect_closed(&server, &mut client);
    assert_eq!(server.poll().unwrap().occupied, 0);
}

#[test]
fn native_authorization_confirms_the_original_handle_and_revokes_unwritten_replies() {
    use modsecurity_core::{
        decision::{DecisionKind, OwnedDecision},
        request::{Bytes, Endpoint},
        response::Response,
        runtime::{
            connector_runtime::{Runtime, RuntimeConfig},
            http_authorization_service::Service,
        },
        transaction_contract::{
            Profile, PHASE_MASK_P1, PHASE_MASK_P2, PHASE_MASK_P3, PHASE_MASK_P4,
        },
    };

    // This is the only test in this library process that initializes native
    // state. All socket-only tests above have an empty, uninitialized registry.
    let scratch = Scratch::new();
    let rules = scratch.0.join("rules.conf");
    fs::write(&rules, concat!(
        "SecRuleEngine On\nSecRequestBodyAccess On\nSecResponseBodyAccess On\n",
        "SecResponseBodyMimeType text/plain\n",
        "SecRule &REQUEST_HEADERS:X-Msconnector-Trusted-Reservation \"@gt 0\" \"id:9200,phase:1,deny,status:510\"\n",
        "SecRule REQUEST_HEADERS:X-Mtp-Phase \"@streq 1\" \"id:9201,phase:1,deny,status:403\"\n",
        "SecRule ARGS:marker \"@streq phase-2\" \"id:9202,phase:2,deny,status:403\"\n",
        "SecRule RESPONSE_BODY \"@contains phase-4\" \"id:9204,phase:4,deny,status:403\"\n",
    )).unwrap();
    let events_path = scratch.0.join("events.jsonl");
    let configuration = RuntimeConfig::from_pairs(
        "traefik",
        &[
            ("enabled", "on"),
            ("rules_file", rules.to_str().unwrap()),
            ("request_body_mode", "streaming"),
            ("response_body_mode", "streaming"),
            ("event_path", events_path.to_str().unwrap()),
        ],
    )
    .unwrap();
    let mut runtime =
        Runtime::from_configuration(configuration, |_| NativeOps::new("traefik")).unwrap();
    assert!(runtime.set_transaction_profile(Profile {
        profile_id: 7,
        profile_name: Some("mtp-native-test"),
        connector_id: Some("traefik"),
        host_adapter_id: Some("mtp-test-adapter"),
        direct_phase_mask: PHASE_MASK_P1 | PHASE_MASK_P2,
        companion_phase_mask: PHASE_MASK_P3 | PHASE_MASK_P4,
        strict_post_commit_action: 0,
        private_default_binding: 0,
    }));
    let registry = CompanionRegistry::new();
    let server = Provenance::bind(&registry, &scratch.socket()).unwrap();
    let service = Service::new(&runtime, &registry, Some(&server), None).unwrap();
    for (case, phase) in [
        ("native-allow", 0),
        ("native-p1", 1),
        ("native-p2", 2),
        ("native-unwritten", 0),
    ] {
        let (mut client, token) = reserve(&server, &scratch.socket(), case);
        let selected = headers(&token);
        let headers = [
            selected[0],
            Header {
                name: b"Host",
                value: Some(b"example.test"),
            },
            Header {
                name: b"Content-Type",
                value: Some(b"application/x-www-form-urlencoded"),
            },
            Header {
                name: b"X-Mtp-Phase",
                value: Some(if phase == 1 { b"1" } else { b"0" }),
            },
        ];
        let body = if phase == 2 {
            b"marker=phase-2".as_slice()
        } else {
            b"marker=ordinary".as_slice()
        };
        let request = Request {
            method: Some("POST"),
            uri: Some(b"/native-authorization"),
            http_version: Some(b"HTTP/1.1"),
            hostname: Some(b"example.test"),
            client: Endpoint {
                address: Some("127.0.0.1"),
                port: 12345,
            },
            server: Endpoint {
                address: Some("127.0.0.1"),
                port: 8080,
            },
            headers: &headers,
            body: Bytes::Present(body),
        };
        let reply = service.authorize_buffered(&request);
        assert_eq!(reply.status(), if phase == 0 { 200 } else { 403 });
        assert_eq!(reply.error_code(), ErrorCode::None);
        let response_handle = reply
            .response_handle()
            .map(|value| ResponseHandle::try_from(value).unwrap());
        if case == "native-unwritten" {
            assert_eq!(registry.stats().unwrap().pending, 1);
            drop(reply);
            assert_eq!(registry.stats().unwrap().occupied, 0);
            client
                .write_all(wire::encode_query().unwrap().as_bytes())
                .unwrap();
            expect_closed(&server, &mut client);
            continue;
        }
        reply
            .write_with(|bytes| {
                assert!(bytes.starts_with(if phase == 0 {
                    b"HTTP/1.1 200 OK\r\n"
                } else {
                    b"HTTP/1.1 403 Forbidden\r\n"
                }));
                Ok(())
            })
            .unwrap();
        client
            .write_all(wire::encode_query().unwrap().as_bytes())
            .unwrap();
        let frame = receive::<79>(&server, &mut client);
        let result = wire::decode_completion(&frame.0).unwrap();
        assert_eq!(result.status, if phase == 0 { 200 } else { 403 });
        if let Some(handle) = response_handle {
            assert!(result
                .handle
                .is_some_and(|value| value.as_slice() == handle.as_str().as_bytes()));
            // MTP1 performed the one permitted preclaim extension through the
            // actual registry; repeating that operation must fail.
            assert!(registry.confirm_preclaim(&handle).is_err());
            let mut session = registry.claim_handle(&handle).unwrap();
            assert!(registry.claim_handle(&handle).is_err());
            assert_eq!(
                session.snapshot().unwrap().request_body.bytes_seen,
                body.len() as u64
            );
            let mut decision = OwnedDecision::new();
            let headers = [Header {
                name: b"Content-Type",
                value: Some(b"text/plain"),
            }];
            session
                .process_response_headers(
                    &Response {
                        status: 200,
                        http_version: Some(b"HTTP/1.1"),
                        headers: &headers,
                        body: Bytes::EMPTY,
                    },
                    &mut decision,
                )
                .unwrap();
            session
                .append_response_body_chunk(b"real phase-4 body")
                .unwrap();
            session.finish_response_body(&mut decision).unwrap();
            assert_eq!(decision.view().kind, DecisionKind::Deny);
            assert_eq!(decision.view().rule_id, Some("9204"));
            session.release().unwrap();
        } else {
            assert!(result.handle.is_none());
            assert!(phase != 0);
        }
        drop(client);
        assert_eq!(server.poll().unwrap().occupied, 0);
        assert_eq!(registry.stats().unwrap().occupied, 0);
        let events = fs::read_to_string(&events_path).unwrap();
        assert!(!events.contains(token.as_str()));
    }
    let events = fs::read_to_string(events_path).unwrap();
    for case in ["native-allow", "native-p1", "native-p2", "native-unwritten"] {
        assert!(events.contains(case));
    }
    assert!(events.contains("mtp-run"));
    assert!(events.contains("private-connection"));
}
