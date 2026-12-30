// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/flow_guard.c` and
//! `common/include/msconnector/flow_guard.h`.
//!
//! Per-transaction phase-order guard. Every phase can be validated once, in
//! strictly linear order: [`Phase::Connection`] needs nothing, every later
//! phase needs the phase before it completed. Once the guard is immutable it
//! refuses further phases and event sequence numbers.
//!
//! Mapping decisions:
//! - The C return codes become [`FlowGuardCode`] with the C values
//!   (`OK = 0`, `INVALID = -1` .. `DUPLICATE_MUTATION = -4`).
//! - `sequence` and `completed_mask` are C `unsigned long`, so they use
//!   [`c_ulong`] (64 bits on LP64 Linux, 32 bits on Windows) to keep the C
//!   width. The sequence counter wraps like C's `++` on an `unsigned long`
//!   (`wrapping_add`): after `c_ulong::MAX` the next number is `0`.
//! - The state-machine fields are private and readable through accessors, so
//!   only the C transitions can change them. The transaction id and the two
//!   event-hash fields, which C only initializes, are public.
//! - C's `INVALID` for a NULL guard or sequence pointer has no counterpart.
//!   It remains reachable through the `_raw` functions, which take the raw C
//!   phase value and reject one outside `CONNECTION..=LOGGING` as C does.

use std::ffi::c_ulong;

use crate::phase::Phase;

/// The C return codes of the flow guard (`MSCONNECTOR_FLOW_GUARD_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum FlowGuardCode {
    /// `MSCONNECTOR_FLOW_GUARD_OK`
    Ok = 0,
    /// `MSCONNECTOR_FLOW_GUARD_INVALID`
    Invalid = -1,
    /// `MSCONNECTOR_FLOW_GUARD_PHASE_ORDER`
    PhaseOrder = -2,
    /// `MSCONNECTOR_FLOW_GUARD_IMMUTABLE`
    Immutable = -3,
    /// `MSCONNECTOR_FLOW_GUARD_DUPLICATE_MUTATION`
    DuplicateMutation = -4,
}

impl FlowGuardCode {
    /// Maps a raw C return code to the enum; `None` for any other value. No
    /// C counterpart.
    #[must_use]
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Ok),
            -1 => Some(Self::Invalid),
            -2 => Some(Self::PhaseOrder),
            -3 => Some(Self::Immutable),
            -4 => Some(Self::DuplicateMutation),
            _ => None,
        }
    }
}

/// `msconnector_flow_guard_error_name`.
#[must_use]
pub const fn error_name(code: FlowGuardCode) -> &'static str {
    match code {
        FlowGuardCode::Ok => "ok",
        FlowGuardCode::Invalid => "invalid",
        FlowGuardCode::PhaseOrder => "phase_order",
        FlowGuardCode::Immutable => "immutable",
        FlowGuardCode::DuplicateMutation => "duplicate_mutation",
    }
}

/// `msconnector_flow_guard_error_name` over the raw C code: any other value
/// is `"unknown"`, as in C.
#[must_use]
pub const fn error_name_raw(code: i32) -> &'static str {
    match FlowGuardCode::from_raw(code) {
        Some(code) => error_name(code),
        None => "unknown",
    }
}

/// C `phase_valid` plus the cast back to the enum: the raw value of a
/// [`Phase`], or `None` outside `CONNECTION..=LOGGING`.
const fn phase_from_raw(raw: i32) -> Option<Phase> {
    match raw {
        0 => Some(Phase::Connection),
        1 => Some(Phase::Uri),
        2 => Some(Phase::RequestHeaders),
        3 => Some(Phase::RequestBody),
        4 => Some(Phase::ResponseHeaders),
        5 => Some(Phase::ResponseBody),
        6 => Some(Phase::Logging),
        _ => None,
    }
}

/// C `phase_bit`: `1UL << phase`.
const fn phase_bit(phase: Phase) -> c_ulong {
    1 << (phase as u32)
}

/// The phase before `phase`; `None` for [`Phase::Connection`].
const fn previous_phase(phase: Phase) -> Option<Phase> {
    match phase {
        Phase::Connection => None,
        Phase::Uri => Some(Phase::Connection),
        Phase::RequestHeaders => Some(Phase::Uri),
        Phase::RequestBody => Some(Phase::RequestHeaders),
        Phase::ResponseHeaders => Some(Phase::RequestBody),
        Phase::ResponseBody => Some(Phase::ResponseHeaders),
        Phase::Logging => Some(Phase::ResponseBody),
    }
}

/// `msconnector_flow_guard`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlowGuard<'a> {
    /// Borrowed C `transaction_id`; `None` is `NULL`.
    pub transaction_id: Option<&'a str>,
    /// C `previous_event_hash`; initialized to `0`, not used by the guard.
    pub previous_event_hash: u64,
    /// C `event_hash`; initialized to `0`, not used by the guard.
    pub event_hash: u64,
    current_phase: Phase,
    last_completed_phase: Phase,
    sequence: c_ulong,
    immutable: bool,
    validated: bool,
    completed_mask: c_ulong,
}

impl<'a> FlowGuard<'a> {
    /// `msconnector_flow_guard_init`: both phases [`Phase::Connection`],
    /// sequence, hashes and completed mask `0`, neither immutable nor
    /// validated. The C no-op for a NULL guard has no counterpart.
    #[must_use]
    pub const fn new(transaction_id: Option<&'a str>) -> Self {
        Self {
            transaction_id,
            previous_event_hash: 0,
            event_hash: 0,
            current_phase: Phase::Connection,
            last_completed_phase: Phase::Connection,
            sequence: 0,
            immutable: false,
            validated: false,
            completed_mask: 0,
        }
    }

    /// C `current_phase`: the last phase [`Self::mark_validated`] accepted
    /// ([`Phase::Connection`] after init).
    #[must_use]
    pub const fn current_phase(&self) -> Phase {
        self.current_phase
    }

    /// C `last_completed_phase`: same value as [`Self::current_phase`], C
    /// updates both together.
    #[must_use]
    pub const fn last_completed_phase(&self) -> Phase {
        self.last_completed_phase
    }

    /// C `sequence`: the last number [`Self::next_sequence`] returned (`0`
    /// after init).
    #[must_use]
    pub const fn sequence(&self) -> c_ulong {
        self.sequence
    }

    /// C `immutable`.
    #[must_use]
    pub const fn is_immutable(&self) -> bool {
        self.immutable
    }

    /// C `validated`: at least one phase was validated.
    #[must_use]
    pub const fn is_validated(&self) -> bool {
        self.validated
    }

    /// C `completed_mask`: bit `phase` is set for every validated phase.
    #[must_use]
    pub const fn completed_mask(&self) -> c_ulong {
        self.completed_mask
    }

    /// `msconnector_flow_guard_can_enter_phase`: [`FlowGuardCode::Immutable`]
    /// once immutable, [`FlowGuardCode::DuplicateMutation`] for a phase that
    /// already completed, [`FlowGuardCode::PhaseOrder`] when the previous
    /// phase has not completed (only [`Phase::Connection`] is exempt), else
    /// [`FlowGuardCode::Ok`]. The checks run in this order.
    #[must_use]
    pub const fn can_enter_phase(&self, phase: Phase) -> FlowGuardCode {
        if self.immutable {
            return FlowGuardCode::Immutable;
        }
        if self.completed_mask & phase_bit(phase) != 0 {
            return FlowGuardCode::DuplicateMutation;
        }
        if let Some(previous) = previous_phase(phase) {
            if self.completed_mask & phase_bit(previous) == 0 {
                return FlowGuardCode::PhaseOrder;
            }
        }
        FlowGuardCode::Ok
    }

    /// `msconnector_flow_guard_can_enter_phase` over the raw C phase value:
    /// a value outside `CONNECTION..=LOGGING` is [`FlowGuardCode::Invalid`],
    /// as in C.
    #[must_use]
    pub const fn can_enter_phase_raw(&self, phase: i32) -> FlowGuardCode {
        match phase_from_raw(phase) {
            Some(phase) => self.can_enter_phase(phase),
            None => FlowGuardCode::Invalid,
        }
    }

    /// `msconnector_flow_guard_mark_validated`: when
    /// [`Self::can_enter_phase`] allows `phase`, record it as current and
    /// last completed phase, set its completed bit and mark the guard
    /// validated. Otherwise nothing changes and the refusal code is returned.
    pub fn mark_validated(&mut self, phase: Phase) -> FlowGuardCode {
        let code = self.can_enter_phase(phase);
        if code != FlowGuardCode::Ok {
            return code;
        }
        self.current_phase = phase;
        self.last_completed_phase = phase;
        self.completed_mask |= phase_bit(phase);
        self.validated = true;
        FlowGuardCode::Ok
    }

    /// `msconnector_flow_guard_mark_validated` over the raw C phase value: a
    /// value outside `CONNECTION..=LOGGING` is [`FlowGuardCode::Invalid`] and
    /// changes nothing, as in C.
    pub fn mark_validated_raw(&mut self, phase: i32) -> FlowGuardCode {
        match phase_from_raw(phase) {
            Some(phase) => self.mark_validated(phase),
            None => FlowGuardCode::Invalid,
        }
    }

    /// `msconnector_flow_guard_mark_immutable`: the guard refuses every
    /// further phase and sequence number. C returns `OK` for every non-NULL
    /// guard, so there is no return value.
    pub fn mark_immutable(&mut self) {
        self.immutable = true;
    }

    /// `msconnector_flow_guard_next_sequence`: increments the sequence
    /// counter and returns the new value. An immutable guard refuses with
    /// [`FlowGuardCode::Immutable`] and leaves the counter unchanged.
    ///
    /// The counter wraps like C's `++guard->sequence` on an `unsigned long`.
    ///
    /// # Errors
    /// [`FlowGuardCode::Immutable`] once [`Self::mark_immutable`] was called.
    pub fn next_sequence(&mut self) -> Result<c_ulong, FlowGuardCode> {
        if self.immutable {
            return Err(FlowGuardCode::Immutable);
        }
        self.sequence = self.sequence.wrapping_add(1);
        Ok(self.sequence)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_PHASES: [Phase; 7] = [
        Phase::Connection,
        Phase::Uri,
        Phase::RequestHeaders,
        Phase::RequestBody,
        Phase::ResponseHeaders,
        Phase::ResponseBody,
        Phase::Logging,
    ];

    #[test]
    fn codes_and_names_match_c() {
        assert_eq!(FlowGuardCode::Ok as i32, 0);
        assert_eq!(FlowGuardCode::Invalid as i32, -1);
        assert_eq!(FlowGuardCode::PhaseOrder as i32, -2);
        assert_eq!(FlowGuardCode::Immutable as i32, -3);
        assert_eq!(FlowGuardCode::DuplicateMutation as i32, -4);
        assert_eq!(error_name(FlowGuardCode::Ok), "ok");
        assert_eq!(error_name(FlowGuardCode::Invalid), "invalid");
        assert_eq!(error_name(FlowGuardCode::PhaseOrder), "phase_order");
        assert_eq!(error_name(FlowGuardCode::Immutable), "immutable");
        assert_eq!(
            error_name(FlowGuardCode::DuplicateMutation),
            "duplicate_mutation"
        );
        assert_eq!(error_name_raw(-4), "duplicate_mutation");
        assert_eq!(error_name_raw(0), "ok");
        assert_eq!(error_name_raw(1), "unknown");
        assert_eq!(error_name_raw(-5), "unknown");
        assert_eq!(error_name_raw(i32::MIN), "unknown");
        for raw in -4..=0 {
            assert_eq!(FlowGuardCode::from_raw(raw).map(|c| c as i32), Some(raw));
        }
    }

    #[test]
    fn init_matches_c() {
        let guard = FlowGuard::new(Some("txn-1"));
        assert_eq!(guard.transaction_id, Some("txn-1"));
        assert_eq!(guard.current_phase(), Phase::Connection);
        assert_eq!(guard.last_completed_phase(), Phase::Connection);
        assert_eq!(guard.sequence(), 0);
        assert!(!guard.is_immutable());
        assert!(!guard.is_validated());
        assert_eq!(guard.previous_event_hash, 0);
        assert_eq!(guard.event_hash, 0);
        assert_eq!(guard.completed_mask(), 0);
        assert_eq!(FlowGuard::new(None).transaction_id, None);
    }

    #[test]
    fn linear_order_over_all_phases() {
        let mut guard = FlowGuard::new(None);
        for (index, phase) in ALL_PHASES.into_iter().enumerate() {
            // Every later phase is out of order until its predecessor ran.
            for later in &ALL_PHASES[index + 1..] {
                assert_eq!(guard.can_enter_phase(*later), FlowGuardCode::PhaseOrder);
            }
            assert_eq!(guard.mark_validated(phase), FlowGuardCode::Ok);
            assert_eq!(guard.current_phase(), phase);
            assert_eq!(guard.last_completed_phase(), phase);
            assert!(guard.is_validated());
            assert_eq!(guard.completed_mask(), (1 << (index + 1)) - 1);
            // Every phase seen so far is a duplicate now.
            for earlier in &ALL_PHASES[..=index] {
                assert_eq!(
                    guard.mark_validated(*earlier),
                    FlowGuardCode::DuplicateMutation
                );
            }
        }
        assert_eq!(guard.completed_mask(), 0x7f);
    }

    #[test]
    fn skipping_a_phase_is_refused_without_state_change() {
        let mut guard = FlowGuard::new(None);
        // Only CONNECTION is exempt from the predecessor check.
        assert_eq!(guard.mark_validated(Phase::Uri), FlowGuardCode::PhaseOrder);
        assert_eq!(guard, FlowGuard::new(None));
        assert_eq!(guard.mark_validated(Phase::Connection), FlowGuardCode::Ok);
        assert_eq!(
            guard.mark_validated(Phase::RequestHeaders),
            FlowGuardCode::PhaseOrder
        );
        assert_eq!(guard.current_phase(), Phase::Connection);
        assert_eq!(guard.completed_mask(), 1);
    }

    #[test]
    fn duplicate_is_checked_before_order() {
        let mut guard = FlowGuard::new(None);
        assert_eq!(guard.mark_validated(Phase::Connection), FlowGuardCode::Ok);
        assert_eq!(
            guard.mark_validated(Phase::Connection),
            FlowGuardCode::DuplicateMutation
        );
    }

    #[test]
    fn immutable_blocks_phases_and_sequence() {
        let mut guard = FlowGuard::new(None);
        assert_eq!(guard.next_sequence(), Ok(1));
        assert_eq!(guard.next_sequence(), Ok(2));
        assert_eq!(guard.mark_validated(Phase::Connection), FlowGuardCode::Ok);
        guard.mark_immutable();
        assert!(guard.is_immutable());
        // Immutable is checked first, even for a duplicate or an
        // out-of-order phase.
        assert_eq!(
            guard.can_enter_phase(Phase::Connection),
            FlowGuardCode::Immutable
        );
        assert_eq!(guard.mark_validated(Phase::Uri), FlowGuardCode::Immutable);
        assert_eq!(
            guard.mark_validated(Phase::Logging),
            FlowGuardCode::Immutable
        );
        assert_eq!(guard.next_sequence(), Err(FlowGuardCode::Immutable));
        assert_eq!(guard.sequence(), 2);
        assert_eq!(guard.current_phase(), Phase::Connection);
        // Invalid raw phases are rejected before the immutable check.
        assert_eq!(guard.can_enter_phase_raw(7), FlowGuardCode::Invalid);
    }

    #[test]
    fn raw_phase_values_outside_the_enum_are_invalid() {
        let mut guard = FlowGuard::new(None);
        for raw in [-1, 7, 8, 63, 64, i32::MIN, i32::MAX] {
            assert_eq!(guard.can_enter_phase_raw(raw), FlowGuardCode::Invalid);
            assert_eq!(guard.mark_validated_raw(raw), FlowGuardCode::Invalid);
        }
        assert_eq!(guard, FlowGuard::new(None));
        assert_eq!(guard.mark_validated_raw(0), FlowGuardCode::Ok);
        assert_eq!(guard.can_enter_phase_raw(1), FlowGuardCode::Ok);
        assert_eq!(guard.can_enter_phase_raw(2), FlowGuardCode::PhaseOrder);
    }

    #[test]
    fn sequence_wraps_like_c_unsigned_long() {
        let mut guard = FlowGuard::new(None);
        guard.sequence = c_ulong::MAX - 1;
        assert_eq!(guard.next_sequence(), Ok(c_ulong::MAX));
        assert_eq!(guard.next_sequence(), Ok(0));
        assert_eq!(guard.next_sequence(), Ok(1));
    }
}
