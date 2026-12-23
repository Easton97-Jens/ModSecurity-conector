// SPDX-License-Identifier: Apache-2.0
//! Actual Rust executable/libModSecurity over TCP and private UDS. The MRC1
//! caller is an explicit protocol fixture; no real HAProxy HTTP action is proved.
#![cfg(feature = "native-engine")]
#![forbid(unsafe_code)]

use modsecurity_connector_haproxy::spop::{decode, encode, Frame};
use modsecurity_core::{
    decision::DecisionKind,
    decision_action::DecisionAction,
    error::{Error, ErrorCode},
    headers::Header,
    request::Bytes,
    response::Response,
    runtime::{
        response_companion_client::{Client, CompanionResult},
        response_companion_protocol::{self as mrc1, CancelCause},
    },
};
use std::{
    collections::BTreeMap,
    fs::{self, DirBuilder, File},
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    os::unix::{
        fs::{DirBuilderExt, PermissionsExt},
        net::UnixStream,
    },
    path::PathBuf,
    process::{Child, Command},
    sync::atomic::{AtomicUsize, Ordering},
    thread::sleep,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

const RULES: &str = concat!(
    "SecRuleEngine On\nSecRequestBodyAccess On\nSecResponseBodyAccess On\nSecResponseBodyMimeType text/plain\n",
    "SecAction \"id:884000,phase:1,pass,nolog,setvar:tx.native_owner=original\"\n",
    "SecRule REQUEST_HEADERS:X-Stage \"@streq 1\" \"id:884001,phase:1,deny,status:403\"\n",
    "SecRule ARGS:stage \"@streq 2\" \"id:884002,phase:2,deny,status:403\"\n",
    "SecRule RESPONSE_HEADERS:X-Stage \"@streq 3\" \"id:884003,phase:3,deny,status:403,chain\"\n",
    "SecRule TX:native_owner \"@streq original\" \"\"\n",
    "SecRule RESPONSE_BODY \"@contains native-phase-4\" \"id:884004,phase:4,deny,status:403,chain\"\n",
    "SecRule TX:native_owner \"@streq original\" \"\"\n",
    "SecRule REQUEST_HEADERS:X-Request-ID \"@streq original-header\" \"id:884005,phase:1,deny,status:409\"\n",
);

struct Fixture {
    root: PathBuf,
    socket: PathBuf,
    address: SocketAddr,
    child: Option<Child>,
}
impl Fixture {
    fn new(settings: &str, rules: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "hs-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        DirBuilder::new().mode(0o700).create(&root).unwrap();
        fs::write(root.join("rules.conf"), rules).unwrap();
        fs::write(root.join("runtime.conf"), format!(
            "enabled=on\nrules_file={}\nevent_path={}\nrequest_body_mode=streaming\nresponse_body_mode=streaming\nphase4_mode=safe\n{settings}\n",
            root.join("rules.conf").display(), root.join("events.jsonl").display(),
        )).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        drop(listener);
        Self {
            socket: root.join("m.sock"),
            root,
            address,
            child: None,
        }
    }
    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_haproxy_modsecurity_spoa"));
        command
            .args([
                "--config",
                self.root.join("runtime.conf").to_str().unwrap(),
                "--listen",
                &self.address.to_string(),
                "--companion-socket",
                self.socket.to_str().unwrap(),
                "--io-timeout-ms",
                "300",
            ])
            .env("MSCONNECTOR_HAPROXY_SPOP_RUN_ID", "spop-native-fixture")
            .stdout(File::create(self.root.join("stdout")).unwrap())
            .stderr(File::create(self.root.join("stderr")).unwrap());
        command
    }
    fn launch(&mut self, command: &mut Command) {
        self.child = Some(command.spawn().unwrap());
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            let output = fs::read_to_string(self.root.join("stdout")).unwrap();
            if output.contains("status=ready\n") {
                break;
            }
            assert!(
                self.child.as_mut().unwrap().try_wait().unwrap().is_none(),
                "native service failed before readiness"
            );
            assert!(
                Instant::now() < deadline,
                "native service readiness deadline"
            );
            sleep(Duration::from_millis(2));
        }
        assert_eq!(
            fs::metadata(&self.socket).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    fn start(settings: &str, rules: &str) -> Self {
        let mut fixture = Self::new(settings, rules);
        fixture.launch(&mut fixture.command());
        fixture
    }
    fn connect(&self) -> TcpStream {
        let mut stream = TcpStream::connect(self.address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut hello = Vec::new();
        for (key, value) in [("supported-versions", "2.0"), ("capabilities", "")] {
            blob(&mut hello, key.as_bytes());
            string(&mut hello, value.as_bytes());
        }
        blob(&mut hello, b"max-frame-size");
        uint(&mut hello, 65536);
        send(&mut stream, 1, 0, 0, &hello);
        let raw = receive(&mut stream);
        let frame = decode(&raw).unwrap().unwrap().0;
        assert_eq!((frame.kind, frame.stream_id, frame.frame_id), (101, 0, 0));
        stream
    }
    fn observer(&self, handle: &str) -> Observer {
        let mut observer = Observer {
            client: Client::default(),
            result: CompanionResult::default(),
            error: Error::new(ErrorCode::None),
        };
        let uid = modsecurity_core::os::effective_uid();
        let gid = modsecurity_core::os::effective_gid();
        assert!(observer.client.open(
            self.socket.to_str().unwrap(),
            2000,
            uid,
            gid,
            Some(&mut observer.error)
        ));
        assert!(
            observer
                .client
                .claim(handle, &mut observer.result, Some(&mut observer.error)),
            "original context CLAIM"
        );
        observer
    }
    fn stop(&mut self) {
        let child = self.child.as_mut().unwrap();
        assert!(child.try_wait().unwrap().is_none());
        assert!(Command::new("/bin/kill")
            .arg("-TERM")
            .arg(child.id().to_string())
            .status()
            .unwrap()
            .success());
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success(), "native graceful exit");
                break;
            }
            assert!(
                Instant::now() < deadline,
                "native graceful cleanup deadline"
            );
            sleep(Duration::from_millis(2));
        }
        assert!(!self.socket.exists(), "owned private socket removed");
    }
    fn events(&self) -> BTreeMap<String, Vec<serde_json::Value>> {
        let mut transactions: BTreeMap<String, Vec<serde_json::Value>> = BTreeMap::new();
        let mut previous = 0;
        let text = fs::read_to_string(self.root.join("events.jsonl")).unwrap();
        assert!(!text.contains("request-spoof-run"));
        for line in text.lines() {
            let row: serde_json::Value = serde_json::from_str(line).unwrap();
            assert_eq!(row["connector"], "haproxy");
            assert_eq!(row["integration_mode"], "spoe-spop-agent");
            assert_eq!(row["run_id"], "spop-native-fixture");
            // Link consistency only; independent Common projection recomputation
            // and actual HAProxy host outcomes are separate Framework evidence.
            assert_eq!(row["previous_event_hash"].as_u64().unwrap(), previous);
            previous = row["event_hash"].as_u64().unwrap();
            assert_ne!(previous, 0);
            transactions
                .entry(row["transaction_id"].as_str().unwrap().to_owned())
                .or_default()
                .push(row);
        }
        for rows in transactions.values() {
            assert_eq!(
                rows.iter()
                    .filter(|row| row["event"] == "transaction_cleanup")
                    .count(),
                1
            );
            assert_eq!(rows.last().unwrap()["event"], "transaction_cleanup");
            assert!(rows
                .iter()
                .all(|row| row["client_disconnected"] == false
                    && row["upstream_disconnected"] == false));
        }
        transactions
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        if let Some(child) = self.child.as_mut() {
            if child.try_wait().ok().flatten().is_none() {
                let _ = child.kill();
            }
            let _ = child.wait();
        }
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn varint(output: &mut Vec<u8>, mut value: u64) {
    if value >= 240 {
        output.push(value as u8 | 240);
        value = (value - 240) >> 4;
        while value >= 128 {
            output.push(value as u8 | 128);
            value = (value - 128) >> 7;
        }
    }
    output.push(value as u8);
}
fn blob(output: &mut Vec<u8>, value: &[u8]) {
    varint(output, value.len() as u64);
    output.extend_from_slice(value);
}
fn string(output: &mut Vec<u8>, value: &[u8]) {
    output.push(8);
    blob(output, value);
}
fn uint(output: &mut Vec<u8>, value: u64) {
    output.push(5);
    varint(output, value);
}
fn sample(id: &str, body: &[u8], headers: &[(&str, &[u8])]) -> Zeroizing<Vec<u8>> {
    let mut output = Zeroizing::new(Vec::new());
    blob(&mut output, b"check-request");
    output.push(13);
    for (key, value) in [
        ("request_id", id),
        ("method", "POST"),
        ("uri", "/sample"),
        ("http_version", "1.1"),
        ("host", "sample.test"),
        ("client_ip", "192.0.2.10"),
        ("server_ip", "192.0.2.20"),
    ] {
        blob(&mut output, key.as_bytes());
        string(&mut output, value.as_bytes());
    }
    for (key, value) in [
        ("client_port", 54321),
        ("server_port", 8080),
        ("body_len", body.len() as u64),
    ] {
        blob(&mut output, key.as_bytes());
        uint(&mut output, value);
    }
    let mut binary = Zeroizing::new(Vec::new());
    let length = body.len().to_string();
    for (name, value) in [
        ("Host", b"sample.test".as_slice()),
        ("Content-Type", b"application/x-www-form-urlencoded"),
        ("Content-Length", length.as_bytes()),
    ]
    .into_iter()
    .chain(headers.iter().copied())
    {
        blob(&mut binary, name.as_bytes());
        blob(&mut binary, value);
    }
    blob(&mut binary, b"");
    blob(&mut binary, b"");
    blob(&mut output, b"headers_bin");
    output.push(9);
    blob(&mut output, &binary);
    blob(&mut output, b"body");
    output.push(9);
    blob(&mut output, body);
    // A real request field cannot select trusted provenance.
    blob(&mut output, b"path");
    string(&mut output, b"/sample");
    output
}
fn send(stream: &mut TcpStream, kind: u8, stream_id: u64, frame_id: u64, payload: &[u8]) {
    let wire = Zeroizing::new(
        encode(&Frame {
            kind,
            flags: 1,
            stream_id,
            frame_id,
            payload,
        })
        .unwrap(),
    );
    stream.write_all(&wire).unwrap();
}
fn receive(stream: &mut TcpStream) -> Zeroizing<Vec<u8>> {
    let mut prefix = [0; 4];
    stream.read_exact(&mut prefix).unwrap();
    let size = u32::from_be_bytes(prefix) as usize;
    assert!((7..=65536).contains(&size));
    let mut wire = Zeroizing::new(vec![0; 4 + size]);
    wire[..4].copy_from_slice(&prefix);
    stream.read_exact(&mut wire[4..]).unwrap();
    wire
}
fn number(input: &mut &[u8]) -> u64 {
    let mut value = u64::from(take(input));
    if value < 240 {
        return value;
    }
    for shift in (4..=60).step_by(7) {
        let byte = take(input);
        value += u64::from(byte) << shift;
        if byte < 128 {
            return value;
        }
    }
    panic!("bounded SPOP integer");
}
fn take(input: &mut &[u8]) -> u8 {
    let value = input[0];
    *input = &input[1..];
    value
}
fn bytes<'a>(input: &mut &'a [u8]) -> &'a [u8] {
    let size = usize::try_from(number(input)).unwrap();
    let (value, rest) = input.split_at(size);
    *input = rest;
    value
}
fn notify(stream: &mut TcpStream, id: u64, payload: &[u8]) -> BTreeMap<String, serde_json::Value> {
    send(stream, 3, 1, id, payload);
    let raw = receive(stream);
    let frame = decode(&raw).unwrap().unwrap().0;
    assert_eq!((frame.kind, frame.stream_id, frame.frame_id), (103, 1, id));
    let mut input = frame.payload;
    let mut fields = BTreeMap::new();
    while !input.is_empty() {
        assert_eq!(
            [take(&mut input), take(&mut input), take(&mut input)],
            [1, 3, 2]
        );
        let key = std::str::from_utf8(bytes(&mut input)).unwrap().to_owned();
        let value = match take(&mut input) {
            1 => serde_json::Value::Bool(false),
            0x11 => serde_json::Value::Bool(true),
            3 => number(&mut input).into(),
            8 => std::str::from_utf8(bytes(&mut input)).unwrap().into(),
            _ => panic!("supported ACK type"),
        };
        assert!(fields.insert(key, value).is_none());
    }
    fields
}
fn handle(ack: &BTreeMap<String, serde_json::Value>) -> Zeroizing<String> {
    assert_eq!(ack["blocked"], false);
    assert_eq!(ack["action"], "pass");
    let value = ack["response_handle"].as_str().unwrap();
    assert_eq!(value.len(), 64);
    Zeroizing::new(value.to_owned())
}
struct Observer {
    client: Client<UnixStream>,
    result: CompanionResult,
    error: Error,
}
impl Observer {
    fn headers(&mut self, stage: &[u8]) -> bool {
        self.client.response_headers(
            &Response {
                status: 200,
                http_version: Some(b"HTTP/1.1"),
                headers: &[
                    Header {
                        name: b"Content-Type",
                        value: Some(b"text/plain"),
                    },
                    Header {
                        name: b"X-Stage",
                        value: Some(stage),
                    },
                ],
                body: Bytes::EMPTY,
            },
            &mut self.result,
            Some(&mut self.error),
        )
    }
    fn finish_allow(&mut self) {
        assert!(self.headers(b"0"));
        assert!(self
            .client
            .commit(1, 0, &mut self.result, Some(&mut self.error)));
        assert!(self
            .client
            .body_chunk(b"allowed", &mut self.result, Some(&mut self.error)));
        assert!(self
            .client
            .body_eos(&mut self.result, Some(&mut self.error)));
        assert_eq!(self.result.decision, DecisionKind::Allow);
        assert!(self.client.release(&mut self.result, Some(&mut self.error)));
        assert!(self.client.close(Some(&mut self.error)));
    }
}

#[test]
fn actual_spop_native_p1_p2_and_same_original_context_p3_p4() {
    let mut fixture = Fixture::start("", RULES);
    let mut stream = fixture.connect();
    for (index, id, body, headers, status, phase, rule) in [
        (
            1,
            "deny-p1",
            b"".as_slice(),
            vec![("X-Stage", b"1".as_slice())],
            403,
            1,
            884001,
        ),
        (2, "deny-p2", b"stage=2", vec![], 403, 2, 884002),
        (
            3,
            "canonical-host-id",
            b"",
            vec![("X-Request-ID", b"original-header")],
            409,
            1,
            884005,
        ),
    ] {
        let ack = notify(&mut stream, index, &sample(id, body, &headers));
        assert_eq!(ack["blocked"], true);
        assert_eq!(ack["status"], status);
        assert_eq!(ack["phase"], phase);
        assert_eq!(ack["rule_id"], rule);
        assert!(!ack.contains_key("response_handle"));
    }
    let p3 = handle(&notify(
        &mut stream,
        4,
        &sample(
            "original-p3",
            b"",
            &[("X-MSConnector-Run-ID", b"request-spoof-run")],
        ),
    ));
    let mut observer = fixture.observer(&p3);
    assert!(observer.headers(b"3"));
    assert_eq!(observer.result.decision, DecisionKind::Deny);
    assert_eq!(
        observer.result.rule_id.as_deref(),
        Some(b"884003".as_slice())
    );
    // Explicit protocol fixture acknowledgement, not actual HAProxy HTTP proof.
    assert!(observer.client.outcome(
        DecisionAction::Deny,
        403,
        0,
        &mut observer.result,
        Some(&mut observer.error)
    ));
    assert!(observer
        .client
        .release(&mut observer.result, Some(&mut observer.error)));
    assert!(observer.client.close(Some(&mut observer.error)));
    let p4 = handle(&notify(&mut stream, 5, &sample("original-p4", b"", &[])));
    let mut observer = fixture.observer(&p4);
    assert!(observer.headers(b"0"));
    assert!(observer
        .client
        .commit(1, 1, &mut observer.result, Some(&mut observer.error)));
    assert!(observer.client.body_chunk(
        b"native-phase-4",
        &mut observer.result,
        Some(&mut observer.error)
    ));
    assert!(observer
        .client
        .body_eos(&mut observer.result, Some(&mut observer.error)));
    assert_eq!(observer.result.decision, DecisionKind::Deny);
    assert_eq!(
        observer.result.rule_id.as_deref(),
        Some(b"884004".as_slice())
    );
    assert!(observer.client.outcome(
        DecisionAction::LogOnly,
        200,
        0,
        &mut observer.result,
        Some(&mut observer.error)
    ));
    assert!(observer
        .client
        .release(&mut observer.result, Some(&mut observer.error)));
    assert!(observer.client.close(Some(&mut observer.error)));
    let allowed = handle(&notify(&mut stream, 6, &sample("original-allow", b"", &[])));
    fixture.observer(&allowed).finish_allow();
    drop(stream);
    fixture.stop();
    let transactions = fixture.events();
    assert_eq!(transactions.len(), 6);
    assert!(transactions["canonical-host-id"]
        .iter()
        .any(|row| row["rule_id"] == "884005"));
    assert_eq!(transactions["original-allow"].len(), 5);
    assert!(transactions
        .values()
        .all(|rows| rows.last().unwrap()["cleanup_reason"] == "normal"));
}

#[test]
fn committed_off_and_safe_rules_are_protocol_log_only() {
    for mode in ["off", "safe"] {
        let mut fixture = Fixture::start(&format!("phase4_mode={mode}"), RULES);
        let mut stream = fixture.connect();
        let cap = handle(&notify(&mut stream, 1, &sample("committed", b"", &[])));
        let mut observer = fixture.observer(&cap);
        assert!(observer.headers(b"0"));
        assert!(observer
            .client
            .commit(1, 1, &mut observer.result, Some(&mut observer.error)));
        assert!(observer.client.body_chunk(
            b"native-phase-4",
            &mut observer.result,
            Some(&mut observer.error)
        ));
        let completed = observer
            .client
            .body_eos(&mut observer.result, Some(&mut observer.error));
        assert!(completed);
        // MRC1 preserves the native requested decision. The separate OUTCOME
        // acknowledges the peer's permitted postcommit log-only action.
        assert_eq!(observer.result.decision, DecisionKind::Deny);
        assert!(observer.client.outcome(
            DecisionAction::LogOnly,
            200,
            0,
            &mut observer.result,
            Some(&mut observer.error)
        ));
        assert!(observer
            .client
            .release(&mut observer.result, Some(&mut observer.error)));
        assert!(observer.client.close(Some(&mut observer.error)));
        drop(stream);
        fixture.stop();
        let rows = &fixture.events()["committed"];
        assert!(rows.iter().any(|row| row["rule_id"] == "884004"));
        assert!(rows.iter().all(|row| row["connection_aborted"] == false));
    }
}

#[test]
fn native_request_and_committed_response_reject_keep_body_limit_cause() {
    let rules = format!("{RULES}SecRequestBodyLimit 8\nSecRequestBodyNoFilesLimit 8\nSecRequestBodyLimitAction Reject\nSecResponseBodyLimit 8\nSecResponseBodyLimitAction Reject\n");
    let mut fixture = Fixture::start("", &rules);
    let mut stream = fixture.connect();
    let denied = notify(
        &mut stream,
        1,
        &sample("native-request-limit", b"abcdefghijklmnop", &[]),
    );
    assert_eq!(denied["blocked"], true);
    assert_eq!(denied["status"], 403);
    assert!(!denied.contains_key("response_handle"));
    let cap = handle(&notify(
        &mut stream,
        2,
        &sample("native-response-limit", b"", &[]),
    ));
    let mut observer = fixture.observer(&cap);
    assert!(observer.headers(b"0"));
    assert!(observer
        .client
        .commit(1, 1, &mut observer.result, Some(&mut observer.error)));
    assert!(observer.client.body_chunk(
        b"abcdefghijklmnop",
        &mut observer.result,
        Some(&mut observer.error)
    ));
    // MRC1 delivers the authenticated native-limit flag with a successful
    // RESULT at EOS; the requested native 403 remains separate from HTTP output.
    assert!(observer
        .client
        .body_eos(&mut observer.result, Some(&mut observer.error)));
    assert!(observer.result.body_limit);
    assert_eq!(observer.result.decision, DecisionKind::Deny);
    assert_eq!(observer.result.status, 403);
    // Safe-mode log-only is forbidden for an actual native body rejection.
    assert!(!observer.client.outcome(
        DecisionAction::LogOnly,
        200,
        0,
        &mut observer.result,
        Some(&mut observer.error)
    ));
    // The existing protocol refuses an ERROR carrying a stale native-limit
    // success flag and consumes the connection. No forbidden OUTCOME is sent.
    assert_eq!(observer.error.code, ErrorCode::Io);
    drop(stream);
    fixture.stop();
    let transactions = fixture.events();
    for id in ["native-request-limit", "native-response-limit"] {
        let rows = &transactions[id];
        assert!(rows.iter().any(|row| row["event"] == "body_limit"));
        assert_eq!(rows.last().unwrap()["cleanup_reason"], "transaction_error");
        assert!(rows
            .iter()
            .all(|row| row["actual_action"].as_str().unwrap_or_default().is_empty()));
    }
}

#[test]
fn pending_quota_expiry_and_recovery_preserve_original_contexts() {
    let mut fixture = Fixture::start("response_companion_pending_limit=1\nresponse_companion_total_limit=1\nresponse_companion_ttl=1000", RULES);
    let mut stream = fixture.connect();
    let old = handle(&notify(
        &mut stream,
        1,
        &sample("expire-original", b"", &[]),
    ));
    let rejected = notify(&mut stream, 2, &sample("quota-rejected", b"", &[]));
    assert_eq!(rejected["blocked"], true);
    assert!(!rejected.contains_key("response_handle"));
    drop(stream);
    sleep(Duration::from_millis(1100));
    let mut stale = Observer {
        client: Client::default(),
        result: CompanionResult::default(),
        error: Error::new(ErrorCode::None),
    };
    assert!(stale.client.open(
        fixture.socket.to_str().unwrap(),
        2000,
        modsecurity_core::os::effective_uid(),
        modsecurity_core::os::effective_gid(),
        Some(&mut stale.error)
    ));
    assert!(!stale
        .client
        .claim(&old, &mut stale.result, Some(&mut stale.error)));
    let mut stream = fixture.connect();
    let recovered = handle(&notify(
        &mut stream,
        3,
        &sample("recovered-original", b"", &[]),
    ));
    fixture.observer(&recovered).finish_allow();
    drop(stream);
    fixture.stop();
    let rows = fixture.events();
    assert_eq!(rows.len(), 3);
    assert!(rows["expire-original"]
        .iter()
        .any(|row| row["event"] == "engine_timeout"));
    assert!(rows["quota-rejected"]
        .iter()
        .any(|row| row["event"] == "engine_unavailable"));
    assert_eq!(
        rows["recovered-original"].last().unwrap()["cleanup_reason"],
        "normal"
    );
}

#[test]
fn partial_spop_and_mrc1_reads_do_not_block_other_native_transactions_and_signal_cleanup() {
    // The operator's signal grace (300ms) precedes the observer's actual
    // frame deadline (2000ms); an earlier genuine timeout would be distinct.
    let mut fixture = Fixture::start("late_intervention_timeout=2000", RULES);
    let mut slow = TcpStream::connect(fixture.address).unwrap();
    slow.write_all(&[0, 0]).unwrap();
    let mut partial = UnixStream::connect(&fixture.socket).unwrap();
    partial.write_all(b"MRC1\x03").unwrap();
    let mut stream = fixture.connect();
    let cap = handle(&notify(&mut stream, 1, &sample("fast-original", b"", &[])));
    fixture.observer(&cap).finish_allow();
    let _pending = handle(&notify(&mut stream, 2, &sample("signal-pending", b"", &[])));
    let claimed = handle(&notify(&mut stream, 3, &sample("signal-claimed", b"", &[])));
    let _active = fixture.observer(&claimed);
    // Both an active private lease and an unclaimed context belong to this
    // controller, not an observed HTTP client/upstream disconnect.
    fixture.stop();
    drop((slow, partial, stream));
    let rows = fixture.events();
    assert_eq!(rows.len(), 3);
    for id in ["signal-pending", "signal-claimed"] {
        assert!(rows[id].iter().any(|row| row["event"] == "connector_error"));
        assert!(!rows[id].iter().any(|row| row["event"] == "engine_timeout"));
    }
}

#[test]
fn malformed_sample_and_header_budget_do_not_invent_body_limit_or_eos() {
    let mut fixture = Fixture::start("max_header_count=3", RULES);
    let mut stream = fixture.connect();
    let oversized_id = sample(&"x".repeat(64), b"", &[]);
    let transfer = sample("untrusted-eom", b"", &[("Transfer-Encoding", b"chunked")]);
    let duplicate = sample("ambiguous-length", b"", &[("Content-Length", b"0")]);
    let extra_header = sample("header-budget", b"", &[("X-Extra", b"one")]);
    for (index, payload) in [oversized_id, transfer, duplicate, extra_header]
        .iter()
        .enumerate()
    {
        let ack = notify(&mut stream, index as u64 + 1, payload);
        assert_eq!(ack["blocked"], true);
        assert!(!ack.contains_key("response_handle"));
    }
    let recovered = handle(&notify(
        &mut stream,
        5,
        &sample("valid-after-admission", b"", &[]),
    ));
    fixture.observer(&recovered).finish_allow();
    drop(stream);
    fixture.stop();
    let rows = fixture.events();
    assert_eq!(rows.len(), 1);
    assert!(rows.contains_key("valid-after-admission"));
}

#[test]
fn mrc1_typed_cancel_and_duplicate_claim_do_not_replace_the_native_owner() {
    let mut fixture = Fixture::start("", RULES);
    let mut stream = fixture.connect();
    let cap = handle(&notify(&mut stream, 1, &sample("typed-cancel", b"", &[])));
    let mut observer = fixture.observer(&cap);
    let mut replay = Observer {
        client: Client::default(),
        result: CompanionResult::default(),
        error: Error::new(ErrorCode::None),
    };
    assert!(replay.client.open(
        fixture.socket.to_str().unwrap(),
        2000,
        modsecurity_core::os::effective_uid(),
        modsecurity_core::os::effective_gid(),
        Some(&mut replay.error)
    ));
    assert!(!replay
        .client
        .claim(&cap, &mut replay.result, Some(&mut replay.error)));
    assert!(observer.client.cancel_with_cause(
        CancelCause::ProtocolError,
        &mut observer.result,
        Some(&mut observer.error)
    ));
    assert!(observer.client.close(Some(&mut observer.error)));
    drop(stream);
    fixture.stop();
    let rows = &fixture.events()["typed-cancel"];
    assert!(rows.iter().any(|row| row["event"] == "protocol_error"));
    assert!(!rows.iter().any(|row| row["event"] == "engine_timeout"));
}

#[test]
fn static_host_id_override_bad_operator_identity_and_unsafe_socket_parent_fail_startup() {
    for (settings, run_id, unsafe_parent) in [
        // Core refuses Strict at profile setup: the unchanged canonical
        // profile declares no strict postcommit action.
        ("phase4_mode=strict", "spop-native-fixture", false),
        ("transaction_id=static-id", "spop-native-fixture", false),
        ("", "request:spoof", false),
        ("", "spop-native-fixture", true),
    ] {
        let mut fixture = Fixture::new(settings, RULES);
        if unsafe_parent {
            fs::set_permissions(&fixture.root, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let output = fixture
            .command()
            .env("MSCONNECTOR_HAPROXY_SPOP_RUN_ID", run_id)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(!fixture.socket.exists());
        let text = fs::read_to_string(fixture.root.join("stderr")).unwrap();
        assert!(text.contains("status=failed"));
        assert!(!text.contains(fixture.root.to_str().unwrap()));
        // Keep cleanup deterministic even when a startup-negative fixture was
        // deliberately made nonprivate.
        fs::set_permissions(&fixture.root, fs::Permissions::from_mode(0o700)).unwrap();
        fixture.child = None;
    }
}

#[test]
fn invalid_mrc1_frame_is_local_protocol_failure_after_the_original_claim() {
    let mut fixture = Fixture::start("", RULES);
    let mut stream = fixture.connect();
    let cap = handle(&notify(
        &mut stream,
        1,
        &sample("bad-private-frame", b"", &[]),
    ));
    let mut raw = UnixStream::connect(&fixture.socket).unwrap();
    raw.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let mut header = [0; mrc1::FRAME_HEADER_SIZE];
    header[..4].copy_from_slice(mrc1::MAGIC);
    header[4] = mrc1::PROTOCOL_VERSION;
    header[5] = mrc1::OPCODE_CLAIM;
    header[8..].copy_from_slice(&(cap.len() as u32).to_be_bytes());
    raw.write_all(&header).unwrap();
    raw.write_all(cap.as_bytes()).unwrap();
    raw.read_exact(&mut header).unwrap();
    let size = u32::from_be_bytes(header[8..].try_into().unwrap()) as usize;
    let mut result = vec![0; size];
    raw.read_exact(&mut result).unwrap();
    assert_eq!(result[1], mrc1::RESULT_OK);
    header[..4].copy_from_slice(b"NOPE");
    raw.write_all(&header).unwrap();
    let mut one = [0];
    assert_eq!(raw.read(&mut one).unwrap(), 0);
    drop((raw, stream));
    fixture.stop();
    assert!(fixture.events()["bad-private-frame"]
        .iter()
        .any(|row| row["event"] == "protocol_error"));
}
