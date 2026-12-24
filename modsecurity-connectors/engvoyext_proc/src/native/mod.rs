// SPDX-License-Identifier: Apache-2.0
//! Production engine bridge. Native handles stay on one owner thread.

mod composite;
mod metadata;
mod runtime;
mod stream;
mod transaction;

use std::thread::{self, JoinHandle};

use envoy_types::pb::envoy::service::ext_proc::v3::ProcessingRequest;
use modsecurity_core::transaction_contract::ErrorClass;
use tokio::{
    sync::{mpsc, oneshot, OwnedSemaphorePermit},
    task::{JoinSet, LocalSet},
    time::{timeout_at, Instant},
};
use tonic::Status;

use self::runtime::{Backend, Selection};
use self::stream::Stream;
pub(crate) use self::stream::StreamReply;
pub use composite::Engine as CompositeEngine;
pub(crate) use composite::PendingHandoff;

/// A handle to the process's libModSecurity worker. The worker holds one
/// engine and frozen rule set, and creates a transaction per admitted stream.
#[derive(Clone)]
pub struct Engine {
    sessions: mpsc::Sender<Admission>,
    health: mpsc::Sender<oneshot::Sender<()>>,
}

struct Admission {
    commands: mpsc::Receiver<Command>,
    permit: OwnedSemaphorePermit,
    deadline: Instant,
}

struct Command {
    message: Option<ProcessingRequest>,
    failure: Option<ErrorClass>,
    reply: oneshot::Sender<Result<Option<StreamReply>, Status>>,
}

pub(crate) struct Session {
    commands: mpsc::Sender<Command>,
    deadline: Instant,
    association: Option<composite::Association>,
}

impl Engine {
    /// Loads a libModSecurity rule file and starts the native owner thread.
    /// Drop all engine handles and sessions before joining the returned thread.
    ///
    /// # Errors
    /// Returns an error when the worker or the engine cannot start, the linked
    /// library is incompatible, or the rule file fails to load.
    pub fn start(rules_file: String) -> Result<(Self, JoinHandle<()>), String> {
        Self::start_selected(Selection::Rules(rules_file))
    }

    /// Loads an operator's shared Runtime configuration on the native owner.
    ///
    /// # Errors
    /// Returns a classified error for configuration, body-mode, profile,
    /// native initialization or worker startup failure.
    pub fn start_with_configuration(path: String) -> Result<(Self, JoinHandle<()>), String> {
        Self::start_selected(Selection::Configuration(path))
    }

    pub(crate) fn start_process_worker(
        path: String,
        index: usize,
    ) -> Result<(Self, JoinHandle<()>), String> {
        Self::start_selected(Selection::WorkerConfiguration(path, index))
    }

    fn start_selected(selection: Selection) -> Result<(Self, JoinHandle<()>), String> {
        let (sessions, admitted) = mpsc::channel(crate::server::MAX_ACTIVE_STREAMS.get());
        let (health, probes) = mpsc::channel(1);
        let (ready, ready_result) = std::sync::mpsc::sync_channel(1);
        let worker = thread::Builder::new()
            .name("envoy-modsecurity".into())
            .spawn(move || {
                let initialized = (|| {
                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_time()
                        .build()
                        .map_err(|error| error.to_string())?;
                    let engine = Backend::load(selection, "envoy-ext-proc")?;
                    Ok::<_, String>((runtime, engine))
                })();
                match initialized {
                    Ok((runtime, engine)) => {
                        if ready.send(Ok(())).is_ok() {
                            LocalSet::new().block_on(&runtime, run(engine, admitted, probes));
                        }
                    }
                    Err(error) => {
                        let _ = ready.send(Err(error));
                    }
                }
            })
            .map_err(|error| error.to_string())?;

        match ready_result.recv() {
            Ok(Ok(())) => Ok((Self { sessions, health }, worker)),
            Ok(Err(error)) => {
                let _ = worker.join();
                Err(error)
            }
            Err(_) => {
                let _ = worker.join();
                Err("native worker exited during startup".to_owned())
            }
        }
    }

    /// Observe the existing owner scheduler without creating a transaction.
    /// Only the isolated worker supervisor turns an unanswered probe into
    /// process failure; no native completion or cleanup is synthesized.
    pub(crate) async fn probe(&self) -> Result<(), Status> {
        let (reply, result) = oneshot::channel();
        self.health
            .send(reply)
            .await
            .map_err(|_| Status::unavailable("native owner stopped"))?;
        result
            .await
            .map_err(|_| Status::unavailable("native owner stopped"))
    }

    pub(crate) fn admit(
        &self,
        permit: OwnedSemaphorePermit,
        deadline: Instant,
    ) -> Result<Session, Status> {
        let (commands, receiver) = mpsc::channel(1);
        self.sessions
            .try_send(Admission {
                commands: receiver,
                permit,
                deadline,
            })
            .map_err(|error| match error {
                mpsc::error::TrySendError::Full(_) => {
                    Status::resource_exhausted("native stream queue is full")
                }
                mpsc::error::TrySendError::Closed(_) => {
                    Status::unavailable("native engine worker stopped")
                }
            })?;
        Ok(Session {
            commands,
            deadline,
            association: None,
        })
    }
}

impl Session {
    pub(crate) const fn deadline(&self) -> Instant {
        self.deadline
    }

    pub(crate) async fn handoff(&self) -> Result<String, Status> {
        self.prepare_handoff()
            .await
            .map(PendingHandoff::confirm_internal)
    }

    pub(crate) async fn prepare_handoff(&self) -> Result<PendingHandoff, Status> {
        self.association
            .as_ref()
            .ok_or_else(|| Status::failed_precondition("native profile has no response handoff"))?
            .handoff(self.deadline)
            .await
    }

    pub(crate) async fn inspect(
        &self,
        message: Option<ProcessingRequest>,
    ) -> Result<Option<StreamReply>, Status> {
        let (reply, result) = oneshot::channel();
        let result = timeout_at(self.deadline, async {
            self.commands
                .send(Command {
                    message,
                    failure: None,
                    reply,
                })
                .await
                .map_err(|_| Status::unavailable("native transaction stopped"))?;
            result
                .await
                .map_err(|_| Status::unavailable("native transaction stopped"))?
        })
        .await
        .map_err(|_| {
            self.fail(ErrorClass::EngineTimeout);
            deadline_exceeded()
        })?;
        if Instant::now() >= self.deadline {
            self.fail(ErrorClass::EngineTimeout);
            return Err(deadline_exceeded());
        }
        result
    }

    /// Preserve a known local protocol/deadline cause before its frontend
    /// drops the session. This carries no native handle and does not assert
    /// a physical downstream disconnect. The receive loop is idle at caller
    /// read deadlines; a stopped owner has already released its transaction.
    pub(crate) fn fail(&self, cause: ErrorClass) {
        let (reply, _) = oneshot::channel();
        let _ = self.commands.try_send(Command {
            message: None,
            failure: Some(cause),
            reply,
        });
    }
}

async fn run(
    engine: Backend,
    mut admitted: mpsc::Receiver<Admission>,
    mut health: mpsc::Receiver<oneshot::Sender<()>>,
) {
    let engine = std::rc::Rc::new(engine);
    let mut tasks = JoinSet::new();
    loop {
        tokio::select! {
            Some(reply) = health.recv() => { let _ = reply.send(()); },
            admission = admitted.recv() => match admission {
                Some(admission) => {
                    let engine = engine.clone();
                    tasks.spawn_local(async move { run_session(&engine, admission).await; });
                }
                None => break,
            },
            Some(finished) = tasks.join_next(), if !tasks.is_empty() => {
                if let Err(error) = finished { log::error!("engvoyext_proc: native transaction task: {error}"); }
            }
        }
    }
    while let Some(finished) = tasks.join_next().await {
        if let Err(error) = finished {
            log::error!("engvoyext_proc: native transaction task: {error}");
        }
    }
}

async fn run_session(engine: &Backend, admission: Admission) {
    let Admission {
        mut commands,
        permit,
        deadline,
    } = admission;
    let mut stream = Stream::new(engine);
    loop {
        let Command {
            message,
            failure,
            reply,
        } = match timeout_at(deadline, commands.recv()).await {
            Ok(Some(command)) => command,
            Ok(None) => break,
            Err(_) => {
                stream.timed_out();
                break;
            }
        };
        if Instant::now() >= deadline {
            stream.timed_out();
            break;
        }
        if let Some(cause) = failure {
            stream.fail(cause);
            break;
        }
        if reply.is_closed() {
            break;
        }
        let outcome = match message {
            Some(message) => stream.handle(&message).map(Some),
            None => stream.eof().map(|()| None),
        };
        let result = if Instant::now() >= deadline {
            stream.timed_out();
            Err(deadline_exceeded())
        } else {
            if outcome.as_ref().is_err_and(|error| {
                matches!(
                    error.code(),
                    tonic::Code::InvalidArgument | tonic::Code::FailedPrecondition
                )
            }) {
                stream.fail(ErrorClass::Protocol);
            }
            outcome
        };
        let complete = match &result {
            Ok(Some(response)) => response.complete,
            _ => true,
        };
        if complete {
            drop(stream);
            drop(permit);
            let _ = reply.send(result);
            return;
        }
        if reply.send(result).is_err() {
            break;
        }
    }
    drop(stream);
    drop(permit);
}

fn deadline_exceeded() -> Status {
    Status::deadline_exceeded("native stream maximum lifetime exceeded")
}
