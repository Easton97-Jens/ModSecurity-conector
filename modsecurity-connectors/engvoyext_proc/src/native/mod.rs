// SPDX-License-Identifier: Apache-2.0
//! Production engine bridge. Native handles stay on one owner thread.

mod metadata;
mod stream;

use std::thread::{self, JoinHandle};

use envoy_types::pb::envoy::service::ext_proc::v3::ProcessingRequest;
use modsecurity_connector_native_engine::LoadedEngine;
use tokio::{
    sync::{mpsc, oneshot, OwnedSemaphorePermit},
    task::{JoinSet, LocalSet},
    time::{timeout_at, Instant},
};
use tonic::Status;

use self::stream::Stream;
pub(crate) use self::stream::StreamReply;

/// A handle to the process's libModSecurity worker. The worker holds one
/// engine and frozen rule set, and creates a transaction per admitted stream.
#[derive(Clone)]
pub struct Engine {
    sessions: mpsc::Sender<Admission>,
}

struct Admission {
    commands: mpsc::Receiver<Command>,
    permit: OwnedSemaphorePermit,
    deadline: Instant,
}

struct Command {
    message: Option<ProcessingRequest>,
    reply: oneshot::Sender<Result<Option<StreamReply>, Status>>,
}

pub(crate) struct Session {
    commands: mpsc::Sender<Command>,
    deadline: Instant,
}

impl Engine {
    /// Loads a libModSecurity rule file and starts the native owner thread.
    /// Drop all engine handles and sessions before joining the returned thread.
    ///
    /// # Errors
    /// Returns an error when the worker or the engine cannot start, the linked
    /// library is incompatible, or the rule file fails to load.
    pub fn start(rules_file: String) -> Result<(Self, JoinHandle<()>), String> {
        let (sessions, admitted) = mpsc::channel(crate::server::MAX_ACTIVE_STREAMS.get());
        let (ready, ready_result) = std::sync::mpsc::sync_channel(1);
        let worker = thread::Builder::new()
            .name("envoy-modsecurity".into())
            .spawn(move || {
                let initialized = (|| {
                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_time()
                        .build()
                        .map_err(|error| error.to_string())?;
                    let engine = LoadedEngine::load("engvoyext_proc (Rust)", &rules_file)?;
                    Ok::<_, String>((runtime, engine))
                })();
                match initialized {
                    Ok((runtime, engine)) => {
                        if ready.send(Ok(())).is_ok() {
                            LocalSet::new().block_on(&runtime, run(engine, admitted));
                        }
                    }
                    Err(error) => {
                        let _ = ready.send(Err(error));
                    }
                }
            })
            .map_err(|error| error.to_string())?;

        match ready_result.recv() {
            Ok(Ok(())) => Ok((Self { sessions }, worker)),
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
        Ok(Session { commands, deadline })
    }
}

impl Session {
    pub(crate) async fn inspect(
        &self,
        message: Option<ProcessingRequest>,
    ) -> Result<Option<StreamReply>, Status> {
        let (reply, result) = oneshot::channel();
        let result = timeout_at(self.deadline, async {
            self.commands
                .send(Command { message, reply })
                .await
                .map_err(|_| Status::unavailable("native transaction stopped"))?;
            result
                .await
                .map_err(|_| Status::unavailable("native transaction stopped"))?
        })
        .await
        .map_err(|_| deadline_exceeded())?;
        if Instant::now() >= self.deadline {
            return Err(deadline_exceeded());
        }
        result
    }
}

async fn run(engine: LoadedEngine, mut admitted: mpsc::Receiver<Admission>) {
    let engine = std::rc::Rc::new(engine);
    let mut tasks = JoinSet::new();
    loop {
        tokio::select! {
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

async fn run_session(engine: &LoadedEngine, admission: Admission) {
    let Admission {
        mut commands,
        permit,
        deadline,
    } = admission;
    let mut stream = Stream::new(engine);
    while let Ok(Some(Command { message, reply })) = timeout_at(deadline, commands.recv()).await {
        if reply.is_closed() || Instant::now() >= deadline {
            break;
        }
        let outcome = match message {
            Some(message) => stream.handle(&message).map(Some),
            None => stream.eof().map(|()| None),
        };
        let result = if Instant::now() >= deadline {
            Err(deadline_exceeded())
        } else {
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
