// SPDX-License-Identifier: Apache-2.0
//! Explicit process isolation; native handles stay on their original child owner.
#![forbid(unsafe_code)]

mod composite;
mod composite_quotas;
mod composite_routes;
mod io_gate;

use std::{
    fs, io,
    os::{
        fd::AsFd,
        unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt},
    },
    path::{Path, PathBuf},
    pin::Pin,
    process::Stdio,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use envoy_types::pb::envoy::service::ext_proc::v3::{
    external_processor_client::ExternalProcessorClient,
    external_processor_server::{ExternalProcessor, ExternalProcessorServer},
    ProcessingRequest, ProcessingResponse,
};
use futures_util::{stream, Stream, StreamExt};
use hyper_util::rt::TokioIo;
use modsecurity_connector_native_engine::workers::{
    WorkerAdmission, WorkerBytes, WorkerCount, WorkerLease, WorkerLimits,
};
use modsecurity_core::{
    os,
    runtime::{
        connector_runtime::private_directory_ancestors_are_safe, private_unix::PrivateListener,
    },
};
use tokio::{
    io::AsyncReadExt,
    net::{TcpListener, UnixListener, UnixStream},
    process::{Child, Command},
    sync::{mpsc, watch},
    time::{sleep, sleep_until, timeout, timeout_at, Instant},
};
use tokio_stream::wrappers::{ReceiverStream, TcpListenerStream};
use tokio_util::{sync::CancellationToken, task::TaskTracker};
use tonic::{
    transport::{Channel, Endpoint, Server},
    Request, Response, Status, Streaming,
};

use crate::{
    native::Engine,
    server::{ExtProcProcessor, StreamLimits, MAX_ACTIVE_STREAMS},
};

type Error = Box<dyn std::error::Error>;
type Replies = Pin<Box<dyn Stream<Item = Result<ProcessingResponse, Status>> + Send>>;
struct Forwarded(Pin<Box<dyn Stream<Item = ProcessingRequest> + Send>>);
impl Stream for Forwarded {
    type Item = ProcessingRequest;
    fn poll_next(
        self: Pin<&mut Self>,
        context: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Self::Item>> {
        self.get_mut().0.as_mut().poll_next(context)
    }
}
const HEALTH: &str = "x-msconnector-private-worker-health";
const COUNT: &str = "ENGVOYEXT_PROC_ENGINE_WORKERS";
const DIRECTORY: &str = "ENGVOYEXT_PROC_ENGINE_SOCKET_DIR";
const BYTES: &str = "ENGVOYEXT_PROC_WORKER_BUFFER_BYTES";
const CHILD_SOCKET: &str = "ENGVOYEXT_PROC_INTERNAL_WORKER_SOCKET";
const PARENT_PID: &str = "ENGVOYEXT_PROC_INTERNAL_PARENT_PID";
const WORKER_INDEX: &str = "ENGVOYEXT_PROC_INTERNAL_WORKER_INDEX";
const GRACE: &str = "ENGVOYEXT_PROC_WORKER_SHUTDOWN_MS";
const STALL: &str = "ENGVOYEXT_PROC_WORKER_STALL_MS";
const RELAY_FRAME_SLOTS: usize = 8;

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn text(name: &str) -> Result<Option<String>, Error> {
    match std::env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(_) => Err(invalid("worker configuration requires UTF-8").into()),
    }
}

fn milliseconds(name: &str, default: u32) -> Result<Duration, Error> {
    let value = text(name)?.map_or(Ok(default), |v| v.parse::<u32>())?;
    if value == 0 || value > 300_000 {
        return Err(invalid("worker timeout must be within 1..=300000 milliseconds").into());
    }
    Ok(Duration::from_millis(u64::from(value)))
}

struct Directory {
    path: PathBuf,
    device: u64,
    inode: u64,
}

impl Directory {
    fn create(path: PathBuf) -> io::Result<Self> {
        let parent = path
            .parent()
            .and_then(Path::to_str)
            .ok_or_else(|| invalid("worker directory requires a parent"))?;
        if !os::SUPPORTED
            || !path.is_absolute()
            || path.file_name().is_none()
            || !private_directory_ancestors_are_safe(parent)
            || path.join("w127.sock").as_os_str().len() >= 108
        {
            return Err(invalid(
                "worker directory is unsafe or socket path is too long",
            ));
        }
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        let meta = fs::symlink_metadata(&path)?;
        Ok(Self {
            path,
            device: meta.dev(),
            inode: meta.ino(),
        })
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        if let Ok(meta) = fs::symlink_metadata(&self.path) {
            if meta.is_dir()
                && meta.dev() == self.device
                && meta.ino() == self.inode
                && meta.uid() == os::effective_uid()
                && meta.mode() & 0o777 == 0o700
            {
                let _ = fs::remove_dir(&self.path); // Refuses nonempty/still-owned paths.
            }
        }
    }
}

#[derive(Clone)]
struct SocketIdentity {
    path: PathBuf,
    device: u64,
    inode: u64,
}

impl SocketIdentity {
    fn capture(path: &Path) -> io::Result<Self> {
        let meta = fs::symlink_metadata(path)?;
        if !meta.file_type().is_socket()
            || meta.uid() != os::effective_uid()
            || meta.mode() & 0o777 != 0o600
        {
            return Err(invalid("worker socket identity or permissions differ"));
        }
        Ok(Self {
            path: path.into(),
            device: meta.dev(),
            inode: meta.ino(),
        })
    }

    fn validate(&self) -> io::Result<()> {
        let current = Self::capture(&self.path)?;
        if current.device != self.device || current.inode != self.inode {
            return Err(invalid("worker socket inode changed"));
        }
        Ok(())
    }

    fn remove_after_exit(&self) -> io::Result<()> {
        match self.validate() {
            Ok(()) => fs::remove_file(&self.path),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    }
}

fn peer_matches(socket: &UnixStream, pid: u32) -> io::Result<()> {
    let peer = os::peer_credentials(socket.as_fd())?;
    if u32::try_from(peer.pid).ok() != Some(pid)
        || (peer.uid, peer.gid) != (os::effective_uid(), os::effective_gid())
    {
        return Err(invalid("worker kernel peer PID/UID/GID differs"));
    }
    Ok(())
}

async fn connect(identity: SocketIdentity, pid: u32, max_message: usize) -> Result<Channel, Error> {
    let endpoint =
        Endpoint::from_static("http://[::]:50051").connect_timeout(Duration::from_secs(2));
    let channel = endpoint
        .connect_with_connector(tower::service_fn(move |_| {
            let identity = identity.clone();
            async move {
                identity.validate()?;
                let socket = UnixStream::connect(&identity.path).await?;
                peer_matches(&socket, pid)?;
                identity.validate()?;
                Ok::<_, io::Error>(TokioIo::new(socket))
            }
        }))
        .await?;
    probe(channel.clone(), max_message).await?;
    Ok(channel)
}

async fn probe(channel: Channel, max_message: usize) -> Result<(), Status> {
    let mut request = Request::new(stream::empty::<ProcessingRequest>());
    request
        .metadata_mut()
        .insert(HEALTH, "1".parse().expect("static metadata"));
    let mut client = ExternalProcessorClient::new(channel)
        .max_decoding_message_size(max_message)
        .max_encoding_message_size(max_message);
    let mut response = client.process(request).await?.into_inner();
    if response.message().await?.is_some() {
        return Err(Status::internal("private worker health returned a payload"));
    }
    Ok(())
}

struct Worker {
    child: Child,
    path: PathBuf,
    identity: Option<SocketIdentity>,
}

struct Pool {
    workers: Vec<Worker>,
    channels: Vec<Channel>,
    generations: Vec<u64>,
    limits: WorkerLimits,
    admission: WorkerAdmission,
    gate: Arc<Mutex<()>>,
    tasks: TaskTracker,
    cancel: CancellationToken,
    _directory: Directory,
    grace: Duration,
    stall: Duration,
    max_message: usize,
}

impl Pool {
    async fn start(
        directory: Directory,
        limits: WorkerLimits,
        grace: Duration,
        stall: Duration,
        max_message: usize,
        companion: Option<composite_quotas::Plan>,
    ) -> Result<Self, Error> {
        let mut pool = Self {
            workers: Vec::new(),
            channels: Vec::new(),
            generations: Vec::new(),
            limits,
            admission: WorkerAdmission::new(limits),
            gate: Arc::new(Mutex::new(())),
            tasks: TaskTracker::new(),
            cancel: CancellationToken::new(),
            _directory: directory,
            grace,
            stall,
            max_message,
        };
        let result = timeout(Duration::from_secs(30), pool.launch(limits, companion)).await;
        match result {
            Ok(Ok(())) => Ok(pool),
            failure => {
                pool.stop().await?;
                match failure {
                    Ok(Err(error)) => Err(error),
                    _ => Err(invalid("native worker startup deadline exceeded").into()),
                }
            }
        }
    }

    async fn launch(
        &mut self,
        limits: WorkerLimits,
        companion: Option<composite_quotas::Plan>,
    ) -> Result<(), Error> {
        let executable = std::env::current_exe()?;
        for index in 0..limits.workers().get() {
            let path = self._directory.path.join(format!("w{index}.sock"));
            let mut command = Command::new(&executable);
            command
                .stdin(Stdio::piped())
                .kill_on_drop(true)
                .env(CHILD_SOCKET, &path)
                .env(PARENT_PID, std::process::id().to_string())
                .env(WORKER_INDEX, index.to_string())
                .env("TOKIO_WORKER_THREADS", "1")
                .env(
                    "ENGVOYEXT_PROC_MAX_ACTIVE_STREAMS",
                    limits.share(index)?.0.to_string(),
                )
                .env_remove(COUNT)
                .env_remove(DIRECTORY)
                .env_remove(BYTES);
            if let Some(plan) = companion {
                let share = plan.share(index)?;
                command
                    .env(composite_quotas::PENDING, share.pending.to_string())
                    .env(composite_quotas::TOTAL, share.total.to_string());
            }
            let child = command.spawn()?;
            log::info!("ext_proc engine slot={index} spawned pid={:?}", child.id());
            self.workers.push(Worker {
                child,
                path,
                identity: None,
            });
        }
        for (index, worker) in self.workers.iter_mut().enumerate() {
            let pid = worker
                .child
                .id()
                .ok_or_else(|| invalid("native worker PID unavailable"))?;
            let channel = loop {
                if worker.child.try_wait()?.is_some() {
                    return Err(invalid("native worker exited before readiness").into());
                }
                if let Ok(identity) = SocketIdentity::capture(&worker.path) {
                    worker.identity = Some(identity.clone());
                    if let Ok(channel) = connect(identity, pid, self.max_message).await {
                        break channel;
                    }
                }
                sleep(Duration::from_millis(20)).await;
            };
            self.channels.push(channel);
            self.generations.push(self.admission.mark_ready(index)?);
        }
        Ok(())
    }

    async fn monitor(&mut self) -> Result<(), Error> {
        loop {
            for (index, worker) in self.workers.iter_mut().enumerate() {
                if worker.child.try_wait()?.is_some() {
                    self.admission.mark_failed(index)?;
                    return Err(invalid("native worker exited unexpectedly").into());
                }
            }
            for (index, channel) in self.channels.iter().enumerate() {
                if !matches!(
                    timeout(self.stall, probe(channel.clone(), self.max_message)).await,
                    Ok(Ok(()))
                ) {
                    self.admission.mark_failed(index)?;
                    return Err(invalid("native worker health deadline exceeded").into());
                }
            }
            sleep(Duration::from_secs(1)).await;
        }
    }

    fn drain(&self) {
        // Admission and task registration finish in the same short critical
        // section. No late task can appear after close/wait observes zero.
        let _gate = self.gate.lock().unwrap_or_else(PoisonError::into_inner);
        self.admission.drain();
        self.tasks.close();
    }

    async fn stop(&mut self) -> Result<(), Error> {
        self.drain();
        self.cancel.cancel();
        let mut failure = if timeout(self.grace, self.tasks.wait()).await.is_err() {
            Some("native worker relay tasks did not stop")
        } else {
            None
        };
        for worker in &mut self.workers {
            if worker.identity.is_none() {
                worker.identity = SocketIdentity::capture(&worker.path).ok();
            }
            drop(worker.child.stdin.take()); // EOF requests graceful shutdown, including parent death.
        }
        let deadline = Instant::now() + self.grace;
        let mut forced = false;
        for worker in &mut self.workers {
            match timeout_at(deadline, worker.child.wait()).await {
                Ok(Ok(_)) => {}
                Ok(Err(_)) => {
                    failure = Some("native worker wait failed");
                    forced = true;
                }
                Err(_) => {
                    forced = true;
                }
            }
        }
        if forced {
            log::error!(
                "native worker shutdown grace exceeded; abnormal termination, no synthetic P5"
            );
            for worker in &mut self.workers {
                if !matches!(worker.child.try_wait(), Ok(Some(_)))
                    && worker.child.start_kill().is_err()
                {
                    failure = Some("native worker termination failed");
                }
            }
        }
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut failed = false;
        for worker in &mut self.workers {
            let status = match timeout_at(deadline, worker.child.wait()).await {
                Ok(Ok(status)) => status,
                _ => {
                    failure = Some("native worker exit could not be confirmed");
                    continue;
                }
            };
            if let Some(identity) = &worker.identity {
                if identity.remove_after_exit().is_err() {
                    failure = Some("native worker socket cleanup refused");
                }
            }
            failed |= !status.success();
        }
        if let Some(failure) = failure {
            return Err(invalid(failure).into());
        }
        if forced {
            return Err(invalid("native worker required abnormal termination").into());
        }
        if failed {
            return Err(invalid("native worker failed during shutdown").into());
        }
        Ok(())
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        // Cancellation/unwind also closes task admission. Child's kill_on_drop
        // remains an abnormal-exit fallback; normal paths explicitly wait/reap.
        self.drain();
        self.cancel.cancel();
    }
}

enum Reservation {
    Direct {
        _transaction: WorkerLease,
        _bytes: WorkerBytes,
    },
    // Transport-only reservation. The child's Core admission remains held
    // through pending handoff, claim and native cleanup/TTL independently.
    Composite {
        _io: Arc<io_gate::Reservation>,
    },
}
struct Cancel(watch::Sender<bool>);
impl Drop for Cancel {
    fn drop(&mut self) {
        let _ = self.0.send(true);
    }
}
struct Input {
    inbound: Streaming<ProcessingRequest>,
    first: Option<ProcessingRequest>,
    cancelled: watch::Receiver<bool>,
    failure: watch::Sender<Option<Status>>,
    _reservation: Arc<Reservation>,
    deadline: Instant,
    idle: Duration,
}
struct Output {
    inbound: Streaming<ProcessingResponse>,
    failure: watch::Receiver<Option<Status>>,
    _cancel: Cancel,
    _reservation: Arc<Reservation>,
    deadline: Instant,
    failure_closed: bool,
}

fn input_step(
    mut input: Input,
) -> futures_util::future::BoxFuture<'static, Option<(ProcessingRequest, Input)>> {
    Box::pin(async move {
        if *input.cancelled.borrow() {
            return None;
        }
        if let Some(first) = input.first.take() {
            if Instant::now() >= input.deadline {
                input.failure.send_replace(Some(Status::deadline_exceeded(
                    "native worker opening deadline exceeded",
                )));
                return None;
            }
            return Some((first, input));
        }
        let received = tokio::select! {
            biased;
            _ = input.cancelled.changed() => return None,
            _ = sleep_until(input.deadline.min(Instant::now() + input.idle)) => Err(Status::deadline_exceeded("worker relay receive deadline exceeded")),
            message = input.inbound.message() => message,
        };
        match received {
            Ok(Some(message)) => Some((message, input)),
            Ok(None) => None,
            Err(status) => {
                input.failure.send_replace(Some(status));
                None
            }
        }
    })
}

type OutputStep = Option<(Result<ProcessingResponse, Status>, Option<Output>)>;

fn output_step(output: Option<Output>) -> futures_util::future::BoxFuture<'static, OutputStep> {
    Box::pin(async move {
        let mut output = output?;
        let pending = output.failure.borrow().clone();
        if let Some(status) = pending {
            return Some((Err(status), None));
        }
        let message = loop {
            tokio::select! {
                biased;
                _ = sleep_until(output.deadline) => break Err(Status::deadline_exceeded("native worker stream lifetime exceeded")),
                changed = output.failure.changed(), if !output.failure_closed => {
                    if let Some(status) = output.failure.borrow().clone() { break Err(status); }
                    if changed.is_err() { output.failure_closed = true; }
                }
                result = output.inbound.message() => break result,
            }
        };
        match message {
            Ok(Some(message)) => Some((Ok(message), Some(output))),
            Ok(None) => None,
            Err(status) => Some((Err(status), None)),
        }
    })
}

enum RelayReply {
    Frame(Box<ProcessingResponse>),
    Failed(Status),
    End,
}
struct RelayReplies {
    receiver: ReceiverStream<RelayReply>,
    _reservation: Arc<Reservation>,
    ended: bool,
}
impl Stream for RelayReplies {
    type Item = Result<ProcessingResponse, Status>;
    fn poll_next(
        self: Pin<&mut Self>,
        context: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Self::Item>> {
        use std::task::Poll;
        let this = self.get_mut();
        if this.ended {
            return Poll::Ready(None);
        }
        match Pin::new(&mut this.receiver).poll_next(context) {
            Poll::Pending => Poll::Pending,
            Poll::Ready(Some(RelayReply::Frame(message))) => Poll::Ready(Some(Ok(*message))),
            Poll::Ready(Some(RelayReply::End)) => {
                this.ended = true;
                Poll::Ready(None)
            }
            Poll::Ready(Some(RelayReply::Failed(status))) => {
                this.ended = true;
                Poll::Ready(Some(Err(status)))
            }
            Poll::Ready(None) => {
                this.ended = true;
                Poll::Ready(Some(Err(Status::unavailable(
                    "native relay ended without terminal acknowledgement",
                ))))
            }
        }
    }
}
enum Destination {
    Direct(Channel),
    Composite(composite_routes::Routes),
}
struct RelayJob {
    input: Input,
    failure: watch::Receiver<Option<Status>>,
    cancel_input: Cancel,
    reservation: Arc<Reservation>,
    destination: Destination,
    opening_idle: Duration,
    max_message: usize,
    shutdown: CancellationToken,
    sender: mpsc::Sender<RelayReply>,
}
async fn relay_job(job: RelayJob) {
    let RelayJob {
        input,
        failure,
        cancel_input,
        reservation,
        destination,
        opening_idle,
        max_message,
        shutdown,
        sender,
    } = job;
    // Composite decoding/routing happens only after task registration and
    // outside the admission mutex. The original IO permit/deadline is retained.
    let (channel, input) = match destination {
        Destination::Direct(channel) => (channel, input),
        Destination::Composite(routes) => {
            match composite_routes::open(input, routes, &shutdown, &sender, opening_idle).await {
                Ok(selected) => selected,
                Err(status) => {
                    let _ = sender.try_send(RelayReply::Failed(status));
                    return;
                }
            }
        }
    };
    let deadline = input.deadline;
    let forwarded = Forwarded(Box::pin(stream::unfold(input, input_step)));
    let io = match reservation.as_ref() {
        Reservation::Composite { _io } => Some(Arc::clone(_io)),
        Reservation::Direct { .. } => None,
    };
    let mut client = ExternalProcessorClient::new(io_gate::Transport::new(channel, io))
        .max_decoding_message_size(max_message)
        .max_encoding_message_size(max_message);
    // Private administrative metadata is never copied from the frontend.
    let response = tokio::select! {
        biased;
        () = shutdown.cancelled() => return,
        () = sender.closed() => return,
        result = timeout_at(deadline, client.process(forwarded)) => result,
    };
    let response = match response {
        Ok(Ok(response)) => response,
        Ok(Err(status)) => {
            let _ = sender.try_send(RelayReply::Failed(status));
            return;
        }
        Err(_) => {
            let _ = sender.try_send(RelayReply::Failed(Status::deadline_exceeded(
                "native worker opening deadline exceeded",
            )));
            return;
        }
    };
    let output = Output {
        inbound: response.into_inner(),
        failure,
        _cancel: cancel_input,
        _reservation: reservation,
        deadline,
        failure_closed: false,
    };
    let mut replies = Box::pin(stream::unfold(Some(output), output_step));
    loop {
        let item = tokio::select! {
            biased;
            () = shutdown.cancelled() => return,
            () = sender.closed() => return,
            item = replies.next() => item,
        };
        let (reply, terminal) = match item {
            Some(Ok(message)) => (RelayReply::Frame(Box::new(message)), false),
            Some(Err(status)) => (RelayReply::Failed(status), true),
            None => (RelayReply::End, true),
        };
        tokio::select! {
            biased;
            () = shutdown.cancelled() => return,
            result = sender.send(reply) => if result.is_err() { return; },
        }
        if terminal {
            return;
        }
    }
}
#[derive(Clone)]
struct Relay {
    channels: Arc<Vec<Channel>>,
    admission: WorkerAdmission,
    gate: Arc<Mutex<()>>,
    tasks: TaskTracker,
    cancel: CancellationToken,
    limits: StreamLimits,
    max_message: usize,
    frame_budget: usize,
    composite: bool,
    routes: Option<composite_routes::Routes>,
}
#[tonic::async_trait]
impl ExternalProcessor for Relay {
    type ProcessStream = Replies;
    async fn process(
        &self,
        request: Request<Streaming<ProcessingRequest>>,
    ) -> Result<Response<Replies>, Status> {
        // No await, payload decoding or native callback under this registration
        // gate. Drain closes the tracker under the same gate before waiting.
        let _gate = self
            .gate
            .lock()
            .map_err(|_| Status::unavailable("native worker admission gate failed"))?;
        if self.tasks.is_closed() {
            return Err(Status::unavailable("native worker relay admission closed"));
        }
        let (reservation, index, deadline) = if self.composite {
            let io = request
                .extensions()
                .get::<Arc<io_gate::Reservation>>()
                .cloned()
                .ok_or_else(|| Status::unavailable("composite RPC admission missing"))?;
            let deadline = io.deadline;
            (Arc::new(Reservation::Composite { _io: io }), None, deadline)
        } else {
            let lease = self
                .admission
                .try_acquire()
                .map_err(|_| Status::resource_exhausted("native worker admission unavailable"))?;
            let index = lease.worker_index();
            let bytes = lease.try_reserve_bytes(self.frame_budget).map_err(|_| {
                Status::resource_exhausted("native worker relay buffer budget exhausted")
            })?;
            let reservation = Arc::new(Reservation::Direct {
                _transaction: lease,
                _bytes: bytes,
            });
            let deadline = Instant::now()
                + Duration::from_millis(u64::from(self.limits.max_lifetime_ms.get()));
            (reservation, Some(index), deadline)
        };
        let (cancel, cancelled) = watch::channel(false);
        let (failure, failed) = watch::channel(None);
        let input = Input {
            inbound: request.into_inner(),
            first: None,
            cancelled,
            failure,
            _reservation: Arc::clone(&reservation),
            deadline,
            // Composite's native observer owns the idle cause. An earlier
            // parent idle EOF would turn it into a false protocol failure.
            // The parent's global RPC lifetime and owner watchdog still bound
            // every stalled transport, including an unopened child stream.
            idle: Duration::from_millis(u64::from(if self.composite {
                self.limits.max_lifetime_ms.get()
            } else {
                self.limits.idle_timeout_ms.get()
            })),
        };
        let destination = if let Some(index) = index {
            Destination::Direct(self.channels[index].clone())
        } else {
            Destination::Composite(
                self.routes
                    .clone()
                    .ok_or_else(|| Status::internal("composite native routes are unavailable"))?,
            )
        };
        let (sender, receiver) = mpsc::channel(1);
        // TaskTracker owns completion independently of the client's HTTP/2
        // receive window. Cancellation and wait happen before child shutdown.
        self.tasks.spawn(relay_job(RelayJob {
            input,
            failure: failed,
            cancel_input: Cancel(cancel),
            reservation: Arc::clone(&reservation),
            destination,
            opening_idle: Duration::from_millis(u64::from(self.limits.idle_timeout_ms.get())),
            max_message: self.max_message,
            shutdown: self.cancel.clone(),
            sender,
        }));
        let response = RelayReplies {
            receiver: ReceiverStream::new(receiver),
            _reservation: reservation,
            ended: false,
        };
        Ok(Response::new(Box::pin(response)))
    }
}
struct WorkerService {
    processor: ExtProcProcessor,
    engine: composite::Owner,
}
#[tonic::async_trait]
impl ExternalProcessor for WorkerService {
    type ProcessStream = Replies;
    async fn process(
        &self,
        request: Request<Streaming<ProcessingRequest>>,
    ) -> Result<Response<Replies>, Status> {
        if request
            .metadata()
            .get(HEALTH)
            .is_some_and(|value| value == "1")
        {
            self.engine.probe().await?;
            return Ok(Response::new(Box::pin(stream::empty())));
        }
        self.processor.process(request).await
    }
}

struct ChildRole {
    path: PathBuf,
    parent: u32,
    index: usize,
    companion: Option<composite_quotas::Capacity>,
}

async fn child(
    role: ChildRole,
    composite: bool,
    runtime: Option<String>,
    rules: Option<String>,
    limits: StreamLimits,
    max_message: usize,
    stall: Duration,
) -> Result<(), Error> {
    let owner = PrivateListener::bind(&role.path, 8)?;
    let socket = UnixListener::from_std(owner.duplicate_nonblocking_listener()?)?;
    let (engine, worker) = composite::Owner::start(
        composite,
        runtime,
        rules,
        role.index,
        limits,
        role.companion,
    )?;
    let health = engine.clone();
    let watchdog = tokio::spawn(async move {
        loop {
            if !matches!(timeout(stall, health.probe()).await, Ok(Ok(()))) {
                log::error!(
                    "isolated native owner stalled; abnormal process exit, no synthetic P5"
                );
                std::process::exit(124);
            }
            sleep(Duration::from_millis(100)).await;
        }
    });
    let incoming = stream::unfold((socket, owner), move |(socket, owner)| async move {
        loop {
            match socket.accept().await {
                Ok((stream, _)) if peer_matches(&stream, role.parent).is_ok() => {
                    return Some((Ok::<_, io::Error>(stream), (socket, owner)))
                }
                Ok(_) => log::warn!("private native worker rejected a foreign process"),
                Err(error) => return Some((Err(error), (socket, owner))),
            }
        }
    });
    let (processor, authorization) = engine.services(limits);
    let service = WorkerService { processor, engine };
    let served = Server::builder()
        .add_optional_service(authorization.map(|authorization| {
            envoy_types::pb::envoy::service::auth::v3::authorization_server::AuthorizationServer::new(authorization)
                .max_decoding_message_size(max_message)
                .max_encoding_message_size(max_message)
        }))
        .add_service(
            ExternalProcessorServer::new(service)
                .max_decoding_message_size(max_message)
                .max_encoding_message_size(max_message),
        )
        .serve_with_incoming_shutdown(incoming, async {
            let mut byte = [0u8; 1];
            let _ = tokio::io::stdin().read(&mut byte).await;
        })
        .await;
    watchdog.abort();
    let _ = watchdog.await;
    worker
        .join()
        .map_err(|_| invalid("native worker thread panicked"))?;
    served?;
    Ok(())
}

/// Handle explicit private-child or process-pool mode; false preserves legacy bootstrap.
pub(crate) async fn serve_if_configured(
    addr: std::net::SocketAddr,
    composite: bool,
    http: bool,
    runtime: Option<String>,
    rules: Option<String>,
    limits: StreamLimits,
    max_message: usize,
) -> Result<bool, Error> {
    let socket = text(CHILD_SOCKET)?;
    let parent = text(PARENT_PID)?;
    let index = text(WORKER_INDEX)?;
    let count = text(COUNT)?;
    if socket.is_some() || parent.is_some() || index.is_some() {
        if http || count.is_some() || text(DIRECTORY)?.is_some() || text(BYTES)?.is_some() {
            return Err(invalid("private workers require gRPC and cannot nest pools").into());
        }
        let path = socket.ok_or_else(|| invalid("private worker socket missing"))?;
        let parent: u32 = parent
            .ok_or_else(|| invalid("private worker parent PID missing"))?
            .parse()?;
        if parent == 0 || parent == std::process::id() {
            return Err(invalid("private worker parent PID invalid").into());
        }
        let index: usize = index
            .ok_or_else(|| invalid("private worker index missing"))?
            .parse()?;
        if index >= modsecurity_connector_native_engine::workers::MAX_WORKERS {
            return Err(invalid("private worker index out of range").into());
        }
        let companion = composite_quotas::child(
            composite,
            limits.max_active_streams.min(MAX_ACTIVE_STREAMS).get(),
            text(composite_quotas::PENDING)?.as_deref(),
            text(composite_quotas::TOTAL)?.as_deref(),
        )?;
        child(
            ChildRole {
                path: path.into(),
                parent,
                index,
                companion,
            },
            composite,
            runtime,
            rules,
            limits,
            max_message,
            milliseconds(STALL, 30_000)?,
        )
        .await?;
        return Ok(true);
    }
    let Some(count) = count else {
        if [
            DIRECTORY,
            BYTES,
            GRACE,
            STALL,
            composite_quotas::PENDING,
            composite_quotas::TOTAL,
        ]
        .into_iter()
        .map(text)
        .collect::<Result<Vec<_>, _>>()?
        .iter()
        .any(Option::is_some)
        {
            return Err(invalid("worker options require explicit ENGINE_WORKERS").into());
        }
        return Ok(false);
    };
    if text(composite_quotas::PENDING)?.is_some() || text(composite_quotas::TOTAL)?.is_some() {
        return Err(invalid("companion shares require a private worker role").into());
    }
    if http {
        return Err(
            invalid("composite process workers currently require gRPC authorization").into(),
        );
    }
    let active = limits.max_active_streams.min(MAX_ACTIVE_STREAMS).get();
    let workers = count.parse::<WorkerCount>()?.resolve(active)?;
    let companion = if composite {
        Some(composite_quotas::Plan::configured(
            workers,
            active,
            runtime.as_deref(),
        )?)
    } else {
        None
    };
    let frame_budget = if composite {
        composite::frame_budget(max_message)?
    } else {
        max_message
            .checked_mul(RELAY_FRAME_SLOTS)
            .ok_or_else(|| invalid("worker frame budget overflow"))?
    };
    let default_bytes = frame_budget
        .checked_mul(active)
        .ok_or_else(|| invalid("worker aggregate buffer budget overflow"))?;
    let bytes = text(BYTES)?.map_or(Ok(default_bytes), |value| value.parse::<usize>())?;
    let quotas = WorkerLimits::new(workers, active, bytes)?;
    for index in 0..workers.get() {
        if quotas.share(index)?.1 < frame_budget {
            return Err(invalid("worker byte share cannot fund one bounded stream").into());
        }
    }
    let directory =
        Directory::create(PathBuf::from(text(DIRECTORY)?.ok_or_else(|| {
            invalid("ENGINE_SOCKET_DIR required for process workers")
        })?))?;
    let grace = milliseconds(GRACE, 10_000)?;
    let stall = milliseconds(STALL, 30_000)?;
    let listener = TcpListener::bind(addr).await?;
    let mut pool = Pool::start(directory, quotas, grace, stall, max_message, companion).await?;
    if composite {
        return composite::serve(listener, pool, limits, max_message, bytes, frame_budget).await;
    }
    let relay = Relay {
        channels: Arc::new(pool.channels.clone()),
        admission: pool.admission.clone(),
        gate: Arc::clone(&pool.gate),
        tasks: pool.tasks.clone(),
        cancel: pool.cancel.clone(),
        limits,
        max_message,
        frame_budget,
        composite: false,
        routes: None,
    };
    log::info!(
        "ext_proc process pool ready workers={} listener={}",
        workers,
        listener.local_addr()?
    );
    let (shutdown, receiver) = watch::channel(false);
    let grpc = Server::builder()
        .add_service(
            ExternalProcessorServer::new(relay)
                .max_decoding_message_size(max_message)
                .max_encoding_message_size(max_message),
        )
        .serve_with_incoming_shutdown(
            TcpListenerStream::new(listener),
            crate::application::wait_for_shutdown(receiver),
        );
    tokio::pin!(grpc);
    let mut completed = false;
    let result: Result<(), Error> = tokio::select! {
        result = &mut grpc => { completed = true; result.map_err(Into::into) },
        failure = pool.monitor() => failure,
        () = crate::application::shutdown_signal() => Ok(()),
    };
    pool.drain();
    let _ = shutdown.send(true);
    let drained = if completed {
        Ok(Ok(()))
    } else {
        timeout(grace, &mut grpc).await
    };
    let stopped = pool.stop().await;
    result?;
    stopped?;
    match drained {
        Ok(result) => result?,
        Err(_) => return Err(invalid("ext_proc frontend shutdown grace exceeded").into()),
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::num::NonZeroUsize;

    #[tokio::test]
    async fn relay_terminal_acknowledgement_is_required_and_queued_bytes_keep_their_owner() {
        for acknowledged in [false, true] {
            let admission = WorkerAdmission::new(
                WorkerLimits::new(NonZeroUsize::new(1).unwrap(), 1, 8).unwrap(),
            );
            admission.mark_ready(0).unwrap();
            let lease = admission.try_acquire().unwrap();
            let bytes = lease.try_reserve_bytes(8).unwrap();
            let reservation = Arc::new(Reservation::Direct {
                _transaction: lease,
                _bytes: bytes,
            });
            let (sender, receiver) = mpsc::channel(1);
            let mut replies = RelayReplies {
                receiver: ReceiverStream::new(receiver),
                _reservation: reservation,
                ended: false,
            };
            sender
                .send(if acknowledged {
                    RelayReply::End
                } else {
                    RelayReply::Frame(Box::default())
                })
                .await
                .unwrap();
            drop(sender);
            assert_eq!(admission.snapshot().reserved_bytes, 8);
            if acknowledged {
                assert!(replies.next().await.is_none());
            } else {
                assert!(replies.next().await.unwrap().is_ok());
                assert_eq!(
                    replies.next().await.unwrap().unwrap_err().code(),
                    tonic::Code::Unavailable
                );
                assert!(replies.next().await.is_none());
            }
            assert_eq!(admission.snapshot().active, 1);
            assert_eq!(admission.snapshot().reserved_bytes, 8);
            drop(replies);
            assert_eq!(admission.snapshot().active, 0);
            assert_eq!(admission.snapshot().reserved_bytes, 0);
        }
    }
}
