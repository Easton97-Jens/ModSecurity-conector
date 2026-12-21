// SPDX-License-Identifier: Apache-2.0
//! Port of `common/include/msconnector/transaction_state.h` and the legacy
//! phase-flag functions that C defines in `common/src/transaction_state.c`.
//!
//! [`State`] keeps the compatibility flags of every lifecycle phase next to
//! the canonical P1–P4 [`Contract`]. The business phases (P1–P4) go through
//! the contract; the native lifecycle phases (connection, URI, logging) only
//! set their flag. Every contract call passes `now_ms = 0`, so the contract
//! takes its fallback clock ([`crate::transaction_contract::clock_now_ms`]),
//! as in C.
//!
//! Mapping decisions:
//! - C borrows `transaction_id` "for ABI compatibility" and never reads it
//!   again; [`State`] keeps an owned copy, so it needs no lifetime.
//! - The 0/1 `int` flags and results become `bool`. C's `default` branches
//!   for a phase value outside the enum are not reachable ([`Phase`] is
//!   closed), so setting a flag always succeeds.
//! - A C `NULL` state has no counterpart (it fails every call in C);
//!   [`State::default`] is the zeroed, not initialized state.

use crate::phase::Phase;
use crate::transaction_contract::{phase_mask, Contract, Mode, Transition};

/// `msconnector_transaction_state`: compatibility phase flags plus the
/// canonical contract.
///
/// [`Default`] is the zeroed C record, which is not initialized: every call
/// fails until [`State::init`] admits it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    /// The legacy transaction id as given to [`State::init`] (`None` when
    /// the contract took the default id).
    pub transaction_id: Option<String>,
    /// Admitted by [`State::init`]; distinct from the phase flags.
    pub initialized: bool,
    /// Connection phase processed.
    pub connection_processed: bool,
    /// URI phase processed.
    pub uri_processed: bool,
    /// Request headers (P1) processed.
    pub request_headers_processed: bool,
    /// Request body (P2) processed.
    pub request_body_processed: bool,
    /// Response headers (P3) processed.
    pub response_headers_processed: bool,
    /// Response body (P4) processed.
    pub response_body_processed: bool,
    /// Logging phase processed.
    pub logging_processed: bool,
    /// The response headers are committed to the client.
    pub response_headers_committed: bool,
    /// The response body has started.
    pub response_body_started: bool,
    /// The response body was truncated.
    pub response_body_truncated: bool,
    /// The canonical P1–P4 contract.
    pub contract: Contract,
}

/// The id the contract takes when [`State::init`] gets none.
const DEFAULT_TRANSACTION_ID: &str = "common-transaction";

/// A native lifecycle phase (connection, URI, logging), which has no
/// contract counterpart.
const fn is_lifecycle_phase(phase: Phase) -> bool {
    phase_mask(phase) == 0
}

impl State {
    /// `transaction_state_is_initialized`: admitted and the contract is
    /// still initialized.
    fn is_initialized(&self) -> bool {
        self.initialized && self.contract.is_initialized()
    }

    /// `set_phase_flag`.
    fn set_phase_flag(&mut self, phase: Phase) -> bool {
        let flag = match phase {
            Phase::Connection => &mut self.connection_processed,
            Phase::Uri => &mut self.uri_processed,
            Phase::RequestHeaders => &mut self.request_headers_processed,
            Phase::RequestBody => &mut self.request_body_processed,
            Phase::ResponseHeaders => &mut self.response_headers_processed,
            Phase::ResponseBody => &mut self.response_body_processed,
            Phase::Logging => &mut self.logging_processed,
        };
        *flag = true;
        true
    }

    /// `msconnector_transaction_state_init`: reset the state and admit its
    /// contract (no profile, connector `"common"`, host `"engine"`, safe
    /// mode, fallback clock) with `transaction_id`, or
    /// `"common-transaction"` for `None`.
    ///
    /// Returns `false` and leaves the state reset (not initialized) when
    /// the contract rejects the id.
    pub fn init(&mut self, transaction_id: Option<&str>) -> bool {
        *self = Self::default();
        if self.contract.init(
            None,
            Some(transaction_id.unwrap_or(DEFAULT_TRANSACTION_ID)),
            Some("common"),
            Some("engine"),
            Mode::Safe,
            0,
        ) != Transition::Ok
        {
            *self = Self::default();
            return false;
        }
        self.transaction_id = transaction_id.map(str::to_owned);
        self.initialized = true;
        true
    }

    /// `msconnector_transaction_state_begin_phase`: a lifecycle phase may
    /// begin while its flag is not set; a business phase must begin in the
    /// contract.
    pub fn begin_phase(&mut self, phase: Phase) -> bool {
        if !self.is_initialized() {
            return false;
        }
        if is_lifecycle_phase(phase) {
            return !self.phase_processed(phase);
        }
        self.contract.begin_phase(phase, 0) == Transition::Ok
    }

    /// `msconnector_transaction_state_complete_phase`: set the flag of a
    /// lifecycle phase; complete a business phase in the contract first.
    pub fn complete_phase(&mut self, phase: Phase) -> bool {
        if !self.is_initialized() {
            return false;
        }
        if is_lifecycle_phase(phase) {
            return self.set_phase_flag(phase);
        }
        if self.contract.complete_phase(phase, 0) != Transition::Ok {
            return false;
        }
        self.set_phase_flag(phase)
    }

    /// `msconnector_transaction_state_note_phase`: set the flag after an
    /// externally owned contract completed the phase.
    pub fn note_phase(&mut self, phase: Phase) -> bool {
        self.is_initialized() && self.set_phase_flag(phase)
    }

    /// `msconnector_transaction_state_mark_phase`: logging finishes the
    /// contract, a lifecycle phase only sets its flag, a business phase
    /// begins (unless it is active) and completes.
    pub fn mark_phase(&mut self, phase: Phase) -> bool {
        if !self.is_initialized() {
            return false;
        }
        if phase == Phase::Logging {
            if self.contract.finish(0) != Transition::Ok {
                return false;
            }
            return self.set_phase_flag(phase);
        }
        if is_lifecycle_phase(phase) {
            return self.set_phase_flag(phase);
        }
        if self.contract.active_phase != Some(phase) && !self.begin_phase(phase) {
            return false;
        }
        self.complete_phase(phase)
    }

    /// `msconnector_transaction_state_phase_processed`: the phase flag of
    /// an initialized state.
    #[must_use]
    pub fn phase_processed(&self, phase: Phase) -> bool {
        if !self.is_initialized() {
            return false;
        }
        match phase {
            Phase::Connection => self.connection_processed,
            Phase::Uri => self.uri_processed,
            Phase::RequestHeaders => self.request_headers_processed,
            Phase::RequestBody => self.request_body_processed,
            Phase::ResponseHeaders => self.response_headers_processed,
            Phase::ResponseBody => self.response_body_processed,
            Phase::Logging => self.logging_processed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transaction_contract::{ContractStatus, ErrorClass};

    const PHASES: [Phase; 7] = [
        Phase::Connection,
        Phase::Uri,
        Phase::RequestHeaders,
        Phase::RequestBody,
        Phase::ResponseHeaders,
        Phase::ResponseBody,
        Phase::Logging,
    ];

    fn admitted(transaction_id: Option<&str>) -> State {
        let mut state = State::default();
        assert!(state.init(transaction_id));
        state
    }

    #[test]
    fn init_admits_the_contract() {
        let state = admitted(Some("tx-42"));
        assert!(state.initialized);
        assert_eq!(state.transaction_id.as_deref(), Some("tx-42"));
        assert_eq!(state.contract.transaction_id, "tx-42");
        assert_eq!(state.contract.connector_id, "common");
        assert_eq!(state.contract.host_id, "engine");
        assert_eq!(state.contract.mode, Mode::Safe);
        assert_eq!(state.contract.profile_id, 0);
        assert_ne!(state.contract.created_at_ms, 0);
        for phase in PHASES {
            assert!(!state.phase_processed(phase), "{phase:?}");
        }

        let state = admitted(None);
        assert_eq!(state.transaction_id, None);
        assert_eq!(state.contract.transaction_id, DEFAULT_TRANSACTION_ID);
    }

    #[test]
    fn init_rejects_bad_ids_and_resets() {
        for bad in ["", " tx", "tx\u{7f}", "a\0b", "tx\u{e4}"] {
            let mut state = admitted(Some("old"));
            assert!(state.note_phase(Phase::Connection));
            assert!(!state.init(Some(bad)), "{bad:?}");
            assert_eq!(state, State::default(), "{bad:?}");
        }
        let too_long = "a".repeat(129);
        let mut state = State::default();
        assert!(!state.init(Some(&too_long)));
        assert_eq!(state, State::default());
    }

    #[test]
    fn calls_on_an_uninitialized_state_fail() {
        let mut state = State::default();
        for phase in PHASES {
            assert!(!state.begin_phase(phase), "{phase:?}");
            assert!(!state.complete_phase(phase), "{phase:?}");
            assert!(!state.note_phase(phase), "{phase:?}");
            assert!(!state.mark_phase(phase), "{phase:?}");
            assert!(!state.phase_processed(phase), "{phase:?}");
        }
        assert_eq!(state, State::default());

        // A contract that lost its admission fails the state as well.
        let mut state = admitted(Some("tx"));
        state.contract.created_at_ms = 0;
        assert!(!state.note_phase(Phase::Uri));
        assert!(!state.begin_phase(Phase::Connection));
    }

    #[test]
    fn full_lifecycle_through_begin_and_complete() {
        let mut state = admitted(Some("tx-life"));
        for phase in PHASES {
            assert!(state.begin_phase(phase), "{phase:?}");
            assert!(state.complete_phase(phase), "{phase:?}");
            assert!(state.phase_processed(phase), "{phase:?}");
        }
        assert_eq!(state.contract.completed_phase_mask, 0b1111);
        // Without a profile, P4 completes the contract; logging only sets
        // its flag.
        assert_eq!(state.contract.status, ContractStatus::Completed);
    }

    #[test]
    fn lifecycle_phases_begin_only_once() {
        let mut state = admitted(Some("tx-flags"));
        assert!(state.begin_phase(Phase::Connection));
        assert!(state.begin_phase(Phase::Connection));
        assert!(state.complete_phase(Phase::Connection));
        assert!(!state.begin_phase(Phase::Connection));
        // Completing again only sets the flag again.
        assert!(state.complete_phase(Phase::Connection));
        assert!(state.note_phase(Phase::Uri));
        assert!(!state.begin_phase(Phase::Uri));
    }

    #[test]
    fn business_phases_follow_the_contract() {
        let mut state = admitted(Some("tx-order"));
        assert!(!state.begin_phase(Phase::RequestBody));
        assert!(!state.complete_phase(Phase::RequestHeaders));
        assert!(!state.phase_processed(Phase::RequestHeaders));
        assert!(state.begin_phase(Phase::RequestHeaders));
        assert!(!state.begin_phase(Phase::RequestHeaders));
        assert!(state.complete_phase(Phase::RequestHeaders));
        assert!(!state.complete_phase(Phase::RequestHeaders));
        assert!(state.phase_processed(Phase::RequestHeaders));
    }

    #[test]
    fn note_phase_sets_only_the_flag() {
        let mut state = admitted(Some("tx-note"));
        assert!(state.note_phase(Phase::ResponseBody));
        assert!(state.phase_processed(Phase::ResponseBody));
        assert_eq!(state.contract.completed_phase_mask, 0);
        assert_eq!(state.contract.active_phase, None);
    }

    #[test]
    fn mark_phase_begins_resumes_and_finishes() {
        let mut state = admitted(Some("tx-mark"));
        assert!(state.mark_phase(Phase::Connection));
        assert!(state.mark_phase(Phase::RequestHeaders));
        // An active phase is resumed, not begun twice.
        assert!(state.begin_phase(Phase::RequestBody));
        assert!(state.mark_phase(Phase::RequestBody));
        assert!(state.mark_phase(Phase::ResponseHeaders));
        assert!(state.mark_phase(Phase::ResponseBody));
        assert_eq!(state.contract.status, ContractStatus::Completed);
        assert!(state.mark_phase(Phase::Logging));
        assert!(state.phase_processed(Phase::Logging));
        assert_eq!(state.contract.status, ContractStatus::Completed);
        // A completed contract rejects every further business phase.
        assert!(!state.mark_phase(Phase::RequestHeaders));
        // Lifecycle flags still work.
        assert!(state.mark_phase(Phase::Uri));
    }

    #[test]
    fn early_logging_terminates_the_contract() {
        let mut state = admitted(Some("tx-early"));
        assert!(state.mark_phase(Phase::RequestHeaders));
        assert!(!state.mark_phase(Phase::Logging));
        assert!(!state.phase_processed(Phase::Logging));
        assert_eq!(state.contract.status, ContractStatus::Terminal);
        assert_eq!(state.contract.error_class, ErrorClass::PhaseSequence);
        assert!(!state.mark_phase(Phase::RequestBody));
        // Finishing a terminal contract succeeds, so a second attempt
        // reports logging as processed (C behavior).
        assert!(state.mark_phase(Phase::Logging));
        assert!(state.phase_processed(Phase::Logging));
        assert_eq!(state.contract.status, ContractStatus::Terminal);
    }

    #[test]
    fn a_failed_contract_blocks_business_phases() {
        let mut state = admitted(Some("tx-fail"));
        assert_eq!(
            state.contract.fail(ErrorClass::Connector, 0),
            Transition::Ok
        );
        assert!(!state.begin_phase(Phase::RequestHeaders));
        assert!(!state.mark_phase(Phase::RequestHeaders));
        assert!(state.note_phase(Phase::RequestHeaders));
        assert!(state.begin_phase(Phase::Connection));
    }
}
