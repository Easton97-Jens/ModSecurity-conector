// SPDX-License-Identifier: Apache-2.0
//! Bounded synchronous mailbox; no native handle is Send or Sync.
use super::{
    data::{RequestHead, ResponseHead},
    *,
};
use modsecurity_core::{response::Response, runtime::connector_runtime::HostAction};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering},
        mpsc::{self, SyncSender},
        Arc, Condvar, Mutex, PoisonError,
    },
    thread::{self, JoinHandle, ThreadId},
};
use zeroize::Zeroizing;

const MAX_QUEUED: usize = 32;
const CALL_WAIT: Duration = Duration::from_secs(60);
const CHUNK: usize = 16 * 1024;
type Work = Box<dyn FnOnce(&mut State) + Send>;
enum Message {
    Call(Work),
}

type Wake = Arc<(Mutex<bool>, Condvar)>;

/// Set only after every owner-local native allocation has been dropped.
struct Completed(Wake);
impl Drop for Completed {
    fn drop(&mut self) {
        let (lock, changed) = &*self.0;
        *lock.lock().unwrap_or_else(PoisonError::into_inner) = true;
        changed.notify_all();
    }
}

#[derive(Clone)]
pub(crate) struct Client {
    queue: SyncSender<Message>,
    accepting: Arc<AtomicBool>,
    next: Arc<AtomicU64>,
    owner_thread: ThreadId,
    owner_tid: u64,
    wait: Duration,
    wake: Wake,
}

pub(crate) struct Owner {
    client: Client,
    join: Option<JoinHandle<()>>,
    wait: Duration,
}

impl Owner {
    /// Must run in the forked child before unixd changes credentials. Startup
    /// completes every source load on the owner before acknowledging READY.
    pub fn start(
        configuration: Configuration,
        thread_identity: fn() -> u64,
    ) -> Result<Self, String> {
        let (queue, messages) = mpsc::sync_channel(MAX_QUEUED);
        let (ready, observe) = mpsc::sync_channel(1);
        let accepting = Arc::new(AtomicBool::new(true));
        let owner_accepting = Arc::clone(&accepting);
        let wake = Arc::new((Mutex::new(false), Condvar::new()));
        let owner_wake = Arc::clone(&wake);
        let join = thread::Builder::new()
            .name("modsecurity-apache".into())
            .spawn(move || {
                let _completed = Completed(Arc::clone(&owner_wake));
                let identity = (thread::current().id(), thread_identity());
                if identity.1 == 0 {
                    let _ = ready.send(Err("Apache native owner thread setup failed".into()));
                    return;
                }
                let mut state = match State::prepare(configuration) {
                    Ok(state) => state,
                    Err(error) => {
                        let _ = ready.send(Err(error));
                        return;
                    }
                };
                if ready.send(Ok(identity)).is_err() {
                    return;
                }
                loop {
                    state.reap_deferred();
                    match messages.recv_timeout(Duration::from_millis(100)) {
                        Ok(Message::Call(call)) => {
                            // Synchronize notification with producers entering
                            // wait_timeout, so a freed slot cannot lose a wake.
                            let (lock, changed) = &*owner_wake;
                            let guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
                            changed.notify_all();
                            drop(guard);
                            call(&mut state);
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            state.reap_deferred();
                            if !owner_accepting.load(Ordering::Acquire) {
                                break;
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }
            })
            .map_err(|_| "cannot start Apache native owner")?;
        let identity = match observe.recv_timeout(CALL_WAIT) {
            Ok(Ok(identity)) => identity,
            Ok(Err(error)) => {
                if join.is_finished() {
                    let _ = join.join();
                }
                return Err(error);
            }
            Err(_) => {
                // A late READY cannot leave a detached serving owner: its send
                // fails and drops the entirely owner-local native state.
                drop(observe);
                drop(queue);
                return Err("Apache native owner did not become ready".into());
            }
        };
        Ok(Self {
            client: Client {
                queue,
                accepting,
                next: Arc::new(AtomicU64::new(0)),
                owner_thread: identity.0,
                owner_tid: identity.1,
                wait: CALL_WAIT,
                wake,
            },
            join: Some(join),
            wait: CALL_WAIT,
        })
    }

    pub fn client(&self) -> Client {
        self.client.clone()
    }

    pub fn shutdown(&mut self) -> Result<(), String> {
        if self.join.is_none() {
            return Ok(());
        }
        let deadline = Instant::now() + self.wait;
        self.client.accepting.store(false, Ordering::Release);
        // Stop admission without requiring a free mailbox slot. Existing
        // messages drain; an idle receive observes closure within100ms.
        let (lock, changed) = &*self.client.wake;
        let mut completed = lock.lock().unwrap_or_else(PoisonError::into_inner);
        changed.notify_all();
        loop {
            if self.join.as_ref().is_some_and(JoinHandle::is_finished) {
                drop(completed);
                return self
                    .join
                    .take()
                    .expect("observed owner handle")
                    .join()
                    .map_err(|_| "Apache native owner panicked".to_owned());
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err("Apache native owner shutdown deadline exceeded".into());
            }
            let wait = if *completed {
                remaining.min(Duration::from_millis(1))
            } else {
                remaining
            };
            (completed, _) = changed
                .wait_timeout(completed, wait)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        if self.client.accepting.load(Ordering::Acquire) {
            let _ = self.shutdown();
        }
        // A timed-out native call cannot be killed safely as a Rust thread.
        // The entirely owned state may finish later; the host must report the
        // failure and terminate its child process if it cannot drain.
    }
}

impl Client {
    #[cfg(test)]
    pub fn owner_thread(&self) -> ThreadId {
        self.owner_thread
    }
    pub fn owner_tid(&self) -> u64 {
        self.owner_tid
    }

    fn call<T: Send + 'static>(
        &self,
        token: Option<u64>,
        work: impl FnOnce(&mut State) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        if !self.accepting.load(Ordering::Acquire) || thread::current().id() == self.owner_thread {
            return Err(unavailable());
        }
        let deadline = Instant::now() + self.wait;
        // Rendezvous means a timed-out receiver cannot leave an unobserved
        // successful P1 reply: failed delivery reaps the TX on this owner.
        let (reply, result) = mpsc::sync_channel(0);
        let mut message = Message::Call(Box::new(move |state| {
            let answer = work(state);
            if reply.send(answer).is_err() {
                if let Some(token) = token {
                    state.discard(token);
                }
            }
        }));
        let (lock, changed) = &*self.wake;
        let mut guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if !self.accepting.load(Ordering::Acquire) {
                return Err(unavailable());
            }
            if deadline.saturating_duration_since(Instant::now()).is_zero() {
                return Err(unavailable());
            }
            match self.queue.try_send(message) {
                Ok(()) => break,
                Err(mpsc::TrySendError::Disconnected(_)) => return Err(unavailable()),
                Err(mpsc::TrySendError::Full(pending)) => message = pending,
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(unavailable());
            }
            (guard, _) = changed
                .wait_timeout(guard, remaining)
                .unwrap_or_else(PoisonError::into_inner);
        }
        drop(guard);
        let remaining = deadline.saturating_duration_since(Instant::now());
        result.recv_timeout(remaining).map_err(|_| unavailable())?
    }

    #[allow(clippy::too_many_arguments)]
    pub fn begin(
        &self,
        server: u64,
        policy: ServerPolicy,
        fragments: Vec<u64>,
        request: &Request<'_>,
        identity: &str,
        run_id: Option<&str>,
        budget_ms: u32,
    ) -> Result<(Transaction, OwnedDecision), Error> {
        if identity.len() > modsecurity_core::limits::MAX_TRANSACTION_ID_LENGTH
            || run_id.is_some_and(|id| id.len() > 128)
        {
            return Err(unavailable());
        }
        let request = RequestHead::copy(request)?;
        let (identity, run_id) = (
            Zeroizing::new(identity.to_owned()),
            run_id.map(|s| Zeroizing::new(s.to_owned())),
        );
        let token = super::next_identity(&self.next).ok_or_else(unavailable)?;
        let cleanup = Arc::new(AtomicU8::new(CLEANUP_NONE));
        let owner_cleanup = Arc::clone(&cleanup);
        let (decision, identity) = self.call(Some(token), move |state| {
            request.with(|request| {
                state.begin(
                    token,
                    server,
                    &policy,
                    &fragments,
                    request,
                    &identity,
                    run_id.as_deref().map(String::as_str),
                    budget_ms,
                    owner_cleanup,
                )
            })
        })?;
        Ok((
            Transaction {
                client: self.clone(),
                token,
                identity: Zeroizing::new(identity),
                ended: false,
                finish_succeeded: false,
                cleanup,
            },
            decision,
        ))
    }
}

/// A movable reference to the original owner-local transaction, with no native
/// pointer. Event callbacks and APR cleanup may use it on a later host thread.
pub(crate) struct Transaction {
    client: Client,
    token: u64,
    identity: Zeroizing<String>,
    ended: bool,
    finish_succeeded: bool,
    cleanup: Arc<AtomicU8>,
}

impl Transaction {
    pub fn identity(&self) -> &str {
        &self.identity
    }
    fn call<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut NativeTransaction<'_>) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        if self.ended || self.cleanup.load(Ordering::Acquire) != CLEANUP_NONE {
            return Err(unavailable());
        }
        let token = self.token;
        let result = self
            .client
            .call(Some(token), move |state| state.call(token, work));
        if result.is_err() {
            self.mark_cleanup(CLEANUP_FAIL);
        }
        result
    }

    fn append(&mut self, data: &[u8], response: bool) -> Result<(), Error> {
        for bytes in data.chunks(CHUNK) {
            let bytes = Zeroizing::new(bytes.to_vec());
            self.call(move |tx| {
                if response {
                    tx.append_response_body_chunk(&bytes)
                } else {
                    tx.append_request_body_chunk(&bytes)
                }
            })?;
        }
        Ok(())
    }
    pub fn append_request_body(&mut self, bytes: &[u8]) -> Result<(), Error> {
        self.append(bytes, false)
    }
    pub fn append_response_body(&mut self, bytes: &[u8]) -> Result<(), Error> {
        self.append(bytes, true)
    }

    pub fn finish_request_body(&mut self) -> Result<OwnedDecision, Error> {
        self.call(|tx| {
            let mut decision = OwnedDecision::new();
            tx.finish_request_body(&mut decision)?;
            Ok(decision)
        })
    }
    pub fn process_response_headers(
        &mut self,
        response: &Response<'_>,
    ) -> Result<OwnedDecision, Error> {
        let head = ResponseHead::copy(response)?;
        self.call(move |tx| {
            head.with(|response| {
                let mut decision = OwnedDecision::new();
                tx.process_response_headers(response, &mut decision)?;
                Ok(decision)
            })
        })
    }
    pub fn finish_response_body(&mut self) -> Result<OwnedDecision, Error> {
        self.call(|tx| {
            let mut decision = OwnedDecision::new();
            tx.finish_response_body(&mut decision)?;
            Ok(decision)
        })
    }
    pub fn set_response_commit_state(&mut self, headers: bool, body: bool) -> Result<(), Error> {
        self.call(move |tx| tx.set_response_commit_state(headers, body))
    }
    pub fn can_continue_committed_safe_response(
        &self,
        decision: &OwnedDecision,
    ) -> Result<bool, Error> {
        let decision = decision.clone();
        self.call(move |tx| Ok(tx.can_continue_committed_safe_response(&decision.view())))
    }
    pub fn record_safe_response_continuation(
        &mut self,
        decision: &OwnedDecision,
        status: i32,
        body: bool,
    ) -> Result<(), Error> {
        let decision = decision.clone();
        self.call(move |tx| tx.record_safe_response_continuation(&decision.view(), status, body))
    }
    pub fn record_host_action(
        &mut self,
        decision: &OwnedDecision,
        action: HostAction,
    ) -> Result<(), Error> {
        let decision = decision.clone();
        if action.transport_result.len() > 128 {
            return Err(unavailable());
        }
        let transport = action.transport_result.to_owned();
        let (actual_action, visible_http_status, connection_aborted) = (
            action.actual_action,
            action.visible_http_status,
            action.connection_aborted,
        );
        self.call(move |tx| {
            tx.record_host_action(
                &decision.view(),
                HostAction {
                    actual_action,
                    visible_http_status,
                    transport_result: &transport,
                    connection_aborted,
                },
            )
        })
    }
    pub fn fail(&mut self) -> Result<(), Error> {
        self.call(|tx| tx.fail(ErrorClass::Connector))
    }
    pub fn cancel(&mut self) -> Result<(), Error> {
        self.call(|tx| tx.cancel(false))
    }

    pub fn finish(&mut self) -> Result<(), Error> {
        if self.ended {
            return if self.finish_succeeded {
                Ok(())
            } else {
                Err(unavailable())
            };
        }
        if self.cleanup.load(Ordering::Acquire) != CLEANUP_NONE {
            self.ended = true;
            return Err(unavailable());
        }
        let token = self.token;
        let result = self
            .client
            .call(Some(token), move |state| state.finish(token, false));
        self.ended = true;
        self.finish_succeeded = result.is_ok();
        if result.is_err() {
            self.mark_cleanup(CLEANUP_FAIL);
        }
        result
    }

    fn mark_cleanup(&self, intent: u8) {
        self.cleanup.fetch_max(intent, Ordering::Release);
        self.client.wake.1.notify_all();
    }

    /// APR teardown never waits behind the payload queue. The bounded owner
    /// registry retains this scalar intent until the original TX is reaped.
    pub fn defer_cleanup(&mut self, cancel: bool, failed: bool) {
        if !self.ended {
            self.mark_cleanup(if failed {
                CLEANUP_FAIL
            } else if cancel {
                CLEANUP_CANCEL
            } else {
                CLEANUP_FINISH
            });
            self.ended = true;
        }
    }
}

impl Drop for Transaction {
    fn drop(&mut self) {
        if !self.ended {
            self.defer_cleanup(true, false);
        }
    }
}

#[cfg(test)]
mod tests;
