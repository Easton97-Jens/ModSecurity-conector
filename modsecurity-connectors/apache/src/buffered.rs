// SPDX-License-Identifier: Apache-2.0
//! Opt-in response capture accounting; no host/native object is shared here.
//! Byte and bucket reservations belong to a transaction until its APR spool is
//! discarded or the request pool finishes, including an Event thread handoff.
#![forbid(unsafe_code)]
use modsecurity_core::decision_action::DecisionAction;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, OnceLock,
};

pub(crate) const CHILD_BYTES: usize = 64 * 1024 * 1024;
const CHILD_BUCKETS: usize = 16_384;
const CHILD_CAPTURES: usize = 256;
const MAX_RESPONSE_BUCKETS: usize = 4_096;
static CHILD_QUOTA: OnceLock<Arc<Quota>> = OnceLock::new();

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ResponseMode {
    #[default]
    Streaming,
    Buffered,
}
impl ResponseMode {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        match text {
            "streaming" => Some(Self::Streaming),
            "buffered" => Some(Self::Buffered),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    Collecting,
    Sealed,
    Complete,
    Replaying,
    Discarded,
    Failed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    Order,
    ResponseLimit,
    BucketLimit,
    ChildQuota,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Metadata {
    Flush,
    Other,
    Eos,
    Eor,
}

#[derive(Debug)]
struct Quota {
    bytes: AtomicUsize,
    buckets: AtomicUsize,
    captures: AtomicUsize,
    byte_limit: usize,
    bucket_limit: usize,
}
impl Quota {
    const fn new(byte_limit: usize, bucket_limit: usize) -> Self {
        Self {
            bytes: AtomicUsize::new(0),
            buckets: AtomicUsize::new(0),
            captures: AtomicUsize::new(0),
            byte_limit,
            bucket_limit,
        }
    }
}

fn reserve(counter: &AtomicUsize, amount: usize, limit: usize) -> Result<(), Failure> {
    let mut previous = counter.load(Ordering::Acquire);
    loop {
        let next = previous
            .checked_add(amount)
            .filter(|next| *next <= limit)
            .ok_or(Failure::ChildQuota)?;
        match counter.compare_exchange_weak(previous, next, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return Ok(()),
            Err(actual) => previous = actual,
        }
    }
}

#[derive(Debug)]
pub(crate) struct Capture {
    quota: Arc<Quota>,
    limit: usize,
    bytes: usize,
    buckets: usize,
    stage: Stage,
    slot_held: bool,
}
impl Capture {
    pub(crate) fn new(limit: usize) -> Result<Self, Failure> {
        Self::with_quota(
            limit,
            Arc::clone(
                CHILD_QUOTA.get_or_init(|| Arc::new(Quota::new(CHILD_BYTES, CHILD_BUCKETS))),
            ),
        )
    }
    fn with_quota(limit: usize, quota: Arc<Quota>) -> Result<Self, Failure> {
        if limit == 0 || limit > CHILD_BYTES {
            return Err(Failure::ResponseLimit);
        }
        reserve(&quota.captures, 1, CHILD_CAPTURES)?;
        Ok(Self {
            quota,
            limit,
            bytes: 0,
            buckets: 0,
            stage: Stage::Collecting,
            slot_held: true,
        })
    }
    pub(crate) const fn bytes(&self) -> usize {
        self.bytes
    }
    pub(crate) const fn stage(&self) -> Stage {
        self.stage
    }
    fn collecting(&self) -> Result<(), Failure> {
        if self.stage == Stage::Collecting {
            Ok(())
        } else {
            Err(Failure::Order)
        }
    }
    fn reserve_bucket(&mut self, bytes: usize) -> Result<(), Failure> {
        if self.buckets == MAX_RESPONSE_BUCKETS {
            return Err(Failure::BucketLimit);
        }
        reserve(&self.quota.bytes, bytes, self.quota.byte_limit)?;
        if let Err(error) = reserve(&self.quota.buckets, 1, self.quota.bucket_limit) {
            self.quota.bytes.fetch_sub(bytes, Ordering::AcqRel);
            return Err(error);
        }
        self.bytes += bytes;
        self.buckets += 1;
        Ok(())
    }
    pub(crate) fn reserve_data(&mut self, bytes: usize) -> Result<(), Failure> {
        self.collecting()?;
        self.bytes
            .checked_add(bytes)
            .filter(|next| *next <= self.limit)
            .ok_or(Failure::ResponseLimit)?;
        if bytes != 0 {
            self.reserve_bucket(bytes)?;
        }
        Ok(())
    }
    pub(crate) fn reserve_metadata(&mut self, metadata: Metadata) -> Result<(), Failure> {
        self.collecting()?;
        if metadata == Metadata::Eor {
            return Err(Failure::Order);
        }
        self.reserve_bucket(0)?;
        if metadata == Metadata::Eos {
            self.stage = Stage::Sealed;
        }
        Ok(())
    }
    pub(crate) fn finish_inspection(&mut self) -> Result<(), Failure> {
        if self.stage != Stage::Sealed {
            return Err(Failure::Order);
        }
        self.stage = Stage::Complete;
        Ok(())
    }
    pub(crate) fn start_replay(&mut self) -> Result<(), Failure> {
        if self.stage != Stage::Complete {
            return Err(Failure::Order);
        }
        self.stage = Stage::Replaying;
        Ok(())
    }
    pub(crate) fn fail(&mut self) {
        self.stage = Stage::Failed;
    }
    /// Call only after all retained APR buckets are destroyed and the spool
    /// descriptor is closed. Replay ownership is released by request cleanup.
    pub(crate) fn discard(&mut self) -> Result<(), Failure> {
        if matches!(self.stage, Stage::Replaying | Stage::Discarded) {
            return Err(Failure::Order);
        }
        self.release();
        self.stage = Stage::Discarded;
        Ok(())
    }
    fn release(&mut self) {
        if self.slot_held {
            self.quota.captures.fetch_sub(1, Ordering::AcqRel);
            self.slot_held = false;
        }
        self.quota.bytes.fetch_sub(self.bytes, Ordering::AcqRel);
        self.quota.buckets.fetch_sub(self.buckets, Ordering::AcqRel);
        self.bytes = 0;
        self.buckets = 0;
    }
}
impl Drop for Capture {
    fn drop(&mut self) {
        self.release();
    }
}

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rejection {
    Http(i32),
    TransportAbort,
}

/// DONE is successful policy interruption only for an actual transport action.
/// All other negative/nonterminal statuses retain the connector error path.
pub(crate) fn rejection_route(
    action: DecisionAction,
    status: i32,
    done_status: i32,
) -> Option<Rejection> {
    if status == done_status
        && matches!(
            action,
            DecisionAction::Drop | DecisionAction::AbortConnection | DecisionAction::StreamReset
        )
    {
        Some(Rejection::TransportAbort)
    } else if status >= 300 {
        Some(Rejection::Http(status))
    } else {
        None
    }
}

#[cfg(test)]
mod transport_rejection_tests {
    use super::*;
    use std::ffi::c_int;

    // Input vectors for the pure policy classifier. Production supplies the
    // actual DONE value from the selected Apache bindings.
    const DONE: c_int = -2;
    const DECLINED: c_int = -1;

    fn rejection_route(action: DecisionAction, status: c_int) -> Option<Rejection> {
        super::rejection_route(action, status, DONE)
    }
    use modsecurity_core::decision_action::DecisionAction;

    #[test]
    fn done_routes_each_real_transport_decision_to_abort() {
        for action in [
            DecisionAction::Drop,
            DecisionAction::AbortConnection,
            DecisionAction::StreamReset,
        ] {
            assert_eq!(
                rejection_route(action, DONE),
                Some(Rejection::TransportAbort)
            );
        }
    }

    #[test]
    fn done_does_not_make_another_terminal_action_a_success() {
        for action in [
            DecisionAction::Allow,
            DecisionAction::LogOnly,
            DecisionAction::Deny,
            DecisionAction::Redirect,
            DecisionAction::RateLimit,
            DecisionAction::Error,
            DecisionAction::Unsupported,
        ] {
            assert_eq!(rejection_route(action, DONE), None);
        }
    }

    #[test]
    fn other_negative_and_nonterminal_statuses_stay_errors() {
        for action in [
            DecisionAction::Drop,
            DecisionAction::AbortConnection,
            DecisionAction::StreamReset,
        ] {
            for status in [i32::MIN, -3, DECLINED, 0, 1, 200, 299] {
                assert_eq!(rejection_route(action, status), None);
            }
        }
    }

    #[test]
    fn http_replacements_keep_the_existing_status() {
        for (action, status) in [
            (DecisionAction::Deny, 403),
            (DecisionAction::Redirect, 302),
            (DecisionAction::RateLimit, 429),
            (DecisionAction::Error, 500),
            (DecisionAction::Unsupported, 501),
        ] {
            assert_eq!(
                rejection_route(action, status),
                Some(Rejection::Http(status))
            );
        }
    }
}
