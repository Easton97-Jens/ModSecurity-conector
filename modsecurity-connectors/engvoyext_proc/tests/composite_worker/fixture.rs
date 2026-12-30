// SPDX-License-Identifier: Apache-2.0
//! Private SDK/process fixture shared by the singleton composite tests.
#![cfg(all(target_os = "linux", feature = "native-engine"))]
#![forbid(unsafe_code)]

use envoy_types::pb::{
    envoy::{
        config::core::v3::{
            address, socket_address, Address, HeaderMap, HeaderValue, Metadata, SocketAddress,
        },
        service::{
            auth::v3::{
                attribute_context::{self, Peer},
                authorization_client::AuthorizationClient,
                AttributeContext, CheckRequest,
            },
            ext_proc::v3::{
                external_processor_client::ExternalProcessorClient, processing_request,
                processing_response, HttpHeaders, ProcessingRequest, ProcessingResponse,
            },
        },
    },
    google::protobuf::Struct,
};
use std::{
    fs,
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
    process::Stdio,
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::{Child, Command},
    sync::mpsc,
    task::JoinHandle,
    time::timeout,
};
use tokio_stream::wrappers::ReceiverStream;
use tonic::{transport::Channel, Request, Streaming};

static NEXT: AtomicUsize = AtomicUsize::new(0);
pub(super) struct Fixture(pub(super) PathBuf);
impl Fixture {
    pub(super) fn new() -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let mut current = NEXT.load(Ordering::Relaxed);
        let n = loop {
            let next = current.checked_add(1).expect("fixture identity exhausted");
            match NEXT.compare_exchange_weak(current, next, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(previous) => break previous,
                Err(observed) => current = observed,
            }
        };
        let path = std::env::temp_dir().join(format!("ecp-{}-{stamp}-{n}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        fs::write(path.join("rules.conf"), "SecRuleEngine On\nSecRequestBodyAccess On\nSecResponseBodyAccess On\nSecResponseBodyMimeType text/plain\n").unwrap();
        fs::write(path.join("runtime.conf"), format!("enabled=on\nrules_file={}\ntransaction_id_header=x-request-id\nrequest_body_mode=streaming\nresponse_body_mode=streaming\nphase4_mode=off\nevent_path={}\n",path.join("rules.conf").display(),path.join("events.jsonl").display())).unwrap();
        Self(path)
    }
    pub(super) fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_engvoyext_proc"));
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("ENGVOYEXT_PROC_") {
                command.env_remove(name);
            }
        }
        command
            .env("ENGVOYEXT_PROC_RUNTIME_CONFIG", self.0.join("runtime.conf"))
            .env("ENGVOYEXT_PROC_COMPOSITE", "1")
            .env("ENGVOYEXT_PROC_ENGINE_WORKERS", "1")
            .env("ENGVOYEXT_PROC_ENGINE_SOCKET_DIR", self.0.join("pool"))
            .env("ENGVOYEXT_PROC_LISTEN", "127.0.0.1:0")
            .env("ENGVOYEXT_PROC_MAX_ACTIVE_STREAMS", "1")
            .env("ENGVOYEXT_PROC_MAX_MESSAGE_BYTES", "4096")
            .env("ENGVOYEXT_PROC_WORKER_BUFFER_BYTES", "20971520")
            .env("ENGVOYEXT_PROC_WORKER_SHUTDOWN_MS", "2000")
            .env("ENGVOYEXT_PROC_WORKER_STALL_MS", "3000")
            .env(
                "MSCONNECTOR_ENVOY_NATIVE_RUN_ID",
                "composite-worker-fixture",
            )
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        command
    }
    pub(super) fn configure(&self, rules: &str, extra: &str) {
        fs::write(self.0.join("rules.conf"), format!("SecRuleEngine On\nSecRequestBodyAccess On\nSecResponseBodyAccess On\nSecResponseBodyMimeType text/plain\n{rules}")).unwrap();
        let runtime = self.0.join("runtime.conf");
        let original = fs::read_to_string(&runtime).unwrap();
        fs::write(runtime, format!("{original}{extra}\n")).unwrap();
    }
    pub(super) fn events(&self) -> Vec<serde_json::Value> {
        let files: Vec<_> = fs::read_dir(&self.0)
            .unwrap()
            .map(Result::unwrap)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("events.jsonl")
            })
            .collect();
        assert_eq!(files.len(), 1, "exactly one worker event partition");
        fs::read_to_string(files[0].path())
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
pub(super) async fn signal(pid: u32, signal: &str) {
    assert!(Command::new("/bin/kill")
        .arg(signal)
        .arg(pid.to_string())
        .status()
        .await
        .unwrap()
        .success());
}
pub(super) fn start_time(pid: u32) -> Option<String> {
    fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()?
        .rsplit_once(") ")?
        .1
        .split_whitespace()
        .nth(19)
        .map(str::to_owned)
}
pub(super) struct Running {
    pub(super) child: Child,
    pub(super) address: String,
    pub(super) worker: u32,
    pub(super) worker_start: String,
    pub(super) logs: Option<JoinHandle<()>>,
}
impl Running {
    pub(super) async fn start(fixture: &Fixture) -> Self {
        Self::start_command(fixture.command()).await
    }
    pub(super) async fn start_command(mut command: Command) -> Self {
        let mut child = command.spawn().unwrap();
        let mut lines = BufReader::new(child.stderr.take().unwrap()).lines();
        let (address, worker) = timeout(Duration::from_secs(12), async {
            let mut worker = None;
            while let Some(line) = lines.next_line().await.unwrap() {
                assert!(
                    !line.contains("process worker pools currently require direct ext_proc"),
                    "Count1 composite rejected by the existing direct-only pool guard"
                );
                if let Some(pid) = line
                    .split("spawned pid=Some(")
                    .nth(1)
                    .and_then(|v| v.split(')').next())
                    .and_then(|v| v.parse::<u32>().ok())
                {
                    worker = Some(pid);
                }
                if let Some(address) = line.split("process pool ready workers=1 listener=").nth(1) {
                    return (
                        format!("http://{address}"),
                        worker.expect("worker PID before ready"),
                    );
                }
            }
            panic!("singleton composite service exited before readiness");
        })
        .await
        .expect("singleton composite readiness deadline");
        assert_ne!(Some(worker), child.id());
        let worker_start = start_time(worker).unwrap();
        let sdk = fs::canonicalize(std::env::var("MODSECURITY_LIB_DIR").unwrap()).unwrap();
        assert!(
            fs::read_to_string(format!("/proc/{worker}/maps"))
                .unwrap()
                .lines()
                .any(|line| line.contains(sdk.to_str().unwrap())
                    && line.contains("libmodsecurity.so"))
        );
        let logs = tokio::spawn(async move { while let Ok(Some(_)) = lines.next_line().await {} });
        Self {
            child,
            address,
            worker,
            worker_start,
            logs: Some(logs),
        }
    }
    pub(super) async fn stop(&mut self) {
        signal(self.child.id().unwrap(), "-TERM").await;
        assert!(timeout(Duration::from_secs(12), self.child.wait())
            .await
            .unwrap()
            .unwrap()
            .success());
        timeout(Duration::from_secs(2), self.logs.take().unwrap())
            .await
            .unwrap()
            .unwrap();
        assert_ne!(start_time(self.worker).as_ref(), Some(&self.worker_start));
    }
}
impl Drop for Running {
    fn drop(&mut self) {
        if let Some(logs) = &self.logs {
            logs.abort();
        }
        if start_time(self.worker).as_ref() == Some(&self.worker_start) {
            let _ = std::process::Command::new("/bin/kill")
                .arg("-KILL")
                .arg(self.worker.to_string())
                .status();
        }
        let _ = self.child.start_kill();
    }
}
pub(super) fn authorization_request(id: &str) -> CheckRequest {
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
    let mut http = attribute_context::HttpRequest::default();
    http.method = "GET".into();
    http.path = "/singleton".into();
    http.host = "example.test".into();
    http.scheme = "http".into();
    http.protocol = "HTTP/1.1".into();
    http.headers.insert("x-request-id".into(), id.into());
    let mut request = attribute_context::Request::default();
    request.http = Some(http);
    let mut attributes = AttributeContext::default();
    attributes.request = Some(request);
    attributes.source = Some(peer("192.0.2.10", 41000));
    attributes.destination = Some(peer("192.0.2.20", 8080));
    let mut check = CheckRequest::default();
    check.attributes = Some(attributes);
    check
}
pub(super) fn response(association: Struct, eos: bool) -> ProcessingRequest {
    let mut metadata = Metadata::default();
    metadata.filter_metadata.insert(
        modsecurity_connector_envoy_ext_proc::authz::METADATA_NAMESPACE.into(),
        association,
    );
    let mut map = HeaderMap::default();
    for (name, value) in [(":status", "200"), ("content-type", "text/plain")] {
        let mut header = HeaderValue::default();
        header.key = name.into();
        header.raw_value = value.as_bytes().to_vec();
        map.headers.push(header);
    }
    let mut headers = HttpHeaders::default();
    headers.headers = Some(map);
    headers.end_of_stream = eos;
    let mut request = ProcessingRequest::default();
    request.request = Some(processing_request::Request::ResponseHeaders(headers));
    request.metadata_context = Some(metadata);
    request
}

pub(super) async fn allow(client: &mut AuthorizationClient<Channel>, id: &str) -> Struct {
    let checked = client
        .check(authorization_request(id))
        .await
        .unwrap()
        .into_inner();
    assert_eq!(checked.status.unwrap().code, 0);
    checked.dynamic_metadata.unwrap()
}
pub(super) async fn open(
    client: &mut ExternalProcessorClient<Channel>,
    association: Struct,
    eos: bool,
) -> (
    mpsc::Sender<ProcessingRequest>,
    Streaming<ProcessingResponse>,
) {
    let (sender, receiver) = mpsc::channel(1);
    sender.send(response(association, eos)).await.unwrap();
    let mut request = Request::new(ReceiverStream::new(receiver));
    // Public metadata must not become the authenticated private health bypass.
    request
        .metadata_mut()
        .insert("x-msconnector-private-worker-health", "1".parse().unwrap());
    let replies = client.process(request).await.unwrap().into_inner();
    (sender, replies)
}
pub(super) async fn complete(client: &mut ExternalProcessorClient<Channel>, association: Struct) {
    let (sender, mut replies) = open(client, association, true).await;
    assert!(matches!(
        replies.message().await.unwrap().unwrap().response,
        Some(processing_response::Response::ResponseHeaders(_))
    ));
    assert!(replies.message().await.unwrap().is_none());
    drop(sender);
}
pub(super) async fn wait_cleanup(fixture: &Fixture, id: &str) {
    timeout(Duration::from_secs(4), async {
        loop {
            if fixture
                .events()
                .iter()
                .any(|row| row["transaction_id"] == id && row["event"] == "transaction_cleanup")
            {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("native cleanup deadline");
}
