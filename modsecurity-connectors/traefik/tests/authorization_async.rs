// SPDX-License-Identifier: Apache-2.0
//! Actual SDK and socket concurrency on one native owner; no real Traefik host.
#![cfg(feature = "native-engine")]
#![forbid(unsafe_code)]

use modsecurity_connector_native_engine::NativeOps;
use modsecurity_connector_traefik::authorization_io::{TcpIo, UnixIo};
use modsecurity_core::{
    decision::DecisionKind,
    decision_action::DecisionAction,
    error::{Error, ErrorCode},
    headers::Header,
    profile_registry,
    request::{Bytes, Request},
    response::Response,
    runtime::{
        connector_runtime::{CompanionRegistry, ResponseHandle, Runtime, RuntimeConfig},
        http_authorization_service::{tcp, Attestation, Service, TrustedBinding},
        response_companion_client::{Client, CompanionResult},
        response_companion_transport::{Config, Connection},
    },
};
use std::{
    cell::Cell,
    fs::{self, DirBuilder},
    net::{TcpListener, TcpStream as StdTcpStream},
    os::unix::{fs::DirBuilderExt, net::UnixStream as StdUnixStream},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpStream, UnixStream},
    time::{sleep, timeout},
};

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("msc-async-owner-{}", std::process::id()));
        DirBuilder::new().mode(0o700).create(&path).unwrap();
        Self(path)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
struct Wiped([u8; 2048]);
impl Drop for Wiped {
    fn drop(&mut self) {
        modsecurity_core::memory::secure_zero(&mut self.0);
    }
}

/// Explicit test-owner provenance enables cleanup receipts. This is not a
/// substitute for MTP1 admission, tested separately with the actual Go peer.
struct Binding(Cell<u32>);
impl TrustedBinding for Binding {
    fn token_header(&self) -> &'static str {
        "x-private-owner-fixture"
    }
    fn claim(&self, _: &Request<'_>) -> Result<Attestation, Error> {
        self.0.set(self.0.get() + 1);
        Ok(Attestation {
            run_id: "async-native-owner".to_owned().into(),
            transport_case_id: format!("case-{}", self.0.get()).into(),
            connection_id: format!("connection-{}", self.0.get()).into(),
            connection_reused: false,
        })
    }
}
async fn tcp_pair() -> (StdTcpStream, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = TcpStream::connect(listener.local_addr().unwrap())
        .await
        .unwrap();
    let (server, _) = listener.accept().unwrap();
    (server, client)
}
async fn receive_reply(client: &mut TcpStream, buffer: &mut Wiped) -> usize {
    let mut used = 0;
    loop {
        assert!(used < buffer.0.len(), "bounded authorization response");
        let count = client.read(&mut buffer.0[used..]).await.unwrap();
        if count == 0 {
            return used;
        }
        used += count;
    }
}

#[tokio::test(flavor = "current_thread")]
async fn slow_http_and_mrc1_input_allow_another_original_native_p1_p5_lifecycle() {
    let scratch = Scratch::new();
    let rules = scratch.0.join("rules.conf");
    let events = scratch.0.join("events.jsonl");
    fs::write(&rules,concat!(
        "SecRuleEngine On\nSecRequestBodyAccess On\nSecResponseBodyAccess On\nSecResponseBodyMimeType text/plain\n",
        "SecRule ARGS:marker \"@streq blocked\" \"id:992002,phase:2,deny,status:403\"\n",
        "SecRule RESPONSE_BODY \"@contains phase-4\" \"id:992004,phase:4,deny,status:403\"\n",
    )).unwrap();
    let config = RuntimeConfig::from_pairs(
        "traefik",
        &[
            ("enabled", "on"),
            ("rules_file", rules.to_str().unwrap()),
            ("event_path", events.to_str().unwrap()),
            ("request_body_mode", "streaming"),
            ("response_body_mode", "streaming"),
            ("phase4_mode", "safe"),
        ],
    )
    .unwrap();
    let mut runtime = Runtime::from_configuration(config, |_| NativeOps::new("traefik")).unwrap();
    let mut profile = *profile_registry::find("traefik-forwardauth").unwrap();
    // The retained classic observer acknowledges postcommit rules as log-only.
    profile.strict_post_commit_action = 0;
    assert!(runtime.set_transaction_profile(profile));
    assert!(runtime.set_event_integration_mode("forwardAuth"));
    let registry = CompanionRegistry::new();
    let binding = Binding(Cell::new(0));
    let service = Service::new(&runtime, &registry, Some(&binding), None).unwrap();
    let (slow_server, mut slow_client) = tcp_pair().await;
    let slow_body = b"marker=blocked";
    slow_client.write_all(format!("POST /slow HTTP/1.1\r\nHost: example.test\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\nmarker=",slow_body.len()).as_bytes()).await.unwrap();
    let mut slow_http = Box::pin(
        tcp::Connection::adopt(slow_server, 2000)
            .unwrap()
            .into_async(TcpIo::adopt)
            .unwrap()
            .serve(&service, &["X-Forwarded-Uri", "X-Original-Uri"]),
    );
    assert!(timeout(Duration::from_millis(10), slow_http.as_mut())
        .await
        .is_err());
    assert_eq!(binding.0.get(), 1);
    assert_eq!(registry.stats().unwrap().occupied, 0);

    let (slow_server, slow_peer) = StdUnixStream::pair().unwrap();
    slow_peer.set_nonblocking(true).unwrap();
    let mut slow_peer = UnixStream::from_std(slow_peer).unwrap();
    let mut partial_header = [0; 5];
    partial_header[..4]
        .copy_from_slice(modsecurity_core::runtime::response_companion_protocol::MAGIC);
    partial_header[4] = modsecurity_core::runtime::response_companion_protocol::PROTOCOL_VERSION;
    slow_peer.write_all(&partial_header).await.unwrap();
    let transport = Config {
        expected_peer: (
            modsecurity_core::os::effective_uid(),
            modsecurity_core::os::effective_gid(),
        ),
        io_timeout_ms: 2000,
        max_header_count: 256,
        max_header_bytes: 65_536,
    };
    let mut slow_mrc1 = Box::pin(
        Connection::new_async(&registry, UnixIo::adopt(slow_server).unwrap(), transport)
            .unwrap()
            .serve_next_async(),
    );
    assert!(timeout(Duration::from_millis(10), slow_mrc1.as_mut())
        .await
        .is_err());

    let (fast_server, mut fast_client) = tcp_pair().await;
    let fast_http = tcp::Connection::adopt(fast_server, 2000)
        .unwrap()
        .into_async(TcpIo::adopt)
        .unwrap()
        .serve(&service, &["X-Forwarded-Uri", "X-Original-Uri"]);
    let (observer, server) = StdUnixStream::pair().unwrap();
    let native =
        Connection::new_async(&registry, UnixIo::adopt(server).unwrap(), transport).unwrap();
    let (capability_sender, capability_receiver) =
        std::sync::mpsc::sync_channel::<ResponseHandle>(1);
    let finished = Arc::new(AtomicBool::new(false));
    let client_finished = Arc::clone(&finished);
    let observer_thread = std::thread::spawn(move || {
        // Only a private capability and client-side socket cross this thread.
        // Runtime/registry/native futures remain on the test owner.
        let handle = capability_receiver
            .recv_timeout(Duration::from_secs(3))
            .unwrap();
        let mut client = Client::default();
        let mut result = CompanionResult::default();
        let mut error = Error::new(ErrorCode::None);
        let peer = transport.expected_peer;
        assert!(client.open_stream(observer, 2000, peer.0, peer.1, Some(&mut error)));
        assert!(client.claim(handle.as_str(), &mut result, Some(&mut error)));
        let headers = [Header {
            name: b"Content-Type",
            value: Some(b"text/plain"),
        }];
        assert!(client.response_headers(
            &Response {
                status: 200,
                http_version: Some(b"HTTP/1.1"),
                headers: &headers,
                body: Bytes::EMPTY
            },
            &mut result,
            Some(&mut error)
        ));
        assert!(client.commit(1, 0, &mut result, Some(&mut error)));
        assert!(client.body_chunk(b"real phase-4 body", &mut result, Some(&mut error)));
        assert!(client.body_eos(&mut result, Some(&mut error)));
        assert_eq!(result.decision, DecisionKind::Deny);
        assert_eq!(result.rule_id.as_deref(), Some(b"992004".as_slice()));
        assert!(client.outcome(
            DecisionAction::LogOnly,
            200,
            0,
            &mut result,
            Some(&mut error)
        ));
        assert!(client.release(&mut result, Some(&mut error)));
        assert!(client.close(Some(&mut error)));
        client_finished.store(true, Ordering::Release);
    });
    let native_owner = async move {
        let mut connection = native;
        for _ in 0..7 {
            connection = connection.serve_next_async().await.unwrap();
        }
    };
    let clients = async move {
        let body = b"marker=ordinary";
        fast_client.write_all(format!("POST /fast HTTP/1.1\r\nHost: example.test\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n",body.len()).as_bytes()).await.unwrap();
        fast_client.write_all(body).await.unwrap();
        let mut wire = Wiped([0; 2048]);
        let used = receive_reply(&mut fast_client, &mut wire).await;
        let wire = std::str::from_utf8(&wire.0[..used]).unwrap();
        assert!(wire.starts_with("HTTP/1.1 200 OK\r\n"));
        let value = wire
            .split("\r\n")
            .find_map(|line| line.strip_prefix("x-msconnector-response-handle: "))
            .unwrap();
        capability_sender
            .send(ResponseHandle::try_from(value).unwrap())
            .unwrap();
        while !finished.load(Ordering::Acquire) {
            sleep(Duration::from_millis(1)).await;
        }
        // Complete the stalled request only after independent P3/P4/P5 finished.
        slow_client.write_all(&slow_body[7..]).await.unwrap();
        let mut wire = Wiped([0; 2048]);
        let used = receive_reply(&mut slow_client, &mut wire).await;
        assert!(wire.0[..used].starts_with(b"HTTP/1.1 403 Forbidden\r\n"));
        drop(slow_peer);
    };
    let (slow, fast, stalled, (), ()) = timeout(Duration::from_secs(5), async {
        tokio::join!(slow_http, fast_http, slow_mrc1, native_owner, clients)
    })
    .await
    .unwrap();
    assert_eq!(slow.unwrap().status, 403);
    assert_eq!(fast.unwrap().status, 200);
    assert_eq!(stalled.err().unwrap().code, ErrorCode::Io);
    observer_thread.join().unwrap();
    assert_eq!(binding.0.get(), 2);
    assert_eq!(registry.stats().unwrap().occupied, 0);
    let events = fs::read_to_string(events).unwrap();
    assert!(events.contains("\"rule_id\":\"992002\""));
    assert!(events.contains("\"rule_id\":\"992004\""));
    assert!(events.contains("\"actual_action\":\"log_only\""));
    assert_eq!(
        events.matches("\"event\":\"transaction_cleanup\"").count(),
        2
    );
}
