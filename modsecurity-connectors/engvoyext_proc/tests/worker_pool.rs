// SPDX-License-Identifier: Apache-2.0
//! Actual SDK/process/stream ownership checks for the explicit direct pool.
#![cfg(all(target_os = "linux", feature = "native-engine"))]
#![forbid(unsafe_code)]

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
use std::{
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::Stdio,
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, BufReader},
    net::UnixStream,
    process::{Child, Command},
    sync::mpsc,
    task::JoinHandle,
    time::timeout,
};
use tokio_stream::wrappers::ReceiverStream;
use tonic::{transport::Channel, Code, Request, Streaming};

struct Fixture(PathBuf);
static NEXT_FIXTURE: AtomicUsize = AtomicUsize::new(0);
impl Fixture {
    fn new() -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        Self::at(stamp)
    }
    fn at(stamp: u128) -> Self {
        // A wall-clock sample can be equal across parallel test threads.
        let mut current = NEXT_FIXTURE.load(Ordering::Relaxed);
        let sequence = loop {
            let next = current
                .checked_add(1)
                .expect("fixture identity sequence exhausted");
            match NEXT_FIXTURE.compare_exchange_weak(
                current,
                next,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(previous) => break previous,
                Err(observed) => current = observed,
            }
        };
        let directory =
            std::env::temp_dir().join(format!("ewp-{}-{stamp}-{sequence}", std::process::id()));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&directory)
            .unwrap();
        fs::write(directory.join("rules.conf"), "SecRuleEngine On\nSecRequestBodyAccess On\nSecResponseBodyAccess On\nSecResponseBodyMimeType text/plain\nSecRule REQUEST_HEADERS:X-Worker-Test \"@streq deny\" \"id:9101,phase:1,deny,status:403\"\nSecRule ARGS_POST:probe \"@streq body-deny\" \"id:9102,phase:2,deny,status:403\"\n").unwrap();
        fs::write(directory.join("runtime.conf"), format!("enabled=on\nrules_file={}\ntransaction_id_header=x-request-id\nrequest_body_mode=streaming\nresponse_body_mode=streaming\nphase4_mode=off\nevent_path={}\n",directory.join("rules.conf").display(),directory.join("events.jsonl").display())).unwrap();
        Self(directory)
    }
    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_engvoyext_proc"));
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("ENGVOYEXT_PROC_") {
                command.env_remove(name);
            }
        }
        command
            .env("ENGVOYEXT_PROC_RUNTIME_CONFIG", self.0.join("runtime.conf"))
            .env("ENGVOYEXT_PROC_ENGINE_WORKERS", "2")
            .env("ENGVOYEXT_PROC_ENGINE_SOCKET_DIR", self.0.join("pool"))
            .env("ENGVOYEXT_PROC_LISTEN", "127.0.0.1:0")
            .env("ENGVOYEXT_PROC_MAX_ACTIVE_STREAMS", "2")
            .env("ENGVOYEXT_PROC_MAX_MESSAGE_BYTES", "4096")
            .env("ENGVOYEXT_PROC_WORKER_BUFFER_BYTES", "65536")
            .env("ENGVOYEXT_PROC_WORKER_SHUTDOWN_MS", "2000")
            .env("ENGVOYEXT_PROC_WORKER_STALL_MS", "3000")
            .env("MSCONNECTOR_ENVOY_NATIVE_RUN_ID", "worker-pool-fixture")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        command
    }
}

#[test]
fn simultaneous_fixtures_at_the_same_clock_tick_have_distinct_private_paths() {
    use std::{collections::BTreeSet, os::unix::fs::PermissionsExt, sync::Arc};

    let barrier = Arc::new(std::sync::Barrier::new(8));
    let threads: Vec<_> = (0..8)
        .map(|_| {
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                barrier.wait();
                Fixture::at(0)
            })
        })
        .collect();
    // Join every thread before asserting, including the pre-fix failure path.
    let results: Vec<_> = threads.into_iter().map(|thread| thread.join()).collect();
    let mut paths = BTreeSet::new();
    for fixture in results.iter().filter_map(|result| result.as_ref().ok()) {
        assert_eq!(
            fs::metadata(&fixture.0).unwrap().permissions().mode() & 0o777,
            0o700
        );
        paths.insert(fixture.0.clone());
        fs::remove_dir_all(&fixture.0).unwrap();
    }
    assert!(
        results.iter().all(Result::is_ok),
        "same-clock fixtures collided"
    );
    assert_eq!(paths.len(), 8);
}

fn pids(lines: &[String]) -> Vec<u32> {
    lines
        .iter()
        .filter_map(|line| {
            line.split("spawned pid=Some(")
                .nth(1)
                .and_then(|tail| tail.split(')').next())
                .and_then(|pid| pid.parse().ok())
        })
        .collect()
}
fn start_time(pid: u32) -> Option<String> {
    fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()?
        .rsplit_once(") ")?
        .1
        .split_whitespace()
        .nth(19)
        .map(str::to_owned)
}
struct Running {
    parent: Child,
    workers: Vec<(u32, String)>,
    address: String,
    logs: Option<JoinHandle<Vec<String>>>,
}
impl Drop for Running {
    fn drop(&mut self) {
        if let Some(logs) = &self.logs {
            logs.abort();
        }
        for (pid, original) in &self.workers {
            if start_time(*pid).as_ref() == Some(original) {
                let _ = std::process::Command::new("/bin/kill")
                    .arg("-KILL")
                    .arg(pid.to_string())
                    .status();
            }
        }
        let _ = self.parent.start_kill();
    }
}
impl Running {
    async fn start(fixture: &Fixture) -> Self {
        Self::start_command(fixture.command()).await
    }
    async fn start_command(mut command: Command) -> Self {
        let mut parent = command.spawn().unwrap();
        let mut lines = BufReader::new(parent.stderr.take().unwrap()).lines();
        let (address, observed) = timeout(Duration::from_secs(12), async {
            let mut observed = Vec::new();
            while let Some(line) = lines.next_line().await.unwrap() {
                let address = line
                    .split("process pool ready workers=2 listener=")
                    .nth(1)
                    .map(str::to_owned);
                observed.push(line);
                if let Some(address) = address {
                    return (format!("http://{address}"), observed);
                }
            }
            panic!("pool exited before readiness: {observed:?}");
        })
        .await
        .expect("pool readiness deadline");
        let children = pids(&observed);
        assert_eq!(children.len(), 2, "{observed:?}");
        assert_ne!(children[0], children[1]);
        let workers = children
            .into_iter()
            .map(|pid| {
                assert_ne!(Some(pid), parent.id());
                let maps = fs::read_to_string(format!("/proc/{pid}/maps")).unwrap();
                let selected =
                    fs::canonicalize(std::env::var("MODSECURITY_LIB_DIR").unwrap()).unwrap();
                assert!(
                    maps.lines()
                        .any(|line| line.contains(selected.to_str().unwrap())
                            && line.contains("libmodsecurity.so")),
                    "selected SDK missing from worker {pid}"
                );
                (pid, start_time(pid).unwrap())
            })
            .collect();
        let logs = tokio::spawn(async move {
            let mut observed = observed;
            while let Ok(Some(line)) = lines.next_line().await {
                observed.push(line);
            }
            observed
        });
        Self {
            parent,
            workers,
            address,
            logs: Some(logs),
        }
    }
    async fn finish(&mut self, success: bool) -> Vec<String> {
        let status = timeout(Duration::from_secs(12), self.parent.wait())
            .await
            .expect("pool exit deadline")
            .unwrap();
        let lines = timeout(Duration::from_secs(2), self.logs.take().unwrap())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(status.success(), success, "{lines:?}");
        for (pid, original) in &self.workers {
            assert_ne!(
                start_time(*pid).as_ref(),
                Some(original),
                "worker {pid} survived"
            );
        }
        lines
    }
    async fn terminate(&mut self) {
        assert!(Command::new("/bin/kill")
            .arg("-TERM")
            .arg(self.parent.id().unwrap().to_string())
            .status()
            .await
            .unwrap()
            .success());
        self.finish(true).await;
    }
}

fn headers(pairs: &[(&str, &str)], eos: bool) -> HttpHeaders {
    let mut map = HeaderMap::default();
    for (name, value) in pairs {
        let mut header = HeaderValue::default();
        header.key = (*name).into();
        header.raw_value = value.as_bytes().to_vec();
        map.headers.push(header);
    }
    let mut result = HttpHeaders::default();
    result.headers = Some(map);
    result.end_of_stream = eos;
    result
}
fn event(value: processing_request::Request) -> ProcessingRequest {
    let mut request = ProcessingRequest::default();
    request.request = Some(value);
    request
}
fn opening(id: &str, marker: &str) -> ProcessingRequest {
    let mut request = event(processing_request::Request::RequestHeaders(headers(
        &[
            (":method", "POST"),
            (":scheme", "http"),
            (":authority", "example.test"),
            (":path", "/worker"),
            ("content-type", "application/x-www-form-urlencoded"),
            ("x-request-id", id),
            ("x-worker-test", marker),
        ],
        false,
    )));
    let mut attributes = Struct::default();
    for (name, kind) in [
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
        attributes.fields.insert(name.into(), value);
    }
    request
        .attributes
        .insert("envoy.filters.http.ext_proc".into(), attributes);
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
    let stream = client
        .process(ReceiverStream::new(receiver))
        .await
        .unwrap()
        .into_inner();
    (sender, stream)
}
async fn exchange(
    sender: &mpsc::Sender<ProcessingRequest>,
    stream: &mut Streaming<ProcessingResponse>,
    request: ProcessingRequest,
) -> processing_response::Response {
    sender.send(request).await.unwrap();
    timeout(Duration::from_secs(4), stream.message())
        .await
        .unwrap()
        .unwrap()
        .unwrap()
        .response
        .unwrap()
}
fn blocked(response: processing_response::Response) {
    let processing_response::Response::ImmediateResponse(reply) = response else {
        panic!("expected native deny")
    };
    assert_eq!(reply.status.unwrap().code, 403);
}
fn event_rows(path: &Path) -> Vec<serde_json::Value> {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[tokio::test]
async fn two_native_processes_keep_streams_sticky_bound_capacity_and_drain() {
    timeout(Duration::from_secs(30), async {
        let fixture = Fixture::new();
        let mut running = Running::start(&fixture).await;
        let mut client = ExternalProcessorClient::connect(running.address.clone())
            .await
            .unwrap();
        let (first, mut first_output) = open(&mut client).await;
        let (second, mut second_output) = open(&mut client).await;
        assert!(matches!(
            exchange(&first, &mut first_output, opening("worker-one", "allow")).await,
            processing_response::Response::RequestHeaders(_)
        ));
        assert!(matches!(
            exchange(&second, &mut second_output, opening("worker-two", "allow")).await,
            processing_response::Response::RequestHeaders(_)
        ));
        let rejected = client
            .process(tokio_stream::empty::<ProcessingRequest>())
            .await
            .unwrap_err();
        assert_eq!(rejected.code(), Code::ResourceExhausted);
        let paths: Vec<_> = running
            .workers
            .iter()
            .enumerate()
            .map(|(index, (pid, _))| fixture.0.join(format!("events.jsonl.worker-{index}-{pid}")))
            .collect();
        assert!(event_rows(&paths[0])
            .iter()
            .any(|row| row["transaction_id"] == "worker-one"));
        assert!(event_rows(&paths[1])
            .iter()
            .any(|row| row["transaction_id"] == "worker-two"));
        // A different local process cannot use the private child endpoint.
        let mut foreign = UnixStream::connect(fixture.0.join("pool/w0.sock"))
            .await
            .unwrap();
        let mut byte = [0u8; 1];
        let rejected = timeout(Duration::from_secs(2), foreign.read(&mut byte))
            .await
            .unwrap();
        assert!(matches!(rejected, Ok(0) | Err(_)));
        assert!(matches!(
            exchange(
                &first,
                &mut first_output,
                event(processing_request::Request::RequestBody(body(
                    b"probe=ordinary"
                )))
            )
            .await,
            processing_response::Response::RequestBody(_)
        ));
        assert!(matches!(
            exchange(
                &first,
                &mut first_output,
                event(processing_request::Request::ResponseHeaders(headers(
                    &[(":status", "200"), ("content-type", "text/plain")],
                    false
                )))
            )
            .await,
            processing_response::Response::ResponseHeaders(_)
        ));
        assert!(matches!(
            exchange(
                &first,
                &mut first_output,
                event(processing_request::Request::ResponseBody(body(
                    b"ordinary response"
                )))
            )
            .await,
            processing_response::Response::ResponseBody(_)
        ));
        assert!(first_output.message().await.unwrap().is_none());
        blocked(
            exchange(
                &second,
                &mut second_output,
                event(processing_request::Request::RequestBody(body(
                    b"probe=body-deny",
                ))),
            )
            .await,
        );
        assert!(second_output.message().await.unwrap().is_none());
        drop((first, second, first_output, second_output));
        // External metadata cannot select the private administrative health path.
        let (sender, receiver) = mpsc::channel(1);
        let mut request = Request::new(ReceiverStream::new(receiver));
        request
            .metadata_mut()
            .insert("x-msconnector-private-worker-health", "1".parse().unwrap());
        let mut output = client.process(request).await.unwrap().into_inner();
        blocked(exchange(&sender, &mut output, opening("worker-three", "deny")).await);
        assert!(output.message().await.unwrap().is_none());
        drop((sender, output, client));
        running.terminate().await;
        assert!(!fixture.0.join("pool").exists());
        assert!(!fixture.0.join("events.jsonl").exists());
        let mut cleanups = 0;
        for (index, path) in paths.iter().enumerate() {
            let rows = event_rows(path);
            let mut predecessor = 0;
            for row in &rows {
                assert_eq!(row["previous_event_hash"].as_u64().unwrap(), predecessor);
                predecessor = row["event_hash"].as_u64().unwrap();
                assert_ne!(predecessor, 0);
                assert_eq!(row["run_id"], "worker-pool-fixture");
                let id = row["transaction_id"].as_str().unwrap();
                assert!(
                    id == if index == 0 {
                        "worker-one"
                    } else {
                        "worker-two"
                    } || id == "worker-three"
                );
                cleanups += usize::from(row["event"] == "transaction_cleanup");
            }
        }
        assert_eq!(cleanups, 3);
    })
    .await
    .expect("two-process native pool deadline");
}

#[tokio::test]
async fn failed_child_closes_the_pool_and_reaps_the_other_owner() {
    let fixture = Fixture::new();
    let mut running = Running::start(&fixture).await;
    assert!(Command::new("/bin/kill")
        .arg("-KILL")
        .arg(running.workers[0].0.to_string())
        .status()
        .await
        .unwrap()
        .success());
    running.finish(false).await;
    assert!(!fixture.0.join("pool").exists());
}

#[tokio::test]
async fn rejected_pool_options_preserve_existing_paths_and_start_no_native_owner() {
    for (name, value, composite) in [
        ("ENGVOYEXT_PROC_ENGINE_WORKERS", "0", false),
        ("ENGVOYEXT_PROC_ENGINE_WORKERS", "129", false),
        ("ENGVOYEXT_PROC_WORKER_BUFFER_BYTES", "1", false),
        ("ENGVOYEXT_PROC_ENGINE_WORKERS", "2", true),
    ] {
        let fixture = Fixture::new();
        let mut command = fixture.command();
        command.env(name, value);
        if composite {
            command.env("ENGVOYEXT_PROC_COMPOSITE", "1");
        }
        let output = timeout(Duration::from_secs(8), command.output())
            .await
            .unwrap()
            .unwrap();
        assert!(!output.status.success());
        let logs = String::from_utf8_lossy(&output.stderr);
        assert!(!logs.contains("spawned pid="));
        assert!(!logs.contains("loaded ModSecurity v"));
        assert!(!fixture.0.join("pool").exists());
    }
    let fixture = Fixture::new();
    fs::DirBuilder::new()
        .mode(0o700)
        .create(fixture.0.join("pool"))
        .unwrap();
    fs::write(fixture.0.join("pool/keep"), b"user-owned").unwrap();
    let output = timeout(Duration::from_secs(8), fixture.command().output())
        .await
        .unwrap()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(
        fs::read(fixture.0.join("pool/keep")).unwrap(),
        b"user-owned"
    );
}

#[tokio::test]
async fn invalid_rules_reap_every_child_created_during_startup() {
    let fixture = Fixture::new();
    fs::write(
        fixture.0.join("rules.conf"),
        "InvalidConnectorWorkerFixture On\n",
    )
    .unwrap();
    let output = timeout(Duration::from_secs(12), fixture.command().output())
        .await
        .unwrap()
        .unwrap();
    assert!(!output.status.success());
    let lines: Vec<_> = String::from_utf8_lossy(&output.stderr)
        .lines()
        .map(str::to_owned)
        .collect();
    let children = pids(&lines);
    assert_eq!(children.len(), 2);
    for pid in children {
        assert!(start_time(pid).is_none(), "startup child {pid} survived");
    }
    assert!(!fixture.0.join("pool").exists());
}

#[tokio::test]
async fn suspended_child_has_a_bounded_abnormal_exit_without_fake_cleanup() {
    let fixture = Fixture::new();
    let mut running = Running::start(&fixture).await;
    assert!(Command::new("/bin/kill")
        .arg("-STOP")
        .arg(running.workers[0].0.to_string())
        .status()
        .await
        .unwrap()
        .success());
    let lines = running.finish(false).await;
    assert!(
        lines
            .iter()
            .any(|line| line.contains("abnormal termination")),
        "{lines:?}"
    );
    assert!(!fixture.0.join("pool").exists());
    for (index, (pid, _)) in running.workers.iter().enumerate() {
        let path = fixture.0.join(format!("events.jsonl.worker-{index}-{pid}"));
        assert!(
            event_rows(&path).is_empty(),
            "idle fault must not fabricate a transaction or P5"
        );
    }
}

#[tokio::test]
async fn wire_buffer_budget_refuses_work_before_child_transaction_admission() {
    let fixture = Fixture::new();
    let mut command = fixture.command();
    command.env("ENGVOYEXT_PROC_MAX_ACTIVE_STREAMS", "4");
    let mut running = Running::start_command(command).await;
    let mut client = ExternalProcessorClient::connect(running.address.clone())
        .await
        .unwrap();
    let (first, mut first_output) = open(&mut client).await;
    let (second, mut second_output) = open(&mut client).await;
    assert!(matches!(
        exchange(&first, &mut first_output, opening("byte-one", "allow")).await,
        processing_response::Response::RequestHeaders(_)
    ));
    assert!(matches!(
        exchange(&second, &mut second_output, opening("byte-two", "allow")).await,
        processing_response::Response::RequestHeaders(_)
    ));
    let rejected = client
        .process(tokio_stream::empty::<ProcessingRequest>())
        .await
        .unwrap_err();
    assert_eq!(rejected.code(), Code::ResourceExhausted);
    assert!(rejected.message().contains("buffer budget"));
    drop((first, second, first_output, second_output, client));
    running.terminate().await;
    assert!(!fixture.0.join("pool").exists());
    let cleanups: usize = running
        .workers
        .iter()
        .enumerate()
        .map(|(index, (pid, _))| {
            let path = fixture.0.join(format!("events.jsonl.worker-{index}-{pid}"));
            event_rows(&path)
                .iter()
                .filter(|row| row["event"] == "transaction_cleanup")
                .count()
        })
        .sum();
    assert_eq!(cleanups, 2);
}

#[tokio::test]
async fn expired_frontend_grace_cancels_relays_before_reaping_healthy_children() {
    let fixture = Fixture::new();
    let mut command = fixture.command();
    command.env("ENGVOYEXT_PROC_WORKER_SHUTDOWN_MS", "200");
    let mut running = Running::start_command(command).await;
    let mut client = ExternalProcessorClient::connect(running.address.clone())
        .await
        .unwrap();
    let (sender, mut output) = open(&mut client).await;
    assert!(matches!(
        exchange(&sender, &mut output, opening("drain-live", "allow")).await,
        processing_response::Response::RequestHeaders(_)
    ));
    assert!(Command::new("/bin/kill")
        .arg("-TERM")
        .arg(running.parent.id().unwrap().to_string())
        .status()
        .await
        .unwrap()
        .success());
    let lines = running.finish(false).await;
    assert!(
        !lines
            .iter()
            .any(|line| line.contains("abnormal termination")),
        "healthy owners should finish after relay cancellation: {lines:?}"
    );
    let cleanups: usize = running
        .workers
        .iter()
        .enumerate()
        .map(|(index, (pid, _))| {
            let path = fixture.0.join(format!("events.jsonl.worker-{index}-{pid}"));
            event_rows(&path)
                .iter()
                .filter(|row| {
                    row["event"] == "transaction_cleanup" && row["transaction_id"] == "drain-live"
                })
                .count()
        })
        .sum();
    assert_eq!(
        cleanups, 1,
        "the admitted native transaction must actually clean up"
    );
    assert!(!fixture.0.join("pool").exists());
    drop((sender, output, client));
}
