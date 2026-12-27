// SPDX-License-Identifier: Apache-2.0
//! E2e: bounded ownership of live native response-companion transactions.
//!
//! The registry mutex protects admission/ownership only. A claimed session owns
//! its transaction outside that mutex; native callbacks and cleanup never run
//! under it. Rust borrows replace C's stable entry pointers and in-use leases.

use super::*;
use crate::response::Response;
use crate::transaction_contract::{PhaseRoute, PHASE_MASK_P1, PHASE_MASK_P2};
use std::fmt;
use std::sync::{Mutex, MutexGuard};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

const HANDLE_BYTES: usize = 32;
const HANDLE_LENGTH: usize = HANDLE_BYTES * 2;
const PRECLAIM_TTL_MS: u64 = 5_000;

/// A server-generated, single-claim response capability. Debug output is redacted.
#[derive(Clone)]
pub struct ResponseHandle(Zeroizing<[u8; HANDLE_LENGTH]>);

impl fmt::Debug for ResponseHandle {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("ResponseHandle([redacted])")
    }
}

impl ResponseHandle {
    fn generate() -> Result<Self, Error> {
        let mut random = Zeroizing::new([0u8; HANDLE_BYTES]);
        crate::os::fill_random(random.as_mut()).map_err(|_| {
            registry_error(
                ErrorCode::RuntimeUnavailable,
                "secure opaque response handles require a supported random source",
            )
        })?;
        let mut handle = Zeroizing::new([0u8; HANDLE_LENGTH]);
        const HEX: &[u8; 16] = b"0123456789abcdef";
        for (index, byte) in random.iter().copied().enumerate() {
            handle[index * 2] = HEX[usize::from(byte >> 4)];
            handle[index * 2 + 1] = HEX[usize::from(byte & 15)];
        }
        Ok(Self(handle))
    }

    /// Borrow the capability for the private observer transport. Never log it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        // Generated and parsed handles contain only lower-case ASCII hex.
        std::str::from_utf8(self.0.as_ref()).expect("validated ASCII response handle")
    }

    fn matches(&self, actual: &Self) -> bool {
        bool::from(self.0[..].ct_eq(&actual.0[..]))
    }
}

impl TryFrom<&str> for ResponseHandle {
    type Error = Error;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        if value.len() != HANDLE_LENGTH
            || !value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(registry_error(
                ErrorCode::CorrelationMissing,
                "response companion capability is missing or invalid",
            ));
        }
        let mut handle = Zeroizing::new([0u8; HANDLE_LENGTH]);
        handle.copy_from_slice(value.as_bytes());
        Ok(Self(handle))
    }
}

impl core::str::FromStr for ResponseHandle {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::try_from(value)
    }
}

struct Entry<'r, O: RuntimeOps> {
    handle: ResponseHandle,
    canonical_id: Zeroizing<String>,
    transaction: Option<RuntimeTransaction<'r, O>>,
    claimed: bool,
    refreshed: bool,
    expires_at_ms: u64,
    preclaim_deadline_ms: u64,
    ttl_ms: u64,
}

struct RegistryState<'r, O: RuntimeOps> {
    entries: Vec<Option<Entry<'r, O>>>,
    pending_limit: usize,
    closing: bool,
    pending_rejections: u64,
    total_rejections: u64,
    last_exhaustion_log_ms: Option<u64>,
    suppressed_logs: u64,
}

/// Payload-free admission and occupancy counters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompanionStats {
    /// Entries still awaiting a transport claim.
    pub pending: usize,
    /// Pending plus active reservations.
    pub occupied: usize,
    /// Maximum pending reservations.
    pub pending_capacity: usize,
    /// Maximum simultaneous pending plus active reservations.
    pub total_capacity: usize,
    /// Rejected admissions due to the pending limit.
    pub pending_limit_rejections: u64,
    /// Rejected admissions due to the total limit.
    pub total_limit_rejections: u64,
}

/// A bounded registry of live transactions, independent of host transport.
/// Auto-traits follow the native transaction/ops types; no Send/Sync is asserted.
pub struct CompanionRegistry<'r, O: RuntimeOps> {
    state: Mutex<RegistryState<'r, O>>,
    now: Box<dyn Fn() -> u64 + Send + Sync>,
}

impl<O: RuntimeOps> Default for CompanionRegistry<'_, O> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'r, O: RuntimeOps> CompanionRegistry<'r, O> {
    /// Initialize the C default pending/total capacities.
    #[must_use]
    pub fn new() -> Self {
        Self::with_clock(Box::new(clock_now_ms))
    }

    fn with_clock(now: Box<dyn Fn() -> u64 + Send + Sync>) -> Self {
        Self {
            state: Mutex::new(RegistryState {
                entries: (0..super::super::RESPONSE_COMPANION_ACTIVE_CAPACITY)
                    .map(|_| None)
                    .collect(),
                pending_limit: super::super::RESPONSE_COMPANION_CAPACITY,
                closing: false,
                pending_rejections: 0,
                total_rejections: 0,
                last_exhaustion_log_ms: None,
                suppressed_logs: 0,
            }),
            now,
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, RegistryState<'r, O>>, Error> {
        self.state.lock().map_err(|_| {
            registry_error(
                ErrorCode::RuntimeUnavailable,
                "response companion registry synchronization failed",
            )
        })
    }

    /// Change admission limits only while the registry is empty and open.
    ///
    /// # Errors
    /// Invalid bounds, occupied/closing registry, or synchronization failure.
    pub fn configure(&self, pending: usize, total: usize) -> Result<(), Error> {
        if pending == 0 || pending > total || total > super::super::RESPONSE_COMPANION_MAX_CAPACITY
        {
            return Err(registry_error(
                ErrorCode::InvalidConfig,
                "response companion limits require 1 <= pending <= total <= 1024",
            ));
        }
        let mut state = self.lock()?;
        if state.closing {
            return Err(closing_error());
        }
        if state.entries.iter().any(Option::is_some) {
            return Err(registry_error(
                ErrorCode::PhaseSequence,
                "response companion limits may change only while the registry is empty",
            ));
        }
        state.pending_limit = pending;
        state.entries = (0..total).map(|_| None).collect();
        Ok(())
    }

    /// Reserve a slot and hand off a completed P1/P2 transaction.
    /// On refusal, the consumed transaction records the actual rejection before
    /// RAII cleanup (C callers perform that cleanup themselves). The first
    /// native/technical failure, if any, remains the original cause.
    ///
    /// # Errors
    /// Wrong profile/state, invalid TTL, unavailable randomness, duplicate
    /// identity/capability, capacity exhaustion, closing or synchronization failure.
    pub fn handoff(
        &self,
        transaction: RuntimeTransaction<'r, O>,
        ttl_ms: u64,
    ) -> Result<ResponseHandle, Error> {
        let mut pending = Some(transaction);
        let result = self.handoff_pending(&mut pending, ttl_ms);
        if let (Err(failure), Some(tx)) = (&result, pending.as_mut()) {
            let cause = match failure.code {
                ErrorCode::RuntimeUnavailable => ErrorClass::EngineUnavailable,
                ErrorCode::PhaseSequence => ErrorClass::PhaseSequence,
                ErrorCode::Timeout => ErrorClass::EngineTimeout,
                ErrorCode::Protocol => ErrorClass::Protocol,
                _ => ErrorClass::Connector,
            };
            let _ = tx.fail(cause);
        }
        result
    }

    fn handoff_pending(
        &self,
        candidate: &mut Option<RuntimeTransaction<'r, O>>,
        ttl_ms: u64,
    ) -> Result<ResponseHandle, Error> {
        let transaction = candidate.as_mut().expect("owned handoff candidate");
        if ttl_ms == 0
            || transaction.completion.finish_attempted
            || transaction.completion.finished
            || transaction.completion.response_companion_handed_off
        {
            return Err(registry_error(
                ErrorCode::Internal,
                "response companion handoff requires a live transaction and handle output",
            ));
        }
        let profile = transaction.runtime.profile.as_ref();
        let contract = transaction.contract();
        if transaction_contract::profile_phase_route(profile, Phase::ResponseHeaders)
            != PhaseRoute::CompanionRequired
            || transaction_contract::profile_phase_route(profile, Phase::ResponseBody)
                != PhaseRoute::CompanionRequired
            || contract.active_phase.is_some()
            || contract.completed_phase_mask != (PHASE_MASK_P1 | PHASE_MASK_P2)
            || contract.status != ContractStatus::WaitingForNextPhase
        {
            return Err(registry_error(
                ErrorCode::PhaseSequence,
                "response companion handoff requires completed P1 and P2",
            ));
        }
        let now = (self.now)();
        let deadline = now.checked_add(ttl_ms).ok_or_else(|| {
            registry_error(
                ErrorCode::InvalidConfig,
                "response companion TTL overflows the monotonic clock",
            )
        })?;
        let handle = ResponseHandle::generate()?;
        self.expire(now)?;
        let mut state = self.lock()?;
        if state.closing {
            return Err(closing_error());
        }
        let mut pending = 0;
        let mut occupied = 0;
        for entry in state.entries.iter().flatten() {
            occupied += 1;
            pending += usize::from(!entry.claimed);
            if entry.canonical_id.as_str() == contract.canonical_transaction_id {
                return Err(registry_error(
                    ErrorCode::PhaseSequence,
                    "response companion canonical transaction ID is already registered",
                ));
            }
            if entry.handle.matches(&handle) {
                return Err(registry_error(
                    ErrorCode::RuntimeUnavailable,
                    "secure response companion handle collision",
                ));
            }
        }
        if pending >= state.pending_limit || occupied == state.entries.len() {
            if pending >= state.pending_limit {
                state.pending_rejections = state.pending_rejections.saturating_add(1);
            } else {
                state.total_rejections = state.total_rejections.saturating_add(1);
            }
            let emit = state
                .last_exhaustion_log_ms
                .is_none_or(|last| now.saturating_sub(last) >= 1_000);
            let report = (
                state.pending_limit,
                state.entries.len(),
                state.pending_rejections,
                state.total_rejections,
                state.suppressed_logs,
            );
            if emit {
                state.last_exhaustion_log_ms = Some(now);
                state.suppressed_logs = 0;
            } else {
                state.suppressed_logs = state.suppressed_logs.saturating_add(1);
            }
            drop(state);
            if emit {
                log::warn!("response companion capacity exhausted: pending={pending}/{} occupied={occupied}/{} pending_limit_rejections={} total_limit_rejections={} suppressed={}", report.0, report.1, report.2, report.3, report.4);
            }
            return Err(registry_error(
                ErrorCode::RuntimeUnavailable,
                "response companion registry capacity is exhausted",
            ));
        }
        let transition = transaction.contract_mut().handoff_response_companion(now);
        if transition != Transition::Ok {
            return Err(registry_error(
                ErrorCode::PhaseSequence,
                "response companion handoff violates the shared contract",
            ));
        }
        transaction.completion.response_companion_handed_off = true;
        let canonical_id = Zeroizing::new(transaction.contract().canonical_transaction_id.clone());
        let slot = state
            .entries
            .iter_mut()
            .find(|entry| entry.is_none())
            .expect("admitted free slot");
        *slot = Some(Entry {
            handle: handle.clone(),
            canonical_id,
            transaction: candidate.take(),
            claimed: false,
            refreshed: false,
            expires_at_ms: now + ttl_ms.min(PRECLAIM_TTL_MS),
            preclaim_deadline_ms: deadline,
            ttl_ms,
        });
        Ok(handle)
    }

    /// Extend a pending preclaim once, within its original absolute deadline.
    ///
    /// # Errors
    /// Unknown, expired, claimed, already-confirmed or closing capability.
    pub fn confirm_preclaim(&self, handle: &ResponseHandle) -> Result<(), Error> {
        let mut state = self.lock()?;
        let now = (self.now)();
        if !state.closing {
            for entry in state.entries.iter_mut().flatten() {
                if entry.handle.matches(handle) {
                    if !entry.claimed
                        && !entry.refreshed
                        && entry.expires_at_ms > now
                        && entry.preclaim_deadline_ms > now
                        && entry
                            .transaction
                            .as_ref()
                            .is_some_and(|tx| tx.contract().status == ContractStatus::HandedOff)
                    {
                        entry.refreshed = true;
                        entry.expires_at_ms = entry.preclaim_deadline_ms;
                        return Ok(());
                    }
                    break;
                }
            }
        }
        Err(missing_error(
            "response companion capability cannot be confirmed",
        ))
    }

    /// Revoke an unclaimed capability, then timeout/clean it outside the lock.
    ///
    /// # Errors
    /// The capability is unknown, already claimed, or the registry is poisoned.
    pub fn revoke_handle(&self, handle: &ResponseHandle) -> Result<(), Error> {
        self.revoke_unclaimed(handle, None)
    }

    /// Revoke an unpublished, unclaimed capability after a typed controller or
    /// transport failure. A claimed observer retains its original ownership.
    /// Native cleanup runs outside the registry lock and retains total capacity
    /// until it finishes. This does not invent an HTTP peer disconnect or a
    /// native inspection-limit result.
    ///
    /// # Errors
    /// An unsupported cause, unknown/already claimed capability, or poisoned
    /// registry. Invalid causes leave the pending entry untouched.
    pub fn revoke_handle_with_error(
        &self,
        handle: &ResponseHandle,
        cause: ErrorClass,
    ) -> Result<(), Error> {
        if !matches!(
            cause,
            ErrorClass::Connector
                | ErrorClass::Protocol
                | ErrorClass::EngineTimeout
                | ErrorClass::EngineUnavailable
                | ErrorClass::InvalidEngineResponse
        ) {
            return Err(registry_error(
                ErrorCode::InvalidConfig,
                "unclaimed capability revocation requires a typed technical failure",
            ));
        }
        self.revoke_unclaimed(handle, Some(cause))
    }

    fn revoke_unclaimed(
        &self,
        handle: &ResponseHandle,
        cause: Option<ErrorClass>,
    ) -> Result<(), Error> {
        let (index, transaction) = {
            let mut state = self.lock()?;
            let index = state
                .entries
                .iter()
                .position(|entry| {
                    entry
                        .as_ref()
                        .is_some_and(|entry| !entry.claimed && entry.handle.matches(handle))
                })
                .ok_or_else(|| missing_error("response companion capability is unavailable"))?;
            let entry = state.entries[index].as_mut().expect("matched entry");
            entry.claimed = true;
            (index, entry.transaction.take())
        };
        if let Some(mut tx) = transaction {
            if let Some(cause) = cause {
                let _ = tx.fail(cause);
            } else {
                let _ = tx.timeout();
            }
            drop(tx);
        }
        self.detach(index)
    }

    /// Claim a capability once, retaining total capacity until session cleanup.
    ///
    /// # Errors
    /// Unknown/replayed/expired capability, shutdown, TTL overflow or bad contract.
    pub fn claim_handle(
        &self,
        handle: &ResponseHandle,
    ) -> Result<CompanionSession<'_, 'r, O>, Error> {
        let now = (self.now)();
        self.expire(now)?;
        let (index, mut transaction, expires_at_ms) = {
            let mut state = self.lock()?;
            if state.closing {
                return Err(closing_error());
            }
            let index = state
                .entries
                .iter()
                .position(|entry| {
                    entry.as_ref().is_some_and(|entry| {
                        !entry.claimed && entry.expires_at_ms > now && entry.handle.matches(handle)
                    })
                })
                .ok_or_else(|| missing_error("response companion capability is unavailable"))?;
            let entry = state.entries[index].as_mut().expect("matched entry");
            let expires = now.checked_add(entry.ttl_ms).ok_or_else(|| {
                registry_error(
                    ErrorCode::InvalidConfig,
                    "response companion TTL overflows the monotonic clock",
                )
            })?;
            let transaction = entry
                .transaction
                .take()
                .ok_or_else(|| missing_error("response companion transaction is unavailable"))?;
            entry.claimed = true;
            entry.expires_at_ms = expires;
            (index, transaction, expires)
        };
        let transition = transaction.contract_mut().claim_response_companion(now);
        if transition != Transition::Ok {
            let _ = transaction.timeout();
            drop(transaction);
            self.detach(index)?;
            return Err(registry_error(
                ErrorCode::PhaseSequence,
                "response companion claim violates the shared contract",
            ));
        }
        Ok(CompanionSession {
            registry: self,
            index,
            expires_at_ms,
            transaction: Some(transaction),
        })
    }

    fn detach(&self, index: usize) -> Result<(), Error> {
        let detached = self.lock()?.entries[index].take();
        drop(detached);
        Ok(())
    }

    /// Expire pending entries at the supplied trusted monotonic time.
    /// Active sessions check their own deadline before and after each operation.
    ///
    /// # Errors
    /// Registry synchronization failed.
    pub fn expire(&self, now_ms: u64) -> Result<usize, Error> {
        let mut detached = Vec::new();
        {
            let mut state = self.lock()?;
            for (index, slot) in state.entries.iter_mut().enumerate() {
                if slot
                    .as_ref()
                    .is_some_and(|entry| !entry.claimed && entry.expires_at_ms <= now_ms)
                {
                    let entry = slot.as_mut().expect("expired entry");
                    entry.claimed = true;
                    detached.push((index, entry.transaction.take()));
                }
            }
        }
        let count = detached.len();
        for (index, transaction) in detached {
            if let Some(mut tx) = transaction {
                let _ = tx.timeout();
                drop(tx);
            }
            self.detach(index)?;
        }
        Ok(count)
    }

    /// Close admission; release pending entries once active owners quiesce.
    ///
    /// # Errors
    /// An active session still owns a reservation, or synchronization failed.
    pub fn shutdown(&self) -> Result<(), Error> {
        self.shutdown_pending(None)
    }

    /// Close admission and fail pending contexts with the controller's actual
    /// technical cause. Active observers must first relinquish their leases.
    /// Existing timeout, native-limit and HTTP-peer observations are retained.
    ///
    /// # Errors
    /// An unsupported controller cause, active observer or poisoned registry.
    /// Invalid causes leave admission and pending ownership untouched.
    pub fn shutdown_with_error(&self, cause: ErrorClass) -> Result<(), Error> {
        if !matches!(
            cause,
            ErrorClass::Connector
                | ErrorClass::Protocol
                | ErrorClass::EngineTimeout
                | ErrorClass::EngineUnavailable
                | ErrorClass::InvalidEngineResponse
        ) {
            return Err(registry_error(
                ErrorCode::InvalidConfig,
                "response companion shutdown requires a controller failure cause",
            ));
        }
        self.shutdown_pending(Some(cause))
    }

    fn shutdown_pending(&self, cause: Option<ErrorClass>) -> Result<(), Error> {
        let detached = {
            let mut state = self.lock()?;
            state.closing = true;
            if state.entries.iter().flatten().any(|entry| entry.claimed) {
                return Err(registry_error(
                    ErrorCode::RuntimeUnavailable,
                    "response observer must quiesce before companion shutdown",
                ));
            }
            state
                .entries
                .iter_mut()
                .enumerate()
                .filter_map(|(index, slot)| {
                    slot.as_mut().map(|entry| {
                        entry.claimed = true;
                        (index, entry.transaction.take())
                    })
                })
                .collect::<Vec<_>>()
        };
        for (index, mut transaction) in detached {
            if let (Some(tx), Some(cause)) = (transaction.as_mut(), cause) {
                let _ = tx.fail(cause);
            }
            drop(transaction);
            self.detach(index)?;
        }
        Ok(())
    }

    /// Read bounded admission counters without capability/payload data.
    ///
    /// # Errors
    /// Registry synchronization failed.
    pub fn stats(&self) -> Result<CompanionStats, Error> {
        let state = self.lock()?;
        Ok(CompanionStats {
            pending: state
                .entries
                .iter()
                .flatten()
                .filter(|entry| !entry.claimed)
                .count(),
            occupied: state.entries.iter().flatten().count(),
            pending_capacity: state.pending_limit,
            total_capacity: state.entries.len(),
            pending_limit_rejections: state.pending_rejections,
            total_limit_rejections: state.total_rejections,
        })
    }
}

/// Exclusive owner of a claimed native transaction. Drop releases its slot and
/// performs best-effort cancellation/cleanup; no transaction escapes the lease.
pub struct CompanionSession<'s, 'r, O: RuntimeOps> {
    registry: &'s CompanionRegistry<'r, O>,
    index: usize,
    expires_at_ms: u64,
    transaction: Option<RuntimeTransaction<'r, O>>,
}

impl<O: RuntimeOps> CompanionSession<'_, '_, O> {
    /// Copy bounded lifecycle/accounting metadata while the lease is active.
    /// The snapshot contains no native handle or body payload.
    ///
    /// # Errors
    /// The session is released or its deadline expired.
    pub fn snapshot(&mut self) -> Result<TransactionSnapshot, Error> {
        self.operate(
            "response companion TTL expired while reading metadata",
            |tx| Ok(tx.snapshot()),
        )
    }

    fn operate<T>(
        &mut self,
        message: &str,
        operation: impl FnOnce(&mut RuntimeTransaction<'_, O>) -> Result<T, Error>,
    ) -> Result<T, Error> {
        if self.transaction.is_none() {
            return Err(missing_error("response companion session is not active"));
        }
        if self.expires_at_ms <= (self.registry.now)() {
            self.dispose(true)?;
            return Err(registry_error(
                ErrorCode::CorrelationExpired,
                "response companion session expired",
            ));
        }
        let result = operation(self.transaction.as_mut().expect("active session"));
        if self.expires_at_ms <= (self.registry.now)() {
            self.dispose(true)?;
            if result.is_ok() {
                return Err(registry_error(ErrorCode::CorrelationExpired, message));
            }
        }
        result
    }

    /// Deliver companion P3 to the original live transaction.
    ///
    /// # Errors
    /// The session expired or P3 validation/processing failed.
    pub fn process_response_headers(
        &mut self,
        response: &Response<'_>,
        decision: &mut OwnedDecision,
    ) -> Result<(), Error> {
        self.operate(
            "response companion TTL expired during response headers",
            |tx| tx.response_headers_for_route(response, decision, true),
        )
    }

    /// Deliver one complete companion body chunk outside the registry lock.
    ///
    /// # Errors
    /// The session expired or P4 validation/processing failed.
    pub fn append_response_body_chunk(&mut self, data: &[u8]) -> Result<(), Error> {
        self.operate(
            "response companion TTL expired during response body",
            |tx| tx.append_response_for_route(data, true),
        )
    }

    /// Deliver P4 EOS, including zero-length bodies and body mode `none`.
    ///
    /// # Errors
    /// Expiry, invalid phase order or native/event failure.
    pub fn finish_response_body(&mut self, decision: &mut OwnedDecision) -> Result<(), Error> {
        self.operate(
            "response companion TTL expired at response end-of-stream",
            |tx| {
                let mut error = Error::new(ErrorCode::None);
                result(
                    tx.finish_response_for_route(decision, &mut error, true),
                    error,
                )
            },
        )
    }

    /// Record the host's monotonic commitment state.
    ///
    /// # Errors
    /// Expiry or invalid/out-of-order commitment.
    pub fn set_response_commit_state(
        &mut self,
        headers_sent: bool,
        body_started: bool,
    ) -> Result<(), Error> {
        self.operate(
            "response companion TTL expired at response commitment",
            |tx| tx.set_response_commit_state(headers_sent, body_started),
        )
    }

    /// Record one observed host outcome.
    ///
    /// # Errors
    /// Expiry or invalid host-action evidence.
    pub fn record_host_action(
        &mut self,
        decision: &Decision<'_>,
        action: HostAction<'_>,
    ) -> Result<(), Error> {
        self.operate(
            "response companion TTL expired while recording host action",
            |tx| tx.record_host_action(decision, action),
        )
    }

    /// Fail and release the owned transaction, retaining the original failure.
    ///
    /// # Errors
    /// Expiry, no failure class, invalid transition or event/cleanup failure.
    pub fn fail(&mut self, cause: ErrorClass) -> Result<(), Error> {
        if cause == ErrorClass::None {
            return Err(registry_error(
                ErrorCode::Internal,
                "response companion failure class is required",
            ));
        }
        let result = self.operate("response companion TTL expired during failure", |tx| {
            tx.fail(cause)
        });
        let cleanup = self.dispose(false);
        result.and(cleanup)
    }

    /// Cancel or acknowledge a terminal decision, then release ownership.
    ///
    /// # Errors
    /// Expiry, invalid cancellation or cleanup failure.
    pub fn cancel(&mut self, upstream_disconnect: bool) -> Result<(), Error> {
        let result = self.operate("response companion TTL expired during cancel", |tx| {
            if tx.contract().status == ContractStatus::Terminal {
                Ok(())
            } else {
                tx.cancel(upstream_disconnect)
            }
        });
        let cleanup = self.dispose(false);
        result.and(cleanup)
    }

    /// Finish/log and release the claimed reservation even when finish fails.
    ///
    /// # Errors
    /// Expiry, incomplete phases, native logging/event or cleanup failure.
    pub fn release(&mut self) -> Result<(), Error> {
        let result = self.operate("response companion TTL expired during release", |tx| {
            tx.finish()
        });
        let cleanup = self.dispose(false);
        result.and(cleanup)
    }

    fn dispose(&mut self, timed_out: bool) -> Result<(), Error> {
        if let Some(mut tx) = self.transaction.take() {
            if timed_out {
                let _ = tx.timeout();
            }
            let _ = tx.finish();
            tx.completion.response_companion_handed_off = false;
            drop(tx);
            // Keep the reservation until native cleanup is complete, including
            // concurrent admissions and reentrant observation from callbacks.
            self.registry.detach(self.index)
        } else {
            Ok(())
        }
    }
}

impl<O: RuntimeOps> Drop for CompanionSession<'_, '_, O> {
    fn drop(&mut self) {
        if let Some(tx) = self.transaction.as_mut() {
            if !tx.contract().is_terminal() && !tx.completion.finished {
                let _ = tx.cancel(false);
            }
        }
        let _ = self.dispose(false);
    }
}

fn registry_error(code: ErrorCode, message: &str) -> Error {
    runtime_error(code, message)
}
fn missing_error(message: &str) -> Error {
    registry_error(ErrorCode::CorrelationMissing, message)
}
fn closing_error() -> Error {
    registry_error(
        ErrorCode::RuntimeUnavailable,
        "response companion registry is shutting down",
    )
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::super::tests::{companion_runtime, pending, Scratch, TxOps};
    use super::*;
    use std::sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    };

    fn clock_registry<'r>() -> (CompanionRegistry<'r, TxOps>, Arc<AtomicU64>) {
        let clock = Arc::new(AtomicU64::new(clock_now_ms()));
        let source = clock.clone();
        (
            CompanionRegistry::with_clock(Box::new(move || source.load(Ordering::Relaxed))),
            clock,
        )
    }

    #[test]
    fn documented_admission_bounds_include_equal_limits_and_the_maximum() {
        let registry: CompanionRegistry<'_, TxOps> = CompanionRegistry::new();
        registry.configure(1, 1).unwrap();
        let stats = registry.stats().unwrap();
        assert_eq!((stats.pending_capacity, stats.total_capacity), (1, 1));
        registry.configure(1024, 1024).unwrap();
        let stats = registry.stats().unwrap();
        assert_eq!((stats.pending_capacity, stats.total_capacity), (1024, 1024));
        assert!(registry.configure(1025, 1025).is_err());
        assert_eq!(registry.stats().unwrap(), stats);
    }

    #[test]
    fn initial_preclaim_window_expires_at_its_deadline() {
        for ttl in [1, 5_000, 30_000] {
            let scratch = Scratch::new();
            let runtime = companion_runtime(&scratch);
            let (registry, clock) = clock_registry();
            let start = clock.load(Ordering::Relaxed);
            let handle = registry.handoff(pending(&runtime), ttl).unwrap();
            clock.store(start + ttl.min(5_000), Ordering::Relaxed);
            assert!(registry.confirm_preclaim(&handle).is_err());
            assert!(registry.claim_handle(&handle).is_err());
            assert_eq!(registry.stats().unwrap().occupied, 0);
        }
    }

    #[test]
    fn confirmation_extends_once_to_the_original_absolute_deadline() {
        for at_deadline in [false, true] {
            let scratch = Scratch::new();
            let runtime = companion_runtime(&scratch);
            let (registry, clock) = clock_registry();
            let start = clock.load(Ordering::Relaxed);
            let handle = registry.handoff(pending(&runtime), 30_000).unwrap();
            clock.store(start + 4_999, Ordering::Relaxed);
            registry.confirm_preclaim(&handle).unwrap();
            assert!(registry.confirm_preclaim(&handle).is_err());
            clock.store(
                start + if at_deadline { 30_000 } else { 29_999 },
                Ordering::Relaxed,
            );
            let claimed = registry.claim_handle(&handle);
            assert_eq!(claimed.is_ok(), !at_deadline);
            drop(claimed);
            assert_eq!(registry.stats().unwrap().occupied, 0);
        }
    }

    #[test]
    fn active_expiry_is_checked_before_an_operation() {
        let scratch = Scratch::new();
        let runtime = companion_runtime(&scratch);
        let (registry, clock) = clock_registry();
        let handle = registry.handoff(pending(&runtime), 30_000).unwrap();
        let mut session = registry.claim_handle(&handle).unwrap();
        clock.fetch_add(30_000, Ordering::Relaxed);
        let error = session
            .operate("expired during operation", |_| -> Result<(), Error> {
                panic!("expired session must not call engine")
            })
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::CorrelationExpired);
        assert_eq!(registry.stats().unwrap().occupied, 0);
    }

    #[test]
    fn expiry_during_an_operation_releases_the_lease() {
        let scratch = Scratch::new();
        let runtime = companion_runtime(&scratch);
        let (registry, clock) = clock_registry();
        let handle = registry.handoff(pending(&runtime), 30_000).unwrap();
        let mut session = registry.claim_handle(&handle).unwrap();
        let error = session
            .operate("expired during operation", |_| {
                clock.fetch_add(30_000, Ordering::Relaxed);
                Ok(())
            })
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::CorrelationExpired);
        assert_eq!(error.message.as_deref(), Some("expired during operation"));
        assert_eq!(registry.stats().unwrap().occupied, 0);
    }

    #[test]
    fn native_failure_is_preserved_if_the_deadline_also_expires() {
        let scratch = Scratch::new();
        let runtime = companion_runtime(&scratch);
        let (registry, clock) = clock_registry();
        let handle = registry.handoff(pending(&runtime), 30_000).unwrap();
        let mut session = registry.claim_handle(&handle).unwrap();
        let error = session
            .operate("expired during operation", |_| -> Result<(), Error> {
                clock.fetch_add(30_000, Ordering::Relaxed);
                Err(Error::with(
                    ErrorCode::ModsecurityFailure,
                    "native failure",
                    "test",
                ))
            })
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::ModsecurityFailure);
        assert_eq!(registry.stats().unwrap().occupied, 0);
    }

    #[test]
    fn incomplete_release_still_returns_total_capacity() {
        let scratch = Scratch::new();
        let runtime = companion_runtime(&scratch);
        let registry = CompanionRegistry::new();
        let handle = registry.handoff(pending(&runtime), 30_000).unwrap();
        let mut session = registry.claim_handle(&handle).unwrap();
        assert!(session.release().is_err());
        assert_eq!(registry.stats().unwrap().occupied, 0);
    }

    #[test]
    fn ttl_overflow_does_not_reserve_or_wrap_a_deadline() {
        let scratch = Scratch::new();
        let runtime = companion_runtime(&scratch);
        let (registry, _) = clock_registry();
        assert_eq!(
            registry
                .handoff(pending(&runtime), u64::MAX)
                .unwrap_err()
                .code,
            ErrorCode::InvalidConfig
        );
        assert_eq!(registry.stats().unwrap().occupied, 0);
    }
}
