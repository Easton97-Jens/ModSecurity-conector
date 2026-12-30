// SPDX-License-Identifier: Apache-2.0
//! Bounded control-plane admission for process-owned native engine workers.
//!
//! This module contains no native handle, payload, callback or process launcher.
//! A caller keeps each native transaction on its selected worker and accounts for
//! buffered bytes with owned reservations. These counters do not measure native
//! heap use or establish a running, fully qualified multicore engine pool.
//!
//! Failed generations cannot be reused until both their transaction reservations
//! and all separately held byte reservations have gone. Draining stops new
//! transactions while permitting existing healthy transactions to finish.

use std::{
    fmt,
    num::NonZeroUsize,
    str::FromStr,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

/// Maximum number of distinct process slots in one control plane.
pub const MAX_WORKERS: usize = 128;

/// Operator selection of native process count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkerCount {
    /// Detect available logical CPUs, bounded by transaction slots.
    Auto,
    /// Use exactly this many processes.
    Exact(NonZeroUsize),
}

impl FromStr for WorkerCount {
    type Err = AdmissionError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value == "auto" {
            return Ok(Self::Auto);
        }
        if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(AdmissionError::InvalidCount);
        }
        let count = value
            .parse::<usize>()
            .ok()
            .and_then(NonZeroUsize::new)
            .filter(|value| value.get() <= MAX_WORKERS)
            .ok_or(AdmissionError::InvalidCount)?;
        Ok(Self::Exact(count))
    }
}

impl WorkerCount {
    /// Resolve the selection against the host CPUs and total transaction limit.
    ///
    /// An unavailable CPU count conservatively resolves to one process.
    ///
    /// # Errors
    /// Rejects a zero transaction limit or an exact count exceeding its budget.
    pub fn resolve(self, active_limit: usize) -> Result<NonZeroUsize, AdmissionError> {
        self.resolve_with(std::thread::available_parallelism().ok(), active_limit)
    }

    fn resolve_with(
        self,
        available: Option<NonZeroUsize>,
        active_limit: usize,
    ) -> Result<NonZeroUsize, AdmissionError> {
        if active_limit == 0 {
            return Err(AdmissionError::InvalidLimits);
        }
        let selected = match self {
            Self::Auto => available
                .map_or(1, NonZeroUsize::get)
                .min(MAX_WORKERS)
                .min(active_limit),
            Self::Exact(value) if value.get() <= MAX_WORKERS && value.get() <= active_limit => {
                value.get()
            }
            Self::Exact(_) => return Err(AdmissionError::InvalidLimits),
        };
        NonZeroUsize::new(selected).ok_or(AdmissionError::InvalidLimits)
    }
}

/// Fixed global budgets partitioned without rounding their sum upwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkerLimits {
    workers: NonZeroUsize,
    active: NonZeroUsize,
    bytes: NonZeroUsize,
}

impl WorkerLimits {
    /// Construct budgets allowing at least one transaction and byte per worker.
    ///
    /// # Errors
    /// Rejects zero budgets, excessive workers or an underfunded worker count.
    pub fn new(workers: NonZeroUsize, active: usize, bytes: usize) -> Result<Self, AdmissionError> {
        if workers.get() > MAX_WORKERS || active < workers.get() || bytes < workers.get() {
            return Err(AdmissionError::InvalidLimits);
        }
        Ok(Self {
            workers,
            active: NonZeroUsize::new(active).ok_or(AdmissionError::InvalidLimits)?,
            bytes: NonZeroUsize::new(bytes).ok_or(AdmissionError::InvalidLimits)?,
        })
    }

    /// Number of independently owned process slots.
    #[must_use]
    pub const fn workers(self) -> NonZeroUsize {
        self.workers
    }

    /// This worker's conservative transaction and buffer-byte budgets.
    ///
    /// # Errors
    /// Rejects an index outside the configured worker range.
    pub fn share(self, worker: usize) -> Result<(usize, usize), AdmissionError> {
        if worker >= self.workers.get() {
            return Err(AdmissionError::InvalidWorker);
        }
        let split =
            |total: usize| total / self.workers + usize::from(worker < total % self.workers);
        Ok((split(self.active.get()), split(self.bytes.get())))
    }
}

/// Payload-free admission and lifecycle errors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdmissionError {
    /// The count is neither auto nor a positive bounded integer.
    InvalidCount,
    /// Budgets cannot fund the configured workers.
    InvalidLimits,
    /// A worker index is out of range.
    InvalidWorker,
    /// New transactions or worker generations are forbidden during drain.
    Draining,
    /// No worker is currently ready.
    NoReadyWorker,
    /// All ready workers have reached their transaction budgets.
    Capacity,
    /// The selected worker's explicit buffer-byte budget is exhausted.
    Bytes,
    /// A failed or outdated worker cannot accept further work.
    WorkerUnavailable,
    /// The old generation still owns a transaction or byte reservation.
    Busy,
    /// A ready worker must be retired before starting another generation.
    AlreadyReady,
    /// The generation counter cannot advance.
    GenerationExhausted,
}

impl fmt::Display for AdmissionError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "native worker admission: {self:?}")
    }
}

impl std::error::Error for AdmissionError {}

#[derive(Debug)]
struct Slot {
    generation: u64,
    ready: bool,
    active: usize,
    bytes: usize,
    active_limit: usize,
    byte_limit: usize,
}

#[derive(Debug)]
struct State {
    slots: Vec<Slot>,
    cursor: usize,
    draining: bool,
}

#[derive(Debug)]
struct Shared {
    state: Mutex<State>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        // Only checked scalar operations run under this metadata lock.
        // No user callback, native operation or payload allocation occurs here.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Shared admission metadata; no worker is ready until explicitly acknowledged.
#[derive(Clone, Debug)]
pub struct WorkerAdmission {
    shared: Arc<Shared>,
}

/// Scalar observation of live reservations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdmissionSnapshot {
    /// Transactions still owning an admission reservation.
    pub active: usize,
    /// Explicit buffer bytes whose separate reservations are still held.
    pub reserved_bytes: usize,
    /// Ready workers, including workers currently at capacity.
    pub ready_workers: usize,
    /// Whether admission is permanently draining.
    pub draining: bool,
}

impl WorkerAdmission {
    /// Create a not-yet-ready control plane.
    #[must_use]
    pub fn new(limits: WorkerLimits) -> Self {
        let slots = (0..limits.workers.get())
            .map(|index| {
                let (active_limit, byte_limit) =
                    limits.share(index).expect("validated worker index");
                Slot {
                    generation: 0,
                    ready: false,
                    active: 0,
                    bytes: 0,
                    active_limit,
                    byte_limit,
                }
            })
            .collect();
        Self {
            shared: Arc::new(Shared {
                state: Mutex::new(State {
                    slots,
                    cursor: 0,
                    draining: false,
                }),
            }),
        }
    }

    /// Acknowledge a ready process as a new generation of its empty slot.
    ///
    /// The caller verifies the actual process, endpoint and native readiness.
    /// This function records that decision; it does not supply that evidence.
    ///
    /// # Errors
    /// Rejects an invalid, busy, already-ready, draining or exhausted generation.
    pub fn mark_ready(&self, worker: usize) -> Result<u64, AdmissionError> {
        let mut state = self.shared.lock();
        if state.draining {
            return Err(AdmissionError::Draining);
        }
        let slot = state
            .slots
            .get_mut(worker)
            .ok_or(AdmissionError::InvalidWorker)?;
        if slot.ready {
            return Err(AdmissionError::AlreadyReady);
        }
        if slot.active != 0 || slot.bytes != 0 {
            return Err(AdmissionError::Busy);
        }
        let generation = slot
            .generation
            .checked_add(1)
            .ok_or(AdmissionError::GenerationExhausted)?;
        slot.generation = generation;
        slot.ready = true;
        Ok(generation)
    }

    /// Stop new admission to a failed worker without dropping its live owners.
    ///
    /// # Errors
    /// Rejects an invalid worker index.
    pub fn mark_failed(&self, worker: usize) -> Result<(), AdmissionError> {
        let mut state = self.shared.lock();
        state
            .slots
            .get_mut(worker)
            .ok_or(AdmissionError::InvalidWorker)?
            .ready = false;
        Ok(())
    }

    /// Stop new transactions and generations while existing healthy work drains.
    pub fn drain(&self) {
        self.shared.lock().draining = true;
    }

    /// Reserve one sticky worker generation without waiting or allocating payloads.
    ///
    /// Selection favours the least occupied ready slot and rotates equal loads.
    ///
    /// # Errors
    /// Returns draining, unavailable or capacity refusal without an Allow result.
    pub fn try_acquire(&self) -> Result<WorkerLease, AdmissionError> {
        let mut state = self.shared.lock();
        if state.draining {
            return Err(AdmissionError::Draining);
        }
        let size = state.slots.len();
        let mut selected = None;
        let mut saw_ready = false;
        for offset in 0..size {
            let index = (state.cursor + offset) % size;
            let slot = &state.slots[index];
            saw_ready |= slot.ready;
            if slot.ready
                && slot.active < slot.active_limit
                && selected.is_none_or(|old: usize| slot.active < state.slots[old].active)
            {
                selected = Some(index);
            }
        }
        let index = selected.ok_or(if saw_ready {
            AdmissionError::Capacity
        } else {
            AdmissionError::NoReadyWorker
        })?;
        let slot = &mut state.slots[index];
        slot.active += 1; // Strictly below its validated finite limit.
        let generation = slot.generation;
        state.cursor = (index + 1) % size;
        Ok(WorkerLease {
            shared: Arc::clone(&self.shared),
            worker: index,
            generation,
        })
    }

    /// Observe metadata without claiming native completion or heap measurement.
    #[must_use]
    pub fn snapshot(&self) -> AdmissionSnapshot {
        let state = self.shared.lock();
        AdmissionSnapshot {
            active: state.slots.iter().map(|slot| slot.active).sum(),
            reserved_bytes: state.slots.iter().map(|slot| slot.bytes).sum(),
            ready_workers: state.slots.iter().filter(|slot| slot.ready).count(),
            draining: state.draining,
        }
    }
}

/// One non-cloneable frontend transaction's sticky worker-generation reservation.
///
/// The caller separately keeps its native session alive through actual cleanup.
/// Dropping this metadata lease is not proof of native P5 or worker completion.
#[derive(Debug)]
pub struct WorkerLease {
    shared: Arc<Shared>,
    worker: usize,
    generation: u64,
}

impl WorkerLease {
    /// Selected worker slot for this transaction's entire lifetime.
    #[must_use]
    pub const fn worker_index(&self) -> usize {
        self.worker
    }

    /// Process generation selected at admission.
    #[must_use]
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    /// Reserve explicit buffered bytes on the same worker generation.
    ///
    /// Reservations may outlive this transaction metadata lease. They continue
    /// to count against the budget and prevent early slot-generation reuse.
    ///
    /// # Errors
    /// Refuses a failed generation, zero bytes or a limit/overflow violation.
    pub fn try_reserve_bytes(&self, bytes: usize) -> Result<WorkerBytes, AdmissionError> {
        if bytes == 0 {
            return Err(AdmissionError::InvalidLimits);
        }
        let mut state = self.shared.lock();
        let slot = &mut state.slots[self.worker];
        if !slot.ready || slot.generation != self.generation {
            return Err(AdmissionError::WorkerUnavailable);
        }
        let next = slot
            .bytes
            .checked_add(bytes)
            .filter(|next| *next <= slot.byte_limit)
            .ok_or(AdmissionError::Bytes)?;
        slot.bytes = next;
        Ok(WorkerBytes {
            shared: Arc::clone(&self.shared),
            worker: self.worker,
            generation: self.generation,
            bytes,
        })
    }
}

impl Drop for WorkerLease {
    fn drop(&mut self) {
        let mut state = self.shared.lock();
        let slot = &mut state.slots[self.worker];
        if slot.generation == self.generation {
            // The non-cloneable lease is created only after incrementing.
            slot.active -= 1;
        }
    }
}

/// Owned accounting for caller-managed buffered bytes; contains no payload.
#[derive(Debug)]
pub struct WorkerBytes {
    shared: Arc<Shared>,
    worker: usize,
    generation: u64,
    bytes: usize,
}

impl Drop for WorkerBytes {
    fn drop(&mut self) {
        let mut state = self.shared.lock();
        let slot = &mut state.slots[self.worker];
        if slot.generation == self.generation {
            slot.bytes -= self.bytes;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::mpsc, thread, time::Duration};

    fn limits(workers: usize, active: usize, bytes: usize) -> WorkerLimits {
        WorkerLimits::new(NonZeroUsize::new(workers).unwrap(), active, bytes).unwrap()
    }
    fn ready(workers: usize, active: usize, bytes: usize) -> WorkerAdmission {
        let admission = WorkerAdmission::new(limits(workers, active, bytes));
        for index in 0..workers {
            assert_eq!(admission.mark_ready(index), Ok(1));
        }
        admission
    }

    #[test]
    fn exact_and_auto_counts_preserve_finite_budget_and_unknown_cpu_fallback() {
        for input in ["", "0", "129", "-1", "+1", " 2", "2 ", "AUTO", "1.5"] {
            assert!(input.parse::<WorkerCount>().is_err(), "{input}");
        }
        assert_eq!(
            "2".parse::<WorkerCount>().unwrap().resolve_with(None, 1),
            Err(AdmissionError::InvalidLimits)
        );
        assert_eq!(WorkerCount::Auto.resolve_with(None, 8).unwrap().get(), 1);
        assert_eq!(
            WorkerCount::Auto
                .resolve_with(NonZeroUsize::new(256), 3)
                .unwrap()
                .get(),
            3
        );
        assert_eq!(
            WorkerCount::Auto.resolve_with(None, 0),
            Err(AdmissionError::InvalidLimits)
        );
    }

    #[test]
    fn uneven_shares_never_round_total_admission_or_bytes_up() {
        let value = limits(3, 8, 11);
        let shares: Vec<_> = (0..3).map(|i| value.share(i).unwrap()).collect();
        assert_eq!(shares, [(3, 4), (3, 4), (2, 3)]);
        assert_eq!(shares.iter().map(|x| x.0).sum::<usize>(), 8);
        assert_eq!(shares.iter().map(|x| x.1).sum::<usize>(), 11);
        assert_eq!(value.share(3), Err(AdmissionError::InvalidWorker));
        assert!(WorkerLimits::new(NonZeroUsize::new(2).unwrap(), 1, 2).is_err());
        assert!(WorkerLimits::new(NonZeroUsize::new(2).unwrap(), 2, 1).is_err());
    }

    #[test]
    fn readiness_capacity_and_rotating_sticky_selection_are_closed() {
        let admission = WorkerAdmission::new(limits(2, 4, 8));
        assert_eq!(
            admission.try_acquire().unwrap_err(),
            AdmissionError::NoReadyWorker
        );
        assert_eq!(admission.mark_ready(2), Err(AdmissionError::InvalidWorker));
        assert_eq!(admission.mark_ready(0), Ok(1));
        assert_eq!(admission.mark_ready(0), Err(AdmissionError::AlreadyReady));
        assert_eq!(admission.mark_ready(1), Ok(1));
        let leases: Vec<_> = (0..4).map(|_| admission.try_acquire().unwrap()).collect();
        assert_eq!(
            leases
                .iter()
                .map(WorkerLease::worker_index)
                .collect::<Vec<_>>(),
            [0, 1, 0, 1]
        );
        assert!(leases.iter().all(|lease| lease.generation() == 1));
        assert_eq!(
            admission.try_acquire().unwrap_err(),
            AdmissionError::Capacity
        );
        drop(leases);
        assert_eq!(admission.snapshot().active, 0);
    }

    #[test]
    fn held_bytes_prevent_failed_generation_reuse_after_transaction_drop() {
        let admission = ready(1, 1, 16);
        let lease = admission.try_acquire().unwrap();
        let bytes = lease.try_reserve_bytes(16).unwrap();
        admission.mark_failed(0).unwrap();
        assert_eq!(admission.mark_ready(0), Err(AdmissionError::Busy));
        assert_eq!(
            lease.try_reserve_bytes(1).unwrap_err(),
            AdmissionError::WorkerUnavailable
        );
        drop(lease);
        assert_eq!(admission.snapshot().active, 0);
        assert_eq!(admission.snapshot().reserved_bytes, 16);
        assert_eq!(admission.mark_ready(0), Err(AdmissionError::Busy));
        drop(bytes);
        assert_eq!(admission.mark_ready(0), Ok(2));
        let next = admission.try_acquire().unwrap();
        assert_eq!(next.generation(), 2);
    }

    #[test]
    fn drain_refuses_new_work_but_existing_healthy_leases_can_finish() {
        let admission = ready(1, 2, 4);
        let lease = admission.try_acquire().unwrap();
        admission.drain();
        assert_eq!(
            admission.try_acquire().unwrap_err(),
            AdmissionError::Draining
        );
        assert_eq!(admission.mark_ready(0), Err(AdmissionError::Draining));
        let bytes = lease.try_reserve_bytes(4).unwrap();
        assert_eq!(admission.snapshot().active, 1);
        drop(lease);
        drop(bytes);
        assert_eq!(
            admission.snapshot(),
            AdmissionSnapshot {
                active: 0,
                reserved_bytes: 0,
                ready_workers: 1,
                draining: true
            }
        );
    }

    #[test]
    fn byte_overflow_or_zero_cannot_change_existing_reservations() {
        let admission = ready(1, 1, usize::MAX);
        let lease = admission.try_acquire().unwrap();
        assert_eq!(
            lease.try_reserve_bytes(0).unwrap_err(),
            AdmissionError::InvalidLimits
        );
        let bytes = lease.try_reserve_bytes(usize::MAX).unwrap();
        assert_eq!(
            lease.try_reserve_bytes(1).unwrap_err(),
            AdmissionError::Bytes
        );
        assert_eq!(admission.snapshot().reserved_bytes, usize::MAX);
        drop(bytes);
        assert_eq!(admission.snapshot().reserved_bytes, 0);
    }

    #[test]
    fn failed_slots_never_receive_new_work_or_steal_another_slots_quota() {
        let admission = ready(2, 4, 8);
        admission.mark_failed(0).unwrap();
        let first = admission.try_acquire().unwrap();
        let second = admission.try_acquire().unwrap();
        assert_eq!((first.worker_index(), second.worker_index()), (1, 1));
        assert_eq!(
            admission.try_acquire().unwrap_err(),
            AdmissionError::Capacity
        );
        let bytes = first.try_reserve_bytes(4).unwrap();
        assert_eq!(
            second.try_reserve_bytes(1).unwrap_err(),
            AdmissionError::Bytes
        );
        drop((first, second, bytes));
        assert_eq!(admission.snapshot().reserved_bytes, 0);
    }

    #[test]
    fn concurrent_reservations_saturate_and_release_both_global_budgets() {
        let admission = ready(2, 8, 8192);
        let (entered, observed) = mpsc::sync_channel(8);
        let mut releases = Vec::new();
        let workers: Vec<_> = (0..8)
            .map(|_| {
                let admission = admission.clone();
                let entered = entered.clone();
                let (release, proceed) = mpsc::sync_channel(1);
                releases.push(release);
                thread::spawn(move || {
                    let lease = admission.try_acquire().unwrap();
                    let bytes = lease.try_reserve_bytes(1024).unwrap();
                    entered.send(()).unwrap();
                    // A failed assertion in another thread cannot hang this test.
                    proceed.recv_timeout(Duration::from_secs(5)).unwrap();
                    drop((lease, bytes));
                })
            })
            .collect();
        drop(entered);
        for _ in 0..8 {
            observed.recv_timeout(Duration::from_secs(5)).unwrap();
        }
        assert_eq!(
            admission.snapshot(),
            AdmissionSnapshot {
                active: 8,
                reserved_bytes: 8192,
                ready_workers: 2,
                draining: false
            }
        );
        assert_eq!(
            admission.try_acquire().unwrap_err(),
            AdmissionError::Capacity
        );
        for release in releases {
            release.send(()).unwrap();
        }
        for worker in workers {
            worker.join().unwrap();
        }
        assert_eq!(admission.snapshot().active, 0);
        assert_eq!(admission.snapshot().reserved_bytes, 0);
    }
}
