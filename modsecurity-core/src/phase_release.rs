// SPDX-License-Identifier: Apache-2.0
//! Optional ordered allow gate from `common/include/msconnector/phase_release.h`.
//!
//! A transaction advances through final, non-disruptive P1, P2, and P3 verdicts
//! in order. Even an empty body needs its final P2 verdict. The host owns body
//! buffering, limits, timeouts, framing, transport, and transaction lifetime.
//! This gate receives phase verdicts, never body bytes. P4 uses the host's
//! late-action policy and is not a valid input to this gate.
//!
//! Safe references replace C's nullable gate pointers. The private fields and
//! existing [`Phase`] enum prevent external construction of raw C states. This
//! module exposes ordinary Rust types and methods, with no C layout or ABI.

use crate::phase::Phase;

/// Outcome of checking an ordered response-release boundary.
///
/// Numeric values preserve the reference result codes without a C ABI promise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseStatus {
    /// A stopped/invalid gate or unsupported boundary cannot release output.
    Stop = -1,
    /// The required final allow verdicts have not all arrived yet.
    Wait = 0,
    /// Every required final verdict through this boundary was allowed.
    Ready = 1,
}

/// Per-transaction progress through the optional P1/P2/P3 release gate.
///
/// Invalid records and explicit interruption latch a terminal stopped state.
/// Construct a fresh value to begin another transaction, as with the reference
/// initializer. The state does not create its own buffering or host policy.
#[derive(Debug, PartialEq, Eq)]
pub struct PhaseRelease {
    next_phase: Phase,
    stopped: bool,
}

impl Default for PhaseRelease {
    fn default() -> Self {
        Self::new()
    }
}

impl PhaseRelease {
    /// Start waiting for the final request-header (P1) allow verdict.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            next_phase: Phase::RequestHeaders,
            stopped: false,
        }
    }

    /// Stop this transaction's gate permanently; repeated stops are harmless.
    pub fn stop(&mut self) {
        self.stopped = true;
    }

    /// Record exactly one final, non-disruptive allow at the expected phase.
    ///
    /// As in the reference contract, only `final_allow == 1` is an allow.
    /// Non-final, disruptive, failed, incomplete, or limited results must not
    /// be represented as `1`. Every other value and any duplicate, out-of-order,
    /// or P4 record stops the gate. Returns `true` only when progress advanced.
    #[must_use]
    pub fn record(&mut self, phase: Phase, final_allow: i32) -> bool {
        if self.stopped {
            return false;
        }
        if final_allow != 1 || phase != self.next_phase {
            self.stop();
            return false;
        }
        self.next_phase = match phase {
            Phase::RequestHeaders => Phase::RequestBody,
            Phase::RequestBody => Phase::ResponseHeaders,
            Phase::ResponseHeaders => Phase::ResponseBody,
            _ => {
                self.stop();
                return false;
            }
        };
        true
    }

    /// Check readiness through P2 or P3 without changing the gate.
    ///
    /// Every other boundary returns [`ReleaseStatus::Stop`] without latching
    /// a stop. A query therefore cannot turn a waiting/ready transaction into
    /// an interrupted transaction. No P4 verdict is needed for either boundary.
    #[must_use]
    pub fn check(&self, through: Phase) -> ReleaseStatus {
        if self.stopped {
            return ReleaseStatus::Stop;
        }
        match (self.next_phase, through) {
            (
                Phase::RequestHeaders | Phase::RequestBody,
                Phase::RequestBody | Phase::ResponseHeaders,
            ) => ReleaseStatus::Wait,
            (Phase::ResponseHeaders, Phase::RequestBody) => ReleaseStatus::Ready,
            (Phase::ResponseHeaders, Phase::ResponseHeaders) => ReleaseStatus::Wait,
            (Phase::ResponseBody, Phase::RequestBody | Phase::ResponseHeaders) => {
                ReleaseStatus::Ready
            }
            _ => ReleaseStatus::Stop,
        }
    }
}

#[cfg(test)]
mod tests;
