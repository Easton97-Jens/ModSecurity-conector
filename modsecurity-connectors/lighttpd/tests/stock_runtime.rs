// SPDX-License-Identifier: Apache-2.0
//! Actual HTTP executable/SDK tests; these do not qualify a lighttpd host.
#![cfg(feature = "native-engine")]
#![forbid(unsafe_code)]

use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, DirBuilder, File},
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Condvar, Mutex,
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
    bodies: Arc<Mutex<Vec<(usize, String)>>>,
    release: Arc<(Mutex<bool>, Condvar)>,
    worker: Option<JoinHandle<()>>,
}

impl Upstream {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let count = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let bodies = Arc::new(Mutex::new(Vec::new()));
        let received = Arc::clone(&bodies);
        let release = Arc::new((Mutex::new(false), Condvar::new()));
        let origin_release = Arc::clone(&release);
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
                        let Some((request, length, digest)) = read_request(&mut stream) else {
                            continue;
                        };
                        observed.fetch_add(1, Ordering::Relaxed);
                        received.lock().unwrap().push((length, digest));
                        let path = request.split_whitespace().nth(1).unwrap();
                        if matches!(path, "/barrier-rule" | "/barrier-limit") {
                            if stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nTransfer-Encoding: chunked\r\n\r\n6\r\nfirst:\r\n").is_err() {
                                continue;
                            }
                            let (ready, wake) = &*origin_release;
                            let (guard, timed) = wake
                                .wait_timeout_while(
                                    ready.lock().unwrap(),
                                    Duration::from_secs(3),
                                    |released| !*released,
                                )
                                .unwrap();
                            if timed.timed_out() || !*guard {
                                continue;
                            }
                            let tail = if path == "/barrier-rule" {
                                b"c\r\nrust-phase-4\r\n0\r\n\r\n".as_slice()
                            } else {
                                b"10\r\nabcdefghijklmnop\r\n0\r\n\r\n".as_slice()
                            };
                            let _ = stream.write_all(tail);
                            continue;
                        }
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
                            "/interim" => b"HTTP/1.1 103 Early Hints\r\nLink: </static>\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 8\r\n\r\nordinary",
                            "/close" => b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\n\r\nordinary",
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
            bodies,
            release,
            worker: Some(worker),
        }
    }
}

impl Drop for Upstream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        *self.release.0.lock().unwrap() = true;
        self.release.1.notify_all();
        self.worker.take().unwrap().join().unwrap();
    }
}

fn read_request(stream: &mut TcpStream) -> Option<(String, usize, String)> {
    let mut bytes = Vec::new();
    let mut buffer = [0; 4096];
    loop {
        let count = stream.read(&mut buffer).ok()?;
        if count == 0 || bytes.len() + count > 4 * 1024 * 1024 {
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
                return Some((
                    headers.to_owned(),
                    length,
                    digest(&bytes[end + 4..end + 4 + length]),
                ));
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
            .env_remove("LIGHTTPD_STOCK_SPOOL_DIRECTORY")
            .env_remove("LIGHTTPD_STOCK_SPOOL_CAPACITY_BYTES")
            .env_remove("LIGHTTPD_STOCK_SPOOL_FREE_RESERVE_BYTES")
            .env_remove("LIGHTTPD_STOCK_TIMEOUT_MS")
            .env_remove("STOCK_SIDECAR_RECEIPT_PATH")
            .env_remove("STOCK_SIDECAR_RECEIPT_BINDING")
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
        assert_eq!(
            final_status(&response),
            expected,
            "actual final HTTP status"
        );
        response
    }

    fn wait_event(&self, id: &str, event: &str) {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            if fs::read_to_string(self.root.join("events.jsonl"))
                .unwrap()
                .lines()
                .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
                .any(|row| row["transaction_id"] == id && row["event"] == event)
            {
                return;
            }
            assert!(Instant::now() < deadline, "expected original Runtime event");
            thread::sleep(Duration::from_millis(2));
        }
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
            assert!(
                rows.iter()
                    .filter(|row| row["actual_action"]
                        .as_str()
                        .is_some_and(|action| !action.is_empty()))
                    .count()
                    <= 1
            );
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

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn final_status(mut response: &[u8]) -> u16 {
    loop {
        let mut headers = [httparse::EMPTY_HEADER; 256];
        let mut parsed = httparse::Response::new(&mut headers);
        let httparse::Status::Complete(length) = parsed.parse(response).unwrap() else {
            panic!("complete HTTP response head");
        };
        let status = parsed.code.unwrap();
        if status >= 200 {
            return status;
        }
        response = &response[length..];
    }
}

fn body(response: &[u8]) -> &[u8] {
    let start = response
        .windows(4)
        .position(|part| part == b"\r\n\r\n")
        .unwrap()
        + 4;
    &response[start..]
}

// Independent established HTTP parser, rather than the product's decoder.
fn decoded_chunks(response: &[u8]) -> (Vec<u8>, bool) {
    let mut remaining = body(response);
    let mut entity = Vec::new();
    loop {
        let httparse::Status::Complete((prefix, size)) =
            httparse::parse_chunk_size(remaining).unwrap()
        else {
            return (entity, false);
        };
        remaining = &remaining[prefix..];
        let size = usize::try_from(size).unwrap();
        if size == 0 {
            assert!(remaining.is_empty() || remaining == b"\r\n" || remaining == b"\r");
            return (entity, remaining == b"\r\n");
        }
        if remaining.len() < size + 2 {
            return (entity, false);
        }
        entity.extend_from_slice(&remaining[..size]);
        assert_eq!(&remaining[size..size + 2], b"\r\n");
        remaining = &remaining[size + 2..];
    }
}

fn host_action(
    rows: &[serde_json::Value],
    action: &str,
    status: u16,
    aborted: bool,
    committed: bool,
) {
    let actions: Vec<_> = rows
        .iter()
        .filter(|row| {
            row["actual_action"]
                .as_str()
                .is_some_and(|action| !action.is_empty())
        })
        .collect();
    assert_eq!(actions.len(), 1, "one observed physical outcome");
    let row = actions[0];
    assert_eq!(row["actual_action"], action);
    assert_eq!(row["visible_http_status"], status);
    assert_eq!(row["connection_aborted"], aborted);
    assert_eq!(row["response_committed"], committed);
}

fn no_peer_disconnects(rows: &[serde_json::Value]) {
    for row in rows {
        assert_eq!(row["client_disconnected"], false);
        assert_eq!(row["upstream_disconnected"], false);
    }
}

#[test]
fn actual_binary_enforces_early_phases_and_preserves_late_off_mode() {
    let mut fixture = Fixture::start("", RULES);
    for (phase, path, headers, body) in [
        (1, "/", "X-Rust-Phase: 1\r\n", ""),
        (2, "/", "", "marker=rust-phase-2"),
        (3, "/phase3", "", ""),
    ] {
        let response = fixture.exchange(
            &request("POST", path, &format!("phase-{phase}"), headers, body),
            403,
        );
        assert!(!response.windows(12).any(|bytes| bytes == b"rust-phase-4"));
    }
    let late = fixture.exchange(&request("GET", "/phase4", "phase-4", "", ""), 200);
    assert_eq!(body(&late), b"rust-phase-4");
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
        if phase < 4 {
            host_action(
                &transactions[&format!("phase-{phase}")],
                "deny",
                403,
                false,
                false,
            );
        }
    }
    host_action(&transactions["phase-4"], "log_only", 200, false, true);
    host_action(&transactions["redirect"], "redirect", 307, false, false);
    assert_eq!(transactions["allowed"].len(), 5);
    assert!(transactions
        .values()
        .all(|rows| rows.last().unwrap()["cleanup_reason"] == "normal"));
    for rows in transactions.values() {
        no_peer_disconnects(rows);
    }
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
    no_peer_disconnects(&transactions[&id]);
    assert!(!fs::read_to_string(fixture.root.join("events.jsonl"))
        .unwrap()
        .contains("client-spoof"));
}

#[test]
fn configured_header_budget_refuses_and_then_recovers() {
    let mut fixture = Fixture::start("max_header_count=2", RULES);
    fixture.exchange(
        "GET / HTTP/1.1\r\nHost: example.test\r\nX-One: one\r\nX-Two: two\r\n\r\n",
        400,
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
    host_action(rows, "deny", 403, false, false);
    no_peer_disconnects(rows);
}

#[test]
fn native_response_body_reject_stops_chunked_completion_even_under_safe_mode() {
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
    let response = fixture.exchange(
        &request("GET", "/chunked", "response-native-limit", "", ""),
        200,
    );
    assert!(
        !decoded_chunks(&response).1,
        "native Reject must withhold successful chunk termination"
    );
    fixture.stop();
    let transactions = fixture.events();
    let rows = &transactions["response-native-limit"];
    assert!(rows.iter().any(|row| row["event"] == "body_limit"));
    assert_eq!(rows.last().unwrap()["cleanup_reason"], "transaction_error");
    host_action(rows, "abort_connection", 0, true, true);
    no_peer_disconnects(rows);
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
        if method == "HEAD" || status == 304 {
            assert!(headers.contains("content-length: 7\r\n"));
        } else if status == 204 {
            assert!(!headers.contains("content-length:"));
        }
    }
    let chunked = fixture.exchange(&request("GET", "/chunked", "chunked", "", ""), 200);
    assert_eq!(decoded_chunks(&chunked), (b"ordinary".to_vec(), true));
    let close = fixture.exchange(&request("GET", "/close", "close", "", ""), 200);
    assert_eq!(body(&close), b"ordinary");
    let interim = fixture.exchange(&request("GET", "/interim", "interim", "", ""), 200);
    assert!(interim.starts_with(b"HTTP/1.1 103 "));
    assert_eq!(
        interim
            .windows(13)
            .filter(|part| *part == b"HTTP/1.1 200 ")
            .count(),
        1
    );
    assert!(interim.ends_with(b"ordinary"));
    fixture.stop();
    assert_eq!(fixture.events().len(), 6);
}

#[test]
fn premature_upstream_eof_and_invalid_headers_keep_distinct_causes() {
    let mut fixture = Fixture::start("", RULES);
    let broken = fixture.exchange(&request("GET", "/broken-body", "broken-body", "", ""), 200);
    assert_eq!(body(&broken), b"abc");
    assert!(!broken.windows(13).any(|part| part == b"HTTP/1.1 502 "));
    fixture.exchange(
        &request("GET", "/bad-connection", "bad-connection", "", ""),
        502,
    );
    fixture.stop();
    let transactions = fixture.events();
    assert!(transactions["broken-body"]
        .iter()
        .any(|row| row["event"] == "upstream_disconnect"));
    assert!(
        transactions["broken-body"].last().unwrap()["upstream_disconnected"]
            .as_bool()
            .unwrap()
    );
    assert!(transactions["broken-body"]
        .iter()
        .all(|row| row["client_disconnected"] == false));
    host_action(
        &transactions["broken-body"],
        "abort_connection",
        0,
        true,
        true,
    );
    assert!(transactions["bad-connection"]
        .iter()
        .any(|row| row["event"] == "protocol_error"));
    no_peer_disconnects(&transactions["bad-connection"]);
    assert_eq!(
        transactions["broken-body"].last().unwrap()["cleanup_reason"],
        "upstream_disconnect"
    );
    assert_eq!(
        transactions["bad-connection"].last().unwrap()["cleanup_reason"],
        "transaction_error"
    );
}

#[test]
fn private_spool_replays_more_than_one_mib_and_rejects_trailers() {
    let rules = format!("{RULES}SecRequestBodyLimit 4194304\nSecRequestBodyNoFilesLimit 4194304\n");
    let mut fixture = Fixture::start("", &rules);
    let large = "x".repeat(1024 * 1024 + 1);
    fixture.exchange(&request("POST", "/", "large-request", "", &large), 200);
    fixture.exchange("POST / HTTP/1.1\r\nHost: example.test\r\nX-Request-ID: chunked-deny\r\nContent-Type: application/x-www-form-urlencoded\r\nTransfer-Encoding: chunked\r\n\r\nc\r\nmarker=rust-\r\n7\r\nphase-2\r\n0\r\n\r\n", 403);
    fixture.exchange("POST / HTTP/1.1\r\nHost: example.test\r\nX-Request-ID: trailers\r\nTransfer-Encoding: chunked\r\n\r\n1\r\nx\r\n0\r\nX-Finish: final\r\n\r\n", 400);
    assert_eq!(fixture.upstream.count.load(Ordering::Relaxed), 1);
    assert_eq!(
        *fixture.upstream.bodies.lock().unwrap(),
        vec![(large.len(), digest(large.as_bytes()))]
    );
    fixture.stop();
    let transactions = fixture.events();
    assert!(!transactions["large-request"]
        .iter()
        .any(|row| row["event"] == "body_limit"));
    assert!(transactions["trailers"]
        .iter()
        .any(|row| row["event"] == "protocol_error"));
    assert_eq!(
        transactions["large-request"].last().unwrap()["cleanup_reason"],
        "normal"
    );
    assert_eq!(
        transactions["trailers"].last().unwrap()["cleanup_reason"],
        "transaction_error"
    );
    assert_eq!(
        transactions["chunked-deny"].last().unwrap()["cleanup_reason"],
        "normal"
    );
}

#[test]
fn exchange_timeout_reaches_the_original_runtime_transaction() {
    let mut fixture = Fixture::new("", RULES);
    let mut command = fixture.command();
    command.env("LIGHTTPD_STOCK_TIMEOUT_MS", "200");
    fixture.launch(&mut command);
    let mut stream = fixture.connect();
    stream.write_all(b"POST / HTTP/1.1\r\nHost: example.test\r\nX-Request-ID: timed-out\r\nContent-Length: 2\r\n\r\nx").unwrap();
    assert!(
        read_response(&mut stream).is_empty(),
        "an expired exchange cannot promise another successful write"
    );
    fixture.stop();
    let transactions = fixture.events();
    assert!(transactions["timed-out"]
        .iter()
        .any(|row| row["event"] == "engine_timeout"));
    assert_eq!(
        transactions["timed-out"].last().unwrap()["cleanup_reason"],
        "transaction_error"
    );
    host_action(
        &transactions["timed-out"],
        "abort_connection",
        0,
        true,
        false,
    );
    no_peer_disconnects(&transactions["timed-out"]);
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
    host_action(
        &transactions["interrupted"],
        "abort_connection",
        0,
        true,
        false,
    );
    no_peer_disconnects(&transactions["interrupted"]);
}

#[test]
fn actual_first_byte_precedes_eos_and_late_actions_match_delivery() {
    for (mode, native_reject, action, complete) in [
        ("off", false, "log_only", true),
        ("safe", false, "log_only", true),
        ("strict", false, "abort_connection", false),
        ("safe", true, "abort_connection", false),
    ] {
        let rules = if native_reject {
            format!("{RULES}SecResponseBodyLimit 8\nSecResponseBodyLimitAction Reject\n")
        } else {
            RULES.to_owned()
        };
        let mut fixture = Fixture::new("", &rules);
        let config = fixture.root.join("runtime.conf");
        fs::write(
            &config,
            fs::read_to_string(&config)
                .unwrap()
                .replace("phase4_mode=off", &format!("phase4_mode={mode}")),
        )
        .unwrap();
        let mut command = fixture.command();
        fixture.launch(&mut command);
        let mut stream = fixture.connect();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let path = if native_reject {
            "/barrier-limit"
        } else {
            "/barrier-rule"
        };
        stream
            .write_all(request("GET", path, "barrier", "", "").as_bytes())
            .unwrap();
        let started = Instant::now();
        let mut response = Vec::new();
        let mut buffer = [0; 1024];
        while !response.ends_with(b"first:\r\n") {
            let count = stream.read(&mut buffer).unwrap();
            assert_ne!(
                count, 0,
                "client must observe a real prefix before origin EOS"
            );
            response.extend_from_slice(&buffer[..count]);
            assert!(response.len() < 4096);
        }
        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(
            !*fixture.upstream.release.0.lock().unwrap(),
            "origin still holds final data/EOS"
        );
        assert_eq!(decoded_chunks(&response), (b"first:".to_vec(), false));
        *fixture.upstream.release.0.lock().unwrap() = true;
        fixture.upstream.release.1.notify_all();
        response.extend_from_slice(&read_response(&mut stream));
        assert_eq!(final_status(&response), 200);
        let (entity, framing_complete) = decoded_chunks(&response);
        assert_eq!(framing_complete, complete);
        if native_reject {
            assert!(entity.starts_with(b"first:"));
        } else {
            // Strict can stop framing after all fixture payload bytes arrived.
            assert_eq!(entity, b"first:rust-phase-4");
        }
        fixture.stop();
        let transactions = fixture.events();
        let rows = &transactions["barrier"];
        host_action(
            rows,
            action,
            if complete { 200 } else { 0 },
            !complete,
            true,
        );
        no_peer_disconnects(rows);
        if native_reject {
            assert!(rows.iter().any(|row| row["event"] == "body_limit"));
            assert_eq!(rows.last().unwrap()["cleanup_reason"], "transaction_error");
        } else {
            assert!(rows.iter().any(|row| row["rule_id"] == "9604"));
            assert_eq!(rows.last().unwrap()["cleanup_reason"], "normal");
        }
    }
}

#[test]
fn concurrent_request_spool_quota_refuses_then_releases_and_recovers() {
    let mut fixture = Fixture::new("", RULES);
    let mut command = fixture.command();
    command.env("LIGHTTPD_STOCK_SPOOL_CAPACITY_BYTES", "4096");
    fixture.launch(&mut command);
    let mut first = fixture.connect();
    first.write_all(b"POST / HTTP/1.1\r\nHost: example.test\r\nX-Request-ID: holds-quota\r\nContent-Length: 4096\r\n\r\nx").unwrap();
    // P1 is emitted just before the non-yielding disk reservation; observing it
    // and another exchange's admission therefore reaches the charged state.
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if fs::read_to_string(fixture.root.join("events.jsonl"))
            .unwrap()
            .contains("holds-quota")
        {
            break;
        }
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(2));
    }
    fixture.exchange(
        &request("POST", "/", "quota-refused", "", &"y".repeat(4096)),
        503,
    );
    assert_eq!(fixture.upstream.count.load(Ordering::Relaxed), 0);
    first.write_all(&vec![b'x'; 4095]).unwrap();
    assert_eq!(final_status(&read_response(&mut first)), 200);
    fixture.exchange(&request("POST", "/", "quota-recovered", "", "ok"), 200);
    assert_eq!(fixture.upstream.count.load(Ordering::Relaxed), 2);
    fixture.stop();
    let transactions = fixture.events();
    let refused = &transactions["quota-refused"];
    assert!(refused.iter().any(|row| row["event"] == "connector_error"));
    assert!(!refused.iter().any(|row| row["event"] == "body_limit"));
    host_action(refused, "deny", 503, false, false);
    assert_eq!(
        refused.last().unwrap()["cleanup_reason"],
        "transaction_error"
    );
    assert_eq!(
        transactions["holds-quota"].last().unwrap()["cleanup_reason"],
        "normal"
    );
    assert_eq!(
        transactions["quota-recovered"].last().unwrap()["cleanup_reason"],
        "normal"
    );
    assert!(!fs::read_dir(&fixture.root).unwrap().any(|entry| entry
        .unwrap()
        .file_name()
        .to_string_lossy()
        .starts_with("spool-")));
}

#[test]
fn native_process_partial_still_replays_the_complete_client_request() {
    let rules = format!("{RULES}SecRequestBodyLimit 8\nSecRequestBodyNoFilesLimit 8\nSecRequestBodyLimitAction ProcessPartial\n");
    let mut fixture = Fixture::start("", &rules);
    let payload = "x".repeat(65537);
    fixture.exchange(
        &request("POST", "/", "partial-inspection", "", &payload),
        200,
    );
    assert_eq!(
        *fixture.upstream.bodies.lock().unwrap(),
        vec![(payload.len(), digest(payload.as_bytes()))]
    );
    fixture.stop();
    let transactions = fixture.events();
    let rows = &transactions["partial-inspection"];
    assert_eq!(rows.last().unwrap()["cleanup_reason"], "normal");
    assert!(rows
        .iter()
        .any(|row| row["event"] == "body_limit" && row["body_limit_outcome"] == "process_partial"));
}

#[test]
fn request_half_close_and_actual_reset_keep_distinct_runtime_outcomes() {
    let mut fixture = Fixture::start("", RULES);
    let mut normal = fixture.connect();
    normal
        .write_all(request("POST", "/", "half-closed", "", "ok").as_bytes())
        .unwrap();
    normal.shutdown(std::net::Shutdown::Write).unwrap();
    let response = read_response(&mut normal);
    assert_eq!(final_status(&response), 200);
    assert_eq!(body(&response), b"ordinary");
    let mut interrupted = fixture.connect();
    interrupted.write_all(b"POST / HTTP/1.1\r\nHost: example.test\r\nX-Request-ID: peer-reset\r\nContent-Length: 2\r\n\r\nx").unwrap();
    fixture.wait_event("peer-reset", "phase_complete");
    rustix::net::sockopt::set_socket_linger(&interrupted, Some(Duration::ZERO)).unwrap();
    drop(interrupted);
    fixture.wait_event("peer-reset", "transaction_cleanup");
    fixture.stop();
    let transactions = fixture.events();
    no_peer_disconnects(&transactions["half-closed"]);
    assert_eq!(
        transactions["half-closed"].last().unwrap()["cleanup_reason"],
        "normal"
    );
    let rows = &transactions["peer-reset"];
    assert!(rows.iter().any(|row| row["event"] == "client_cancel"));
    assert!(rows
        .iter()
        .all(|row| row["event"] != "engine_timeout" && row["upstream_disconnected"] == false));
    assert_eq!(rows.last().unwrap()["client_disconnected"], true);
    assert_eq!(rows.last().unwrap()["cleanup_reason"], "client_cancel");
    for row in rows.iter().filter(|row| {
        row["actual_action"]
            .as_str()
            .is_some_and(|action| !action.is_empty())
    }) {
        // A dead peer need not permit shutdown. Only an observed owned stop
        // may produce the corresponding physical outcome.
        assert_eq!(row["actual_action"], "abort_connection");
        assert_eq!(row["visible_http_status"], 0);
        assert_eq!(row["connection_aborted"], true);
    }
}

#[test]
fn canonical_cli_and_final_live_receipts_preserve_operator_binding() {
    // Public fixed test vectors; hashing checks functional interoperability.
    assert_eq!(
        digest(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    for deny in [false, true] {
        let mut fixture = Fixture::new("", RULES);
        let port = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = port.local_addr().unwrap();
        drop(port);
        let receipt = fixture.root.join("receipt.json");
        let binding = "a".repeat(64);
        let mut command = fixture.command();
        command
            .env("LIGHTTPD_STOCK_RUNTIME_CONFIG", "ignored-legacy-config")
            .env("LIGHTTPD_STOCK_RULES_FILE", "ignored-legacy-rules")
            .env("STOCK_SIDECAR_RECEIPT_PATH", &receipt)
            .env("STOCK_SIDECAR_RECEIPT_BINDING", &binding)
            .arg("--config")
            .arg(fixture.root.join("runtime.conf"))
            .arg("--listen")
            .arg(address.to_string())
            .arg("--upstream")
            .arg(fixture.upstream.address.to_string())
            .arg("--spool-directory")
            .arg(&fixture.root)
            .args([
                "--spool-capacity-bytes",
                "8388608",
                "--spool-free-reserve-bytes",
                "1048576",
                "--timeout-ms",
                "2000",
            ]);
        fixture.launch(&mut command);
        let headers = if deny { "X-Rust-Phase: 1\r\n" } else { "" };
        fixture.exchange(
            &request("POST", "/", "live-receipt", headers, "marker=ordinary"),
            if deny { 403 } else { 200 },
        );
        let deadline = Instant::now() + Duration::from_secs(2);
        while !receipt.exists() {
            assert!(
                Instant::now() < deadline,
                "live snapshot receipt publication"
            );
            thread::sleep(Duration::from_millis(2));
        }
        let original = fs::read(&receipt).unwrap();
        fixture.exchange(&request("GET", "/", "cannot-overwrite", "", ""), 200);
        fixture.stop();
        assert_eq!(
            fs::read(&receipt).unwrap(),
            original,
            "one-shot receipt is never replaced"
        );
        assert_eq!(
            fs::metadata(&receipt).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert!(original.len() < 4096 && original.ends_with(b"\n"));
        let record: serde_json::Value = serde_json::from_slice(&original).unwrap();
        assert_eq!(record["transaction_id_sha256"], digest(b"live-receipt"));
        assert_eq!(record["receipt_binding_sha256"], digest(binding.as_bytes()));
        assert_eq!(record["cleanup_complete"], true);
        assert_eq!(record["payloads_persisted"], false);
        assert_eq!(record["opaque_handles_persisted"], false);
        assert_eq!(record["schema_version"], if deny { 2 } else { 1 });
        assert_eq!(
            record["engine_decision"],
            if deny { "block" } else { "allow" }
        );
        if deny {
            assert_eq!(record["contract_action"], "deny");
            assert_eq!(record["observed_phase_sequence"], serde_json::json!(["P1"]));
            assert!(record.get("actual_host_action").is_none());
        } else {
            assert_eq!(
                record["observed_phase_sequence"],
                serde_json::json!(["P1", "P2", "P3", "P4"])
            );
            assert_eq!(record["visible_http_status"], 200);
            assert_eq!(record["actual_host_action"], "allow");
            assert_eq!(record["request_body_bytes"], 15);
            assert_eq!(record["response_body_bytes"], 8);
        }
        let text = std::str::from_utf8(&original).unwrap();
        assert!(
            !text.contains("marker=ordinary")
                && !text.contains("live-receipt")
                && !text.contains(&binding)
        );
        assert_eq!(fixture.events().len(), 2);
    }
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
