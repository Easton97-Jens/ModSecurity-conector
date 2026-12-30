// SPDX-License-Identifier: Apache-2.0
//! Canonical response registry on one native owner; transport messages own data.
#![forbid(unsafe_code)]

use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use futures_util::{
    stream::{self, BoxStream, SelectAll},
    StreamExt,
};
use modsecurity_core::{
    runtime::connector_runtime::{CompanionRegistry, ResponseHandle},
    transaction_contract::{clock_now_ms, ErrorClass},
};
use tokio::{
    sync::{mpsc, oneshot, OwnedSemaphorePermit},
    time::{timeout_at, Instant, MissedTickBehavior},
};
use tonic::Status;
use zeroize::Zeroizing;

use super::{
    deadline_exceeded,
    runtime::{Backend, Selection},
    stream::{PendingStream, Stream},
    Admission, Command, Session,
};
use crate::server::{StreamLimits, MAX_ACTIVE_STREAMS};

struct Controller {
    sender: mpsc::Sender<Control>,
    next: AtomicU64,
    capacity: usize,
}

/// Sendable transport-only access to the canonical native authorization owner.
#[derive(Clone)]
pub struct Engine(Arc<Controller>);

pub(super) struct Association {
    id: u64,
    sender: mpsc::Sender<Control>,
}

/// Owns an unclaimed transfer until its transport confirms the complete reply.
/// The cancellation signal and token contain no native SDK handle.
pub(crate) struct PendingHandoff {
    handle: Zeroizing<String>,
    expires: Instant,
    cancellation: Option<oneshot::Sender<ErrorClass>>,
}

impl PendingHandoff {
    pub(crate) fn handle(&self) -> &str {
        &self.handle
    }

    pub(crate) const fn expires(&self) -> Instant {
        self.expires
    }

    pub(crate) fn confirm_written(mut self) {
        self.cancellation.take();
    }

    // gRPC preserves its existing internal-transfer confirmation. This is
    // deliberately distinct from an HTTP writer's complete-write receipt.
    pub(super) fn confirm_internal(mut self) -> String {
        self.cancellation.take();
        self.handle.to_string()
    }
}

impl Drop for PendingHandoff {
    fn drop(&mut self) {
        if let Some(cancellation) = self.cancellation.take() {
            let _ = cancellation.send(ErrorClass::Connector);
        }
    }
}

enum Control {
    Probe(oneshot::Sender<()>),
    Open {
        id: u64,
        admission: Admission,
    },
    Handoff {
        id: u64,
        reply: oneshot::Sender<Result<PendingHandoff, Status>>,
    },
    Claim {
        id: u64,
        handle: String,
        commands: mpsc::Receiver<Command>,
        reply: oneshot::Sender<Result<Instant, Status>>,
    },
}

enum Event {
    Command(u64, Box<Command>),
    Closed(u64),
    TransferResolved(String, Option<ErrorClass>),
}

struct Active<'s, 'r> {
    // Drop the native owner before returning its transport admission permit.
    stream: Stream<'r, 's>,
    permit: OwnedSemaphorePermit,
    deadline: Instant,
    expires: Instant,
}

struct Pending {
    metadata: PendingStream,
    handle: ResponseHandle,
    permit: OwnedSemaphorePermit,
    deadline: Instant,
    expires: Instant,
}

impl Engine {
    /// Load the canonical authorization/response-companion profile on one owner.
    ///
    /// # Errors
    /// Configuration, native engine, registry or owner startup failed.
    pub fn start(rules: String, limits: StreamLimits) -> Result<(Self, JoinHandle<()>), String> {
        Self::start_selected(Selection::Rules(rules), limits, None)
    }

    /// Load operator configuration without transferring any native handle.
    ///
    /// # Errors
    /// Configuration, native engine, registry or owner startup failed.
    pub fn start_with_configuration(
        path: String,
        limits: StreamLimits,
    ) -> Result<(Self, JoinHandle<()>), String> {
        Self::start_selected(Selection::Configuration(path), limits, None)
    }

    /// Loads a worker-specific event partition on the original native owner.
    pub(crate) fn start_process_worker(
        path: String,
        index: usize,
        limits: StreamLimits,
        pending: usize,
        total: usize,
    ) -> Result<(Self, JoinHandle<()>), String> {
        Self::start_selected(
            Selection::WorkerConfiguration(path, index),
            limits,
            Some((pending, total)),
        )
    }

    /// Rules-only private workers receive the same finite companion shares.
    pub(crate) fn start_rules_process_worker(
        rules: String,
        limits: StreamLimits,
        pending: usize,
        total: usize,
    ) -> Result<(Self, JoinHandle<()>), String> {
        Self::start_selected(Selection::Rules(rules), limits, Some((pending, total)))
    }

    /// Observes that the native owner loop responds, without creating a transaction.
    pub(crate) async fn probe(&self) -> Result<(), Status> {
        let (reply, result) = oneshot::channel();
        self.0
            .sender
            .send(Control::Probe(reply))
            .await
            .map_err(|_| Status::unavailable("native authorization owner stopped"))?;
        result
            .await
            .map_err(|_| Status::unavailable("native authorization owner stopped"))
    }

    fn start_selected(
        selection: Selection,
        limits: StreamLimits,
        capacity: Option<(usize, usize)>,
    ) -> Result<(Self, JoinHandle<()>), String> {
        let (sender, receiver) = mpsc::channel(MAX_ACTIVE_STREAMS.get());
        let (ready, result) = std::sync::mpsc::sync_channel(1);
        let worker = thread::Builder::new()
            .name("envoy-authz-native".into())
            .spawn(move || {
                let initialized = (|| {
                    let scheduler = tokio::runtime::Builder::new_current_thread()
                        .enable_time()
                        .build()
                        .map_err(|error| error.to_string())?;
                    let backend = Backend::load(selection, "envoy-ext-authz")?;
                    Ok::<_, String>((scheduler, backend))
                })();
                match initialized {
                    Ok((scheduler, backend)) => {
                        scheduler.block_on(run(backend, receiver, ready, limits, capacity))
                    }
                    Err(error) => {
                        let _ = ready.send(Err(error));
                    }
                }
            })
            .map_err(|error| error.to_string())?;
        match result.recv() {
            Ok(Ok(capacity)) => Ok((
                Self(Arc::new(Controller {
                    sender,
                    next: AtomicU64::new(1),
                    capacity,
                })),
                worker,
            )),
            Ok(Err(error)) => {
                let _ = worker.join();
                Err(error)
            }
            Err(_) => {
                let _ = worker.join();
                Err("native authorization owner exited during startup".to_owned())
            }
        }
    }

    pub(crate) fn capacity(&self) -> usize {
        self.0.capacity
    }

    fn id(&self) -> Result<u64, Status> {
        let mut current = self.0.next.load(Ordering::Relaxed);
        loop {
            let next = current.checked_add(1).ok_or_else(|| {
                Status::resource_exhausted("native session identifiers exhausted")
            })?;
            match self.0.next.compare_exchange_weak(
                current,
                next,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => return Ok(current),
                Err(actual) => current = actual,
            }
        }
    }

    pub(crate) fn admit(
        &self,
        permit: OwnedSemaphorePermit,
        deadline: Instant,
    ) -> Result<Session, Status> {
        let id = self.id()?;
        let (commands, receiver) = mpsc::channel(1);
        self.0
            .sender
            .try_send(Control::Open {
                id,
                admission: Admission {
                    commands: receiver,
                    permit,
                    deadline,
                },
            })
            .map_err(queue_error)?;
        Ok(Session {
            commands,
            deadline,
            association: Some(Association {
                id,
                sender: self.0.sender.clone(),
            }),
        })
    }

    pub(crate) async fn claim(&self, handle: String, deadline: Instant) -> Result<Session, Status> {
        let id = self.id()?;
        let (commands, receiver) = mpsc::channel(1);
        let (reply, result) = oneshot::channel();
        self.0
            .sender
            .try_send(Control::Claim {
                id,
                handle,
                commands: receiver,
                reply,
            })
            .map_err(queue_error)?;
        let original_deadline = timeout_at(deadline, result)
            .await
            .map_err(|_| deadline_exceeded())?
            .map_err(|_| Status::unavailable("native authorization owner stopped"))??;
        Ok(Session {
            commands,
            deadline: original_deadline,
            association: None,
        })
    }
}

impl Association {
    pub(super) async fn handoff(&self, deadline: Instant) -> Result<PendingHandoff, Status> {
        let (reply, result) = oneshot::channel();
        self.sender
            .try_send(Control::Handoff { id: self.id, reply })
            .map_err(queue_error)?;
        timeout_at(deadline, result)
            .await
            .map_err(|_| deadline_exceeded())?
            .map_err(|_| Status::unavailable("native authorization owner stopped"))?
    }
}

fn queue_error(error: mpsc::error::TrySendError<Control>) -> Status {
    match error {
        mpsc::error::TrySendError::Full(_) => {
            Status::resource_exhausted("native authorization queue is full")
        }
        mpsc::error::TrySendError::Closed(_) => {
            Status::unavailable("native authorization owner stopped")
        }
    }
}

fn events(id: u64, commands: mpsc::Receiver<Command>) -> BoxStream<'static, Event> {
    stream::unfold(Some(commands), move |state| async move {
        let mut commands = state?;
        match commands.recv().await {
            Some(command) => Some((Event::Command(id, Box::new(command)), Some(commands))),
            None => Some((Event::Closed(id), None)),
        }
    })
    .boxed()
}

async fn run(
    backend: Backend,
    mut controls: mpsc::Receiver<Control>,
    ready: std::sync::mpsc::SyncSender<Result<usize, String>>,
    limits: StreamLimits,
    capacity: Option<(usize, usize)>,
) {
    let registry = CompanionRegistry::new();
    let config = backend.runtime.configuration();
    let configured_total = config
        .response_companion_total_limit()
        .min(limits.max_active_streams.min(MAX_ACTIVE_STREAMS).get());
    let configured_pending = config
        .response_companion_pending_limit()
        .min(configured_total);
    let (pending_limit, total) = capacity.unwrap_or((configured_pending, configured_total));
    if pending_limit == 0
        || total == 0
        || pending_limit > total
        || pending_limit > configured_pending
        || total > configured_total
        || registry.configure(pending_limit, total).is_err()
    {
        let _ = ready.send(Err(
            "native authorization registry configuration failed".to_owned()
        ));
        return;
    }
    if ready.send(Ok(total)).is_err() {
        return;
    }
    let ttl_ms = config.response_companion_ttl_ms();
    let mut active = HashMap::<u64, Active<'_, '_>>::new();
    let mut pending = HashMap::<String, Pending>::new();
    let mut receivers = SelectAll::new();
    let mut tick = tokio::time::interval(Duration::from_millis(10));
    tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut accepting = true;
    loop {
        tokio::select! {
            control=controls.recv(),if accepting=>match control {
                Some(Control::Probe(reply))=>{let _=reply.send(());}
                Some(Control::Open {id,admission})=>{
                    let Admission {commands,permit,deadline}=admission;
                    active.insert(id,Active {stream:Stream::new(&backend),permit,deadline,expires:deadline});
                    receivers.push(events(id,commands));
                }
                Some(Control::Handoff {id,reply})=>{
                    if reply.is_closed() {continue;}
                    let result=(|| {
                        let Active {mut stream,permit,deadline,expires}=active.remove(&id)
                            .ok_or_else(||Status::failed_precondition("native authorization request is unavailable"))?;
                        if Instant::now()>=expires {stream.timed_out();return Err(deadline_exceeded());}
                        let (handle,metadata)=stream.handoff(&registry,ttl_ms)?;
                        let canonical_id=metadata.canonical_id().to_owned();
                        if pending.contains_key(&canonical_id) {
                            let _=registry.revoke_handle_with_error(&handle,ErrorClass::Connector);
                            return Err(Status::internal("duplicate native transaction identity"));
                        }
                        // This confirms internal controller transfer only. It
                        // records no socket write, host action or HTTP outcome.
                        if registry.confirm_preclaim(&handle).is_err() {
                            let _=registry.revoke_handle_with_error(&handle,ErrorClass::Connector);
                            return Err(Status::unavailable("native response transfer failed"));
                        }
                        let output=Zeroizing::new(handle.as_str().to_owned());
                        let expires=(Instant::now()+Duration::from_millis(ttl_ms)).min(deadline);
                        pending.insert(canonical_id.clone(),Pending {metadata,handle,permit,deadline,expires});
                        let (cancellation,result)=oneshot::channel();
                        let identity=canonical_id.clone();
                        receivers.push(stream::once(async move {
                            Event::TransferResolved(identity,result.await.ok())
                        }).boxed());
                        Ok((PendingHandoff {handle:output,expires,cancellation:Some(cancellation)},canonical_id))
                    })();
                    match result {
                        Ok((handle,id))=>if reply.send(Ok(handle)).is_err() {
                            if let Some(entry)=pending.remove(&id) {
                                let _=registry.revoke_handle_with_error(&entry.handle,ErrorClass::Connector);
                            }
                        },
                        Err(error)=>{let _=reply.send(Err(error));}
                    }
                }
                Some(Control::Claim {id,handle,commands,reply})=>{
                    if reply.is_closed() {continue;}
                    let result=(|| {
                        let handle=ResponseHandle::try_from(handle.as_str()).map_err(|_|invalid_handle())?;
                        let mut session=registry.claim_handle(&handle).map_err(|_|invalid_handle())?;
                        let canonical_id=session.snapshot().map_err(|_|invalid_handle())?.contract.canonical_transaction_id;
                        let entry=pending.remove(&canonical_id).ok_or_else(||Status::internal("native response transport state is unavailable"))?;
                        if Instant::now()>=entry.deadline {
                            let _=session.fail(ErrorClass::EngineTimeout);
                            let _=session.release();
                            return Err(deadline_exceeded());
                        }
                        let stream=Stream::from_observer(&backend,session,entry.metadata);
                        let deadline=entry.deadline;
                        let expires=(Instant::now()+Duration::from_millis(ttl_ms)).min(deadline);
                        active.insert(id,Active {stream,permit:entry.permit,deadline,expires});
                        receivers.push(events(id,commands));
                        Ok(deadline)
                    })();
                    if reply.send(result).is_err() {active.remove(&id);}
                }
                None=>accepting=false,
            },
            Some(event)=receivers.next(),if !receivers.is_empty()=>match event {
                Event::Closed(id)=>{active.remove(&id);}
                Event::TransferResolved(id,cause)=>{
                    // A fast legitimate observer may already own the context.
                    // Cancellation must never revoke an already claimed lease.
                    if let Some(cause)=cause {
                        if let Some(entry)=pending.remove(&id) {
                            let _=registry.revoke_handle_with_error(&entry.handle,cause);
                        }
                    }
                }
                Event::Command(id,command)=>{
                    let command=*command;
                    let Some(entry)=active.get_mut(&id) else {
                        let _=command.reply.send(Err(Status::failed_precondition("native transaction is no longer active")));
                        continue;
                    };
                    if let Some(cause)=command.failure {entry.stream.fail(cause);active.remove(&id);continue;}
                    if command.reply.is_closed() {active.remove(&id);continue;}
                    if Instant::now()>=entry.expires {entry.stream.timed_out();active.remove(&id);continue;}
                    let outcome=match command.message {
                        Some(message)=>entry.stream.handle(&message).map(Some),
                        None=>entry.stream.eof().map(|()|None),
                    };
                    let outcome=if Instant::now()>=entry.expires {
                        entry.stream.timed_out();Err(deadline_exceeded())
                    } else {outcome};
                    if outcome.as_ref().is_err_and(|error|matches!(error.code(),tonic::Code::InvalidArgument|tonic::Code::FailedPrecondition)) {
                        entry.stream.fail(ErrorClass::Protocol);
                    }
                    let complete=!matches!(&outcome,Ok(Some(reply))if !reply.complete);
                    if complete {active.remove(&id);}
                    if command.reply.send(outcome).is_err() {active.remove(&id);}
                }
            },
            _=tick.tick()=>{
                let now=clock_now_ms();
                if now==0||registry.expire(now).is_err() {break;}
                active.retain(|_,entry| {
                    if Instant::now()>=entry.expires {entry.stream.timed_out();false}else{true}
                });
                pending.retain(|_,entry| {
                    if Instant::now()>=entry.expires {
                        let _=registry.revoke_handle_with_error(&entry.handle,ErrorClass::EngineTimeout);
                        false
                    } else {true}
                });
            }
        }
        if !accepting && active.is_empty() {
            break;
        }
    }
    for entry in active.values_mut() {
        entry.stream.fail(ErrorClass::Connector);
    }
    active.clear();
    let _ = registry.shutdown_with_error(ErrorClass::Connector);
    pending.clear();
}

fn invalid_handle() -> Status {
    Status::failed_precondition("missing, expired or unknown Envoy response association")
}
