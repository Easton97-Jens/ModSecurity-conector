// SPDX-License-Identifier: Apache-2.0
//! Actual HTTP executable/SDK tests; these do not qualify a lighttpd host.
#![cfg(feature = "native-engine")]
#![forbid(unsafe_code)]

use std::{
    collections::BTreeMap,
    fs::{self, DirBuilder, File},
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const RULES: &str = concat!(
    "SecRuleEngine On\nSecRequestBodyAccess On\nSecResponseBodyAccess On\n",
    "SecResponseBodyMimeType text/plain\n",
    "SecRule REQUEST_HEADERS:X-Rust-Phase \"@streq 1\" \"id:9601,phase:1,deny,status:403,log\"\n",
    "SecRule ARGS_POST:marker \"@streq rust-phase-2\" \"id:9602,phase:2,deny,status:403,log\"\n",
    "SecRule RESPONSE_HEADERS:X-Rust-Phase \"@streq 3\" \"id:9603,phase:3,deny,status:403,log\"\n",
    "SecRule RESPONSE_BODY \"@contains rust-phase-4\" \"id:9604,phase:4,deny,status:403,log\"\n",
    "SecRule RESPONSE_HEADERS:X-Rust-Phase \"@streq redirect\" \"id:9605,phase:3,redirect:'https://example.test/next',status:307,log\"\n",
);

struct Upstream {
    address: SocketAddr,
    count: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Upstream {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let count = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let observed = Arc::clone(&count);
        let stopping = Arc::clone(&stop);
        let worker = thread::spawn(move || {
            while !stopping.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        stream
                            .set_read_timeout(Some(Duration::from_secs(2)))
                            .unwrap();
                        stream
                            .set_write_timeout(Some(Duration::from_secs(2)))
                            .unwrap();
                        let Some(request) = read_request(&mut stream) else {
                            continue;
                        };
                        observed.fetch_add(1, Ordering::Relaxed);
                        let path = request.split_whitespace().nth(1).unwrap();
                        let reply = match path {
                            "/phase3" => b"HTTP/1.1 200 OK\r\nX-Rust-Phase: 3\r\nContent-Length: 0\r\n\r\n".as_slice(),
                            "/redirect" => b"HTTP/1.1 200 OK\r\nX-Rust-Phase: redirect\r\nContent-Length: 0\r\n\r\n",
                            "/phase4" => b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 12\r\n\r\nrust-phase-4",
                            "/head" => b"HTTP/1.1 200 OK\r\nContent-Length: 7\r\n\r\n",
                            "/empty" => b"HTTP/1.1 204 No Content\r\n\r\n",
                            "/not-modified" => b"HTTP/1.1 304 Not Modified\r\nContent-Length: 7\r\n\r\n",
                            "/broken-body" => b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nabc",
                            "/bad-connection" => b"HTTP/1.1 200 OK\r\nConnection: Host\r\nContent-Length: 0\r\n\r\n",
                            "/chunked" => b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nordi\r\n4\r\nnary\r\n0\r\n\r\n",
                            _ => b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 8\r\n\r\nordinary",
                        };
                        let _ = stream.write_all(reply);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(2));
                    }
                    Err(error) => panic!("fixture listener: {error}"),
                }
            }
        });
        Self {
            address,
            count,
            stop,
            worker: Some(worker),
        }
    }
}

impl Drop for Upstream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.worker.take().unwrap().join().unwrap();
    }
}

fn read_request(stream: &mut TcpStream) -> Option<String> {
    let mut bytes = Vec::new();
    let mut buffer = [0; 4096];
    loop {
        let count = stream.read(&mut buffer).ok()?;
        if count == 0 || bytes.len() + count > 2 * 1024 * 1024 {
            return None;
        }
        bytes.extend_from_slice(&buffer[..count]);
        if let Some(end) = bytes.windows(4).position(|part| part == b"\r\n\r\n") {
            let headers = std::str::from_utf8(&bytes[..end]).ok()?;
            let length = headers
                .lines()
                .filter_map(|line| line.split_once(':'))
                .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                .map_or(Some(0), |(_, value)| value.trim().parse::<usize>().ok())?;
            if bytes.len() >= end + 4 + length {
                return Some(headers.to_owned());
            }
        }
    }
}

struct Fixture {
    root: PathBuf,
    upstream: Upstream,
    child: Option<Child>,
    address: Option<SocketAddr>,
}

impl Fixture {
    fn new(settings: &str, rules: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "ls-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        DirBuilder::new().mode(0o700).create(&root).unwrap();
        let rule_path = root.join("rules.conf");
        fs::write(&rule_path, rules).unwrap();
        fs::write(root.join("runtime.conf"), format!(
            "enabled=on\nrules_file={}\ntransaction_id_header=x-request-id\nrequest_body_mode=streaming\nresponse_body_mode=streaming\nphase4_mode=off\nevent_path={}\n{settings}\n",
            rule_path.display(), root.join("events.jsonl").display(),
        )).unwrap();
        Self {
            root,
            upstream: Upstream::new(),
            child: None,
            address: None,
        }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_lighttpd_stock_sidecar"));
        command
            .env("LIGHTTPD_STOCK_LISTEN", "127.0.0.1:0")
            .env("LIGHTTPD_STOCK_UPSTREAM", self.upstream.address.to_string())
            .env_remove("LIGHTTPD_STOCK_RULES_FILE")
            .env(
                "LIGHTTPD_STOCK_RUNTIME_CONFIG",
                self.root.join("runtime.conf"),
            )
            .env("MSCONNECTOR_LIGHTTPD_STOCK_RUN_ID", "stock-native-fixture")
            .stdin(Stdio::null())
            .stdout(File::create(self.root.join("stdout")).unwrap())
            .stderr(File::create(self.root.join("stderr")).unwrap());
        command
    }

    fn launch(&mut self, command: &mut Command) {
        self.child = Some(command.spawn().unwrap());
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            let stderr = fs::read_to_string(self.root.join("stderr")).unwrap();
            if let Some(address) = stderr.split_inclusive('\n').find_map(|line| {
                line.strip_suffix('\n')
                    .and_then(|line| line.strip_prefix("lighttpd_stock_sidecar listening on "))
            }) {
                self.address = Some(address.parse().unwrap());
                return;
            }
            assert!(
                self.child.as_mut().unwrap().try_wait().unwrap().is_none(),
                "native startup failed"
            );
            assert!(Instant::now() < deadline, "native readiness deadline");
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn start(settings: &str, rules: &str) -> Self {
        let mut fixture = Self::new(settings, rules);
        let mut command = fixture.command();
        fixture.launch(&mut command);
        fixture
    }

    fn connect(&self) -> TcpStream {
        let stream = TcpStream::connect(self.address.unwrap()).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(13)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        stream
    }

    fn exchange(&self, request: &str, expected: u16) -> Vec<u8> {
        let mut stream = self.connect();
        stream.write_all(request.as_bytes()).unwrap();
        let response = read_response(&mut stream);
        let status = std::str::from_utf8(&response)
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse::<u16>()
            .unwrap();
        assert_eq!(status, expected, "actual HTTP status");
        response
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
                assert!(status.success(), "native graceful shutdown");
                break;
            }
            assert!(Instant::now() < deadline, "native shutdown deadline");
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn events(&self) -> BTreeMap<String, Vec<serde_json::Value>> {
        let mut transactions: BTreeMap<String, Vec<serde_json::Value>> = BTreeMap::new();
        let mut previous = 0;
        for line in fs::read_to_string(self.root.join("events.jsonl"))
            .unwrap()
            .lines()
        {
            let row: serde_json::Value = serde_json::from_str(line).unwrap();
            assert_eq!(row["connector"], "lighttpd");
            assert_eq!(row["integration_mode"], "stock-lighttpd-sidecar");
            assert_eq!(row["run_id"], "stock-native-fixture");
            // The Runtime event sink links across transactions in emission order.
            // This checks links; independent hash recomputation belongs to Framework.
            assert_eq!(row["previous_event_hash"].as_u64().unwrap(), previous);
            previous = row["event_hash"].as_u64().unwrap();
            assert_ne!(previous, 0);
            transactions
                .entry(row["transaction_id"].as_str().unwrap().to_owned())
                .or_default()
                .push(row);
        }
        for rows in transactions.values() {
            for row in rows {
                assert_ne!(row["event"], "host_action");
                assert_eq!(row["client_disconnected"], false);
                assert_eq!(row["upstream_disconnected"], false);
            }
            assert_eq!(
                rows.iter()
                    .filter(|row| row["event"] == "transaction_cleanup")
                    .count(),
                1
            );
            assert_eq!(rows.last().unwrap()["event"], "transaction_cleanup");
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

fn read_response(stream: &mut TcpStream) -> Vec<u8> {
    let mut response = Vec::new();
    stream
        .take(2 * 1024 * 1024)
        .read_to_end(&mut response)
        .unwrap();
    assert!(
        response.len() < 2 * 1024 * 1024,
        "bounded HTTP fixture response"
    );
    response
}

fn request(method: &str, path: &str, id: &str, headers: &str, body: &str) -> String {
    format!("{method} {path} HTTP/1.1\r\nHost: example.test\r\nX-Request-ID: {id}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n{headers}\r\n{body}", body.len())
}

#[test]
fn actual_binary_enforces_all_phases_and_redirects_before_response_commit() {
    let mut fixture = Fixture::start("", RULES);
    for (phase, path, headers, body) in [
        (1, "/", "X-Rust-Phase: 1\r\n", ""),
        (2, "/", "", "marker=rust-phase-2"),
        (3, "/phase3", "", ""),
        (4, "/phase4", "", ""),
    ] {
        let response = fixture.exchange(
            &request("POST", path, &format!("phase-{phase}"), headers, body),
            403,
        );
        assert!(!response.windows(12).any(|bytes| bytes == b"rust-phase-4"));
    }
    let redirect = fixture.exchange(&request("GET", "/redirect", "redirect", "", ""), 307);
    assert!(String::from_utf8(redirect)
        .unwrap()
        .to_ascii_lowercase()
        .contains("location: https://example.test/next\r\n"));
    let allowed = fixture.exchange(&request("POST", "/", "allowed", "", "marker=ordinary"), 200);
    assert!(allowed.ends_with(b"ordinary"));
    assert_eq!(
        fixture.upstream.count.load(Ordering::Relaxed),
        4,
        "P1/P2 denials never reach origin"
    );
    fixture.stop();
    let transactions = fixture.events();
    assert_eq!(transactions.len(), 6);
    for phase in 1..=4 {
        let rule_id = (9600 + phase).to_string();
        assert!(transactions[&format!("phase-{phase}")]
            .iter()
            .any(|row| row["rule_id"].as_str() == Some(rule_id.as_str())));
    }
    assert_eq!(transactions["allowed"].len(), 5);
    assert!(transactions
        .values()
        .all(|rows| rows.last().unwrap()["cleanup_reason"] == "normal"));
}

#[test]
fn legacy_rules_selector_still_runs_the_native_engine() {
    let mut fixture = Fixture::new("", RULES);
    let mut command = fixture.command();
    command
        .env_remove("LIGHTTPD_STOCK_RUNTIME_CONFIG")
        .env("LIGHTTPD_STOCK_RULES_FILE", fixture.root.join("rules.conf"));
    fixture.launch(&mut command);
    fixture.exchange(
        &request("GET", "/", "legacy-deny", "X-Rust-Phase: 1\r\n", ""),
        403,
    );
    assert_eq!(fixture.upstream.count.load(Ordering::Relaxed), 0);
    fixture.stop();
}

#[test]
fn configured_transaction_header_and_operator_identity_are_used() {
    let mut fixture = Fixture::new("", RULES);
    let config = fixture.root.join("runtime.conf");
    let contents = fs::read_to_string(&config).unwrap().replace(
        "transaction_id_header=x-request-id",
        "transaction_id_header=x-correlation-id",
    );
    fs::write(config, contents).unwrap();
    let mut command = fixture.command();
    fixture.launch(&mut command);
    let id = "a".repeat(80);
    fixture.exchange(
        &request(
            "GET",
            "/",
            "unused-request-id",
            &format!("X-Correlation-ID: {id}\r\nX-MSConnector-Run-ID: client-spoof\r\n"),
            "",
        ),
        200,
    );
    fixture.stop();
    let transactions = fixture.events();
    assert_eq!(transactions.len(), 1);
    assert_eq!(transactions[&id].len(), 5);
    assert!(!fs::read_to_string(fixture.root.join("events.jsonl"))
        .unwrap()
        .contains("client-spoof"));
}

#[test]
fn configured_header_budget_refuses_and_then_recovers() {
    let mut fixture = Fixture::start("max_header_count=2", RULES);
    fixture.exchange(
        "GET / HTTP/1.1\r\nHost: example.test\r\nX-One: one\r\nX-Two: two\r\n\r\n",
        431,
    );
    assert_eq!(fixture.upstream.count.load(Ordering::Relaxed), 0);
    fixture.exchange(
        "GET / HTTP/1.1\r\nHost: example.test\r\nX-Request-ID: after-header-limit\r\n\r\n",
        200,
    );
    fixture.stop();
    assert_eq!(fixture.events().len(), 1);
}

#[test]
fn native_request_body_reject_is_not_an_ordinary_rule_or_host_limit() {
    let rules = format!("{RULES}SecRequestBodyLimit 8\nSecRequestBodyNoFilesLimit 8\nSecRequestBodyLimitAction Reject\n");
    let mut fixture = Fixture::start("", &rules);
    fixture.exchange(
        &request(
            "POST",
            "/",
            "request-native-limit",
            "",
            "marker=abcdefghijklmnop",
        ),
        403,
    );
    assert_eq!(fixture.upstream.count.load(Ordering::Relaxed), 0);
    fixture.stop();
    let transactions = fixture.events();
    let rows = &transactions["request-native-limit"];
    assert!(rows.iter().any(|row| row["event"] == "body_limit"));
    assert_eq!(rows.last().unwrap()["cleanup_reason"], "transaction_error");
}

#[test]
fn native_response_body_reject_enforces_before_commit_under_safe_mode() {
    let rules = format!("{RULES}SecResponseBodyLimit 4\nSecResponseBodyLimitAction Reject\n");
    let mut fixture = Fixture::new("", &rules);
    let config = fixture.root.join("runtime.conf");
    fs::write(
        &config,
        fs::read_to_string(&config)
            .unwrap()
            .replace("phase4_mode=off", "phase4_mode=safe"),
    )
    .unwrap();
    let mut command = fixture.command();
    fixture.launch(&mut command);
    let response = fixture.exchange(&request("GET", "/", "response-native-limit", "", ""), 403);
    assert!(!response.ends_with(b"ordinary"));
    fixture.stop();
    let transactions = fixture.events();
    let rows = &transactions["response-native-limit"];
    assert!(rows.iter().any(|row| row["event"] == "body_limit"));
    assert_eq!(rows.last().unwrap()["cleanup_reason"], "transaction_error");
}

#[test]
fn bodyless_statuses_head_and_chunked_response_preserve_http_semantics() {
    let mut fixture = Fixture::start("", RULES);
    for (method, path, status, id) in [
        ("HEAD", "/head", 200, "head"),
        ("GET", "/empty", 204, "empty"),
        ("GET", "/not-modified", 304, "not-modified"),
    ] {
        let response = fixture.exchange(&request(method, path, id, "", ""), status);
        assert!(response.ends_with(b"\r\n\r\n"));
        let headers = String::from_utf8(response).unwrap().to_ascii_lowercase();
        if method == "HEAD" {
            assert!(headers.contains("content-length: 7\r\n"));
        } else if status == 204 {
            assert!(!headers.contains("content-length:"));
        } else {
            // RFC 9110 8.6 permits an omitted 304 length. The retained Hyper
            // transport omits it; if present it must describe the representation.
            // This does not claim byte-preserving C transport parity.
            for value in headers
                .lines()
                .filter_map(|line| line.strip_prefix("content-length:"))
            {
                assert_eq!(value.trim(), "7");
            }
        }
    }
    assert!(fixture
        .exchange(&request("GET", "/chunked", "chunked", "", ""), 200)
        .ends_with(b"ordinary"));
    fixture.stop();
    assert_eq!(fixture.events().len(), 4);
}

#[test]
fn invalid_upstream_body_and_connection_metadata_keep_protocol_error_cleanup() {
    let mut fixture = Fixture::start("", RULES);
    for path in ["/broken-body", "/bad-connection"] {
        fixture.exchange(&request("GET", path, &path[1..], "", ""), 502);
    }
    fixture.stop();
    let transactions = fixture.events();
    for rows in transactions.values() {
        assert!(rows.iter().any(|row| row["event"] == "protocol_error"));
        assert_eq!(rows.last().unwrap()["cleanup_reason"], "transaction_error");
    }
}

#[test]
fn host_assembly_limit_and_unsupported_trailers_keep_distinct_failures() {
    let mut fixture = Fixture::start("", RULES);
    fixture.exchange(
        &request("POST", "/", "host-limit", "", &"x".repeat(1024 * 1024 + 1)),
        413,
    );
    fixture.exchange("POST / HTTP/1.1\r\nHost: example.test\r\nX-Request-ID: chunked-deny\r\nContent-Type: application/x-www-form-urlencoded\r\nTransfer-Encoding: chunked\r\n\r\nc\r\nmarker=rust-\r\n7\r\nphase-2\r\n0\r\n\r\n", 403);
    fixture.exchange("POST / HTTP/1.1\r\nHost: example.test\r\nX-Request-ID: trailers\r\nTransfer-Encoding: chunked\r\nTrailer: X-Finish\r\n\r\n1\r\nx\r\n0\r\nX-Finish: final\r\n\r\n", 400);
    assert_eq!(fixture.upstream.count.load(Ordering::Relaxed), 0);
    fixture.stop();
    let transactions = fixture.events();
    assert!(transactions["host-limit"]
        .iter()
        .any(|row| row["event"] == "body_limit"));
    assert!(transactions["trailers"]
        .iter()
        .any(|row| row["event"] == "protocol_error"));
    for id in ["host-limit", "trailers"] {
        assert_eq!(
            transactions[id].last().unwrap()["cleanup_reason"],
            "transaction_error"
        );
    }
    assert_eq!(
        transactions["chunked-deny"].last().unwrap()["cleanup_reason"],
        "normal"
    );
}

#[test]
fn exchange_timeout_reaches_the_original_runtime_transaction() {
    let mut fixture = Fixture::start("", RULES);
    let mut stream = fixture.connect();
    stream.write_all(b"POST / HTTP/1.1\r\nHost: example.test\r\nX-Request-ID: timed-out\r\nContent-Length: 2\r\n\r\nx").unwrap();
    assert!(read_response(&mut stream).starts_with(b"HTTP/1.1 504 "));
    fixture.stop();
    let transactions = fixture.events();
    assert!(transactions["timed-out"]
        .iter()
        .any(|row| row["event"] == "engine_timeout"));
    assert_eq!(
        transactions["timed-out"].last().unwrap()["cleanup_reason"],
        "transaction_error"
    );
}

#[test]
fn sigterm_cancels_pending_body_once_without_inventing_a_client_disconnect() {
    let mut fixture = Fixture::start("", RULES);
    let mut stream = fixture.connect();
    stream.write_all(b"POST / HTTP/1.1\r\nHost: example.test\r\nX-Request-ID: interrupted\r\nContent-Length: 2\r\n\r\nx").unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while !fs::read_to_string(fixture.root.join("events.jsonl"))
        .unwrap()
        .contains("interrupted")
    {
        assert!(Instant::now() < deadline, "P1 admission deadline");
        thread::sleep(Duration::from_millis(2));
    }
    fixture.stop();
    let transactions = fixture.events();
    assert!(transactions["interrupted"]
        .iter()
        .any(|row| row["event"] == "connector_error"));
    assert_eq!(
        transactions["interrupted"].last().unwrap()["cleanup_reason"],
        "transaction_error"
    );
}

#[test]
fn startup_refuses_ambiguous_selectors_invalid_rules_and_nonstreaming_modes_privately() {
    for case in [
        "ambiguous",
        "missing",
        "invalid-rules",
        "buffered-request",
        "buffered-response",
        "invalid-run-id",
    ] {
        let fixture = Fixture::new("", RULES);
        let mut command = fixture.command();
        let config = fixture.root.join("runtime.conf");
        match case {
            "ambiguous" => {
                command.env("LIGHTTPD_STOCK_RULES_FILE", fixture.root.join("rules.conf"));
            }
            "missing" => {
                command.env_remove("LIGHTTPD_STOCK_RUNTIME_CONFIG");
            }
            "invalid-rules" => {
                fs::write(
                    fixture.root.join("rules.conf"),
                    "InvalidPrivateConnectorDirective On\n",
                )
                .unwrap();
            }
            "buffered-request" => {
                fs::write(
                    &config,
                    fs::read_to_string(&config)
                        .unwrap()
                        .replace("request_body_mode=streaming", "request_body_mode=buffered"),
                )
                .unwrap();
            }
            "buffered-response" => {
                fs::write(
                    &config,
                    fs::read_to_string(&config).unwrap().replace(
                        "response_body_mode=streaming",
                        "response_body_mode=buffered",
                    ),
                )
                .unwrap();
            }
            "invalid-run-id" => {
                command.env(
                    "MSCONNECTOR_LIGHTTPD_STOCK_RUN_ID",
                    "private invalid run id",
                );
            }
            _ => unreachable!(),
        }
        let mut child = command.spawn().unwrap();
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(!status.success(), "startup must fail: {case}");
                break;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("startup refusal deadline");
            }
            thread::sleep(Duration::from_millis(2));
        }
        let stderr = fs::read_to_string(fixture.root.join("stderr")).unwrap();
        assert!(!stderr.contains("InvalidPrivateConnectorDirective"));
        assert!(!stderr.contains("private invalid run id"));
        assert!(!stderr.contains(&fixture.root.to_string_lossy().to_string()));
        assert!(!stderr.contains("listening on"));
    }
}
