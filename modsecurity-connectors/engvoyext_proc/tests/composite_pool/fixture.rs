// SPDX-License-Identifier: Apache-2.0
//! Bounded real-binary fixture; never substitutes a script or fake native owner.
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
                AttributeContext, CheckRequest, CheckResponse,
            },
            ext_proc::v3::{
                external_processor_client::ExternalProcessorClient, processing_request, HttpBody,
                HttpHeaders, ProcessingRequest, ProcessingResponse,
            },
        },
    },
    google::protobuf::Struct,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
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
use tonic::{transport::Channel, Streaming};

pub(super) const EXISTING_COUNT_GUARD: &str =
    "process worker pools currently require direct ext_proc; composite affinity is pending for multiple workers";
const RPC_TIMEOUT: Duration = Duration::from_secs(5);
static NEXT: AtomicUsize = AtomicUsize::new(0);

pub(super) struct Fixture {
    pub(super) root: PathBuf,
}

fn private_write(path: &Path, data: &[u8]) {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .unwrap();
    file.write_all(data).unwrap();
}

impl Fixture {
    pub(super) fn new() -> Self {
        let base = PathBuf::from(std::env::var_os("TMPDIR").expect("external TMPDIR required"));
        assert!(
            base.is_absolute() && base.is_dir(),
            "existing external TMPDIR"
        );
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let mut current = NEXT.load(Ordering::Relaxed);
        let n = loop {
            let next = current
                .checked_add(1)
                .expect("exclusive fixture identity exhausted");
            match NEXT.compare_exchange_weak(current, next, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(previous) => break previous,
                Err(observed) => current = observed,
            }
        };
        let root = base.join(format!("ep-{:x}-{stamp:x}-{n:x}", std::process::id()));
        assert!(
            root.join("pool/w1.sock")
                .as_os_str()
                .as_encoded_bytes()
                .len()
                < 108,
            "Root must provide an external TMPDIR short enough for real Unix sockets"
        );
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        private_write(&root.join("rules.conf"), concat!(
            "SecRuleEngine On\nSecRequestBodyAccess On\nSecResponseBodyAccess On\n",
            "SecResponseBodyMimeType text/plain\n",
            "SecRule REQUEST_HEADERS:X-Continuity \"@streq seed-original\" \"id:9301,phase:1,pass,nolog,setvar:tx.worker_identity=1\"\n",
            "SecRule &TX:worker_identity \"@eq 0\" \"id:9303,phase:3,deny,status:403\"\n",
            "SecRule TX:worker_identity \"@eq 1\" \"id:9304,phase:4,deny,status:403,chain\"\n",
            "SecRule RESPONSE_BODY \"@contains phase4 continuity marker\"\n",
        ).as_bytes());
        private_write(&root.join("runtime.conf"), format!(
            "enabled=on\nrules_file={}\ntransaction_id_header=x-request-id\nrequest_body_mode=streaming\nresponse_body_mode=streaming\nphase4_mode=safe\nevent_path={}\nresponse_companion_pending_limit=2\nresponse_companion_total_limit=2\nresponse_companion_ttl=10000\n",
            root.join("rules.conf").display(), root.join("events.jsonl").display()
        ).as_bytes());
        Self { root }
    }

    fn command(&self) -> Command {
        // Cargo binds the real existing native-engine binary; no runtime override.
        let mut command = Command::new(env!("CARGO_BIN_EXE_engvoyext_proc"));
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("ENGVOYEXT_PROC_") {
                command.env_remove(name);
            }
        }
        command
            .env(
                "ENGVOYEXT_PROC_RUNTIME_CONFIG",
                self.root.join("runtime.conf"),
            )
            .env("ENGVOYEXT_PROC_COMPOSITE", "1")
            .env("ENGVOYEXT_PROC_AUTHZ_TRANSPORT", "grpc")
            .env("ENGVOYEXT_PROC_ENGINE_WORKERS", "2")
            .env("ENGVOYEXT_PROC_ENGINE_SOCKET_DIR", self.root.join("pool"))
            .env("ENGVOYEXT_PROC_LISTEN", "127.0.0.1:0")
            .env("ENGVOYEXT_PROC_MAX_ACTIVE_STREAMS", "2")
            .env("ENGVOYEXT_PROC_MAX_MESSAGE_BYTES", "4096")
            .env("ENGVOYEXT_PROC_WORKER_BUFFER_BYTES", "20971520")
            .env("ENGVOYEXT_PROC_WORKER_SHUTDOWN_MS", "2000")
            .env("ENGVOYEXT_PROC_WORKER_STALL_MS", "3000")
            .env("MSCONNECTOR_ENVOY_NATIVE_RUN_ID", "composite-pool-fixture")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        command
    }

    pub(super) fn partitions(&self, pool: &Pool) -> BTreeMap<usize, Vec<serde_json::Value>> {
        let expected: BTreeSet<_> = pool
            .workers
            .values()
            .map(|worker| {
                self.root.join(format!(
                    "events.jsonl.worker-{}-{}",
                    worker.slot, worker.pid
                ))
            })
            .collect();
        let actual: BTreeSet<_> = fs::read_dir(&self.root)
            .unwrap()
            .map(Result::unwrap)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("events.jsonl")
            })
            .map(|entry| entry.path())
            .collect();
        assert_eq!(
            actual, expected,
            "exactly two actual child event partitions"
        );
        pool.workers
            .iter()
            .map(|(slot, worker)| {
                let path = self
                    .root
                    .join(format!("events.jsonl.worker-{slot}-{}", worker.pid));
                let raw = fs::read_to_string(&path).unwrap();
                assert!(raw.ends_with('\n'), "complete original native event lines");
                let rows: Vec<serde_json::Value> = raw
                    .lines()
                    .map(|line| serde_json::from_str(line).unwrap())
                    .collect();
                assert!(!rows.is_empty(), "each native child executed a transaction");
                eprintln!(
                    "composite pool partition slot={slot} pid={} events={} path={}",
                    worker.pid,
                    rows.len(),
                    path.display()
                );
                // Only the original Native Common JSONL is copied. Never dump a
                // CheckResponse or its opaque lease/association metadata.
                eprintln!(
                    "BEGIN composite pool native events slot={slot} pid={}",
                    worker.pid
                );
                eprint!("{raw}");
                eprintln!(
                    "END composite pool native events slot={slot} pid={}",
                    worker.pid
                );
                (*slot, rows)
            })
            .collect()
    }

    pub(super) fn events(&self) -> Vec<serde_json::Value> {
        fs::read_dir(&self.root)
            .unwrap()
            .map(Result::unwrap)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("events.jsonl")
            })
            .flat_map(|entry| {
                let raw = fs::read_to_string(entry.path()).unwrap();
                // A live writer may not have appended the final newline yet.
                // Final partitions() parses the complete retained file strictly.
                let complete = raw.rfind('\n').map_or("", |end| &raw[..=end]);
                complete
                    .lines()
                    .map(|line| serde_json::from_str(line).unwrap())
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    pub(super) async fn wait_cleanup(&self, id: &str) {
        timeout(RPC_TIMEOUT, async {
            loop {
                if self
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
        .expect("actual native cleanup within the existing RPC bound");
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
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

async fn signal(pid: u32, kind: &str) {
    assert!(Command::new("/bin/kill")
        .arg(kind)
        .arg(pid.to_string())
        .status()
        .await
        .unwrap()
        .success());
}

struct Worker {
    slot: usize,
    pid: u32,
    start: String,
    socket: PathBuf,
    socket_identity: Option<(u64, u64)>,
}

pub(super) struct StartupFailure {
    pub(super) existing_count_guard: bool,
    pub(super) exit_code: Option<i32>,
}

pub(super) struct Pool {
    child: Child,
    pub(super) address: String,
    workers: BTreeMap<usize, Worker>,
    log_task: Option<JoinHandle<()>>,
    pool_directory: PathBuf,
    stopped: bool,
}

impl Pool {
    pub(super) async fn start(fixture: &Fixture) -> Result<Self, StartupFailure> {
        Self::start_with_limits(fixture, 2, 20 * 1024 * 1024).await
    }

    pub(super) async fn start_with_limits(
        fixture: &Fixture,
        active: usize,
        bytes: usize,
    ) -> Result<Self, StartupFailure> {
        let child = fixture
            .command()
            .env("ENGVOYEXT_PROC_MAX_ACTIVE_STREAMS", active.to_string())
            .env("ENGVOYEXT_PROC_WORKER_BUFFER_BYTES", bytes.to_string())
            .spawn()
            .expect("start the existing Cargo native binary");
        let mut pool = Self {
            child,
            address: String::new(),
            workers: BTreeMap::new(),
            log_task: None,
            pool_directory: fixture.root.join("pool"),
            stopped: false,
        };
        let mut lines = BufReader::new(pool.child.stderr.take().unwrap()).lines();
        let mut existing_guard = false;
        let ready = timeout(Duration::from_secs(12), async {
            while let Some(line) = lines.next_line().await.unwrap() {
                existing_guard |= line.contains(EXISTING_COUNT_GUARD);
                if let Some(value) = line.split("ext_proc engine slot=").nth(1) {
                    if let Some((slot, rest)) = value.split_once(" spawned pid=Some(") {
                        let slot: usize = slot.parse().unwrap();
                        let pid: u32 = rest.split(')').next().unwrap().parse().unwrap();
                        let start = start_time(pid).expect("live spawned child identity");
                        assert!(!pool.workers.contains_key(&slot), "unique child slot");
                        pool.workers.insert(
                            slot,
                            Worker {
                                slot,
                                pid,
                                start,
                                socket: fixture.root.join(format!("pool/w{slot}.sock")),
                                socket_identity: None,
                            },
                        );
                    }
                }
                if let Some(value) = line.split("ext_authz process pool ready workers=").nth(1) {
                    let (count, address) = value.split_once(" listener=").unwrap();
                    return Some((count.parse::<usize>().unwrap(), address.to_owned()));
                }
            }
            None
        })
        .await;
        let (count, address) = match ready {
            Ok(Some(ready)) => ready,
            _ => {
                let no_children = pool.workers.is_empty();
                for worker in pool.workers.values() {
                    if start_time(worker.pid).as_ref() == Some(&worker.start) {
                        signal(worker.pid, "-KILL").await;
                    }
                }
                let _ = pool.child.start_kill();
                let status = timeout(Duration::from_secs(4), pool.child.wait())
                    .await
                    .expect("failed frontend reap deadline")
                    .expect("failed frontend status");
                pool.stopped = true;
                return Err(StartupFailure {
                    existing_count_guard: existing_guard && no_children && !status.success(),
                    exit_code: status.code(),
                });
            }
        };
        assert_eq!(count, 2, "two-child composite readiness");
        assert_eq!(
            pool.workers.len(),
            2,
            "two spawned identities before readiness"
        );
        let parent = pool.child.id().unwrap();
        let executable = fs::canonicalize(env!("CARGO_BIN_EXE_engvoyext_proc")).unwrap();
        assert_eq!(
            fs::read_link(format!("/proc/{parent}/exe")).unwrap(),
            executable
        );
        let sdk = fs::canonicalize(
            PathBuf::from(std::env::var_os("MODSECURITY_LIB_DIR").expect("selected SDK directory"))
                .join("libmodsecurity.so"),
        )
        .unwrap();
        for slot in 0..2 {
            let worker = pool
                .workers
                .get_mut(&slot)
                .expect("each expected child slot");
            let pid = worker.pid;
            assert_ne!(pid, parent);
            assert_eq!(start_time(pid).as_ref(), Some(&worker.start));
            assert_eq!(
                fs::read_link(format!("/proc/{pid}/exe")).unwrap(),
                executable
            );
            let metadata = fs::symlink_metadata(&worker.socket).unwrap();
            assert!(metadata.file_type().is_socket());
            assert_eq!(metadata.mode() & 0o777, 0o600);
            assert_eq!(metadata.uid(), fs::metadata(&fixture.root).unwrap().uid());
            assert!(fs::read_to_string(format!("/proc/{pid}/maps"))
                .unwrap()
                .lines()
                .any(|line| line.split_whitespace().last() == sdk.to_str()));
            eprintln!("composite pool ready slot={slot} pid={pid} start={} socket={} dev={} ino={} sdk={}",
                worker.start, worker.socket.display(), metadata.dev(), metadata.ino(), sdk.display());
            worker.socket_identity = Some((metadata.dev(), metadata.ino()));
        }
        assert_eq!(
            pool.workers
                .values()
                .map(|worker| worker.pid)
                .collect::<BTreeSet<_>>()
                .len(),
            2
        );
        let log_task =
            tokio::spawn(async move { while let Ok(Some(_)) = lines.next_line().await {} });
        pool.address = format!("http://{address}");
        pool.log_task = Some(log_task);
        Ok(pool)
    }

    pub(super) async fn stop(&mut self) {
        signal(self.child.id().unwrap(), "-TERM").await;
        let status = timeout(Duration::from_secs(12), self.child.wait())
            .await
            .expect("composite pool shutdown deadline")
            .unwrap();
        assert!(status.success(), "normal two-owner pool shutdown");
        timeout(Duration::from_secs(2), self.log_task.take().unwrap())
            .await
            .unwrap()
            .unwrap();
        for worker in self.workers.values() {
            assert_ne!(start_time(worker.pid).as_ref(), Some(&worker.start));
            match fs::symlink_metadata(&worker.socket) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Ok(metadata) => panic!(
                    "owned socket remains after shutdown: observed={:?}, original={:?}",
                    (metadata.dev(), metadata.ino()),
                    worker.socket_identity
                ),
                Err(error) => panic!("observe owned socket teardown: {error}"),
            }
            eprintln!("composite pool cleanup slot={} pid={} original_process_gone=true original_socket_gone=true",
                worker.slot, worker.pid);
        }
        assert!(
            !self.pool_directory.exists(),
            "owned pool directory removed"
        );
        assert!(
            matches!(
                timeout(
                    RPC_TIMEOUT,
                    tokio::net::TcpStream::connect(self.address.strip_prefix("http://").unwrap())
                )
                .await,
                Ok(Err(_))
            ),
            "frontend listener closed after process exit"
        );
        self.stopped = true;
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        if self.stopped {
            return;
        }
        if let Some(task) = &self.log_task {
            task.abort();
        }
        for worker in self.workers.values() {
            if start_time(worker.pid).as_ref() == Some(&worker.start) {
                let _ = std::process::Command::new("/bin/kill")
                    .arg("-KILL")
                    .arg(worker.pid.to_string())
                    .status();
            }
        }
        let _ = self.child.start_kill();
    }
}

fn authorization_request(id: &str, seeded: bool) -> CheckRequest {
    fn peer(ip: &str, port: u32) -> Peer {
        let mut endpoint = SocketAddress::default();
        endpoint.address = ip.into();
        endpoint.port_specifier = Some(socket_address::PortSpecifier::PortValue(port));
        let mut address = Address::default();
        address.address = Some(address::Address::SocketAddress(endpoint));
        let mut peer = Peer::default();
        peer.address = Some(address);
        peer
    }
    let mut http = attribute_context::HttpRequest::default();
    http.method = "GET".into();
    http.path = "/composite-pool".into();
    http.host = "example.test".into();
    http.scheme = "http".into();
    http.protocol = "HTTP/1.1".into();
    http.headers.insert("x-request-id".into(), id.into());
    if seeded {
        http.headers
            .insert("x-continuity".into(), "seed-original".into());
    }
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

pub(super) async fn authorize_result(
    client: &mut AuthorizationClient<Channel>,
    id: &str,
    seeded: bool,
) -> Result<CheckResponse, tonic::Status> {
    timeout(RPC_TIMEOUT, client.check(authorization_request(id, seeded)))
        .await
        .expect("authorization RPC within the existing deadline")
        .map(|response| response.into_inner())
}

pub(super) async fn authorize(
    client: &mut AuthorizationClient<Channel>,
    id: &str,
    seeded: bool,
) -> CheckResponse {
    authorize_result(client, id, seeded).await.unwrap()
}

pub(super) async fn open(
    client: &mut ExternalProcessorClient<Channel>,
    association: Struct,
) -> (
    mpsc::Sender<ProcessingRequest>,
    Streaming<ProcessingResponse>,
) {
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
    headers.end_of_stream = false;
    let mut first = ProcessingRequest::default();
    first.request = Some(processing_request::Request::ResponseHeaders(headers));
    first.metadata_context = Some(metadata);
    let (sender, receiver) = mpsc::channel(1);
    sender.send(first).await.unwrap();
    let replies = timeout(RPC_TIMEOUT, client.process(ReceiverStream::new(receiver)))
        .await
        .unwrap()
        .unwrap()
        .into_inner();
    (sender, replies)
}

pub(super) fn body(bytes: &[u8]) -> ProcessingRequest {
    let mut body = HttpBody::default();
    body.body = bytes.to_vec();
    body.end_of_stream = true;
    let mut message = ProcessingRequest::default();
    message.request = Some(processing_request::Request::ResponseBody(body));
    message
}

pub(super) async fn receive_result(
    replies: &mut Streaming<ProcessingResponse>,
) -> Result<Option<ProcessingResponse>, tonic::Status> {
    timeout(RPC_TIMEOUT, replies.message())
        .await
        .expect("observer RPC within the existing deadline")
}

pub(super) async fn receive(
    replies: &mut Streaming<ProcessingResponse>,
) -> Option<ProcessingResponse> {
    receive_result(replies).await.unwrap()
}
