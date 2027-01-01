// SPDX-License-Identifier: Apache-2.0
use super::{PhaseRelease, ReleaseStatus};
use crate::phase::Phase;

const PHASES: [Phase; 3] = [
    Phase::RequestHeaders,
    Phase::RequestBody,
    Phase::ResponseHeaders,
];

fn assert_stopped(gate: &PhaseRelease) {
    assert_eq!(gate.check(Phase::RequestBody), ReleaseStatus::Stop);
    assert_eq!(gate.check(Phase::ResponseHeaders), ReleaseStatus::Stop);
}

#[test]
fn result_values_match_reference_codes() {
    assert_eq!(ReleaseStatus::Stop as i32, -1);
    assert_eq!(ReleaseStatus::Wait as i32, 0);
    assert_eq!(ReleaseStatus::Ready as i32, 1);
}

#[test]
fn default_is_the_initial_waiting_state() {
    let gate = PhaseRelease::default();
    assert_eq!(gate, PhaseRelease::new());
    assert_eq!(gate.check(Phase::RequestBody), ReleaseStatus::Wait);
    assert_eq!(gate.check(Phase::ResponseHeaders), ReleaseStatus::Wait);
}

#[test]
fn ordered_release_preserves_the_original_vector() {
    let mut gate = PhaseRelease::new();
    assert_eq!(gate.check(Phase::RequestBody), ReleaseStatus::Wait);
    assert_eq!(gate.check(Phase::ResponseHeaders), ReleaseStatus::Wait);
    assert!(gate.record(Phase::RequestHeaders, 1));
    assert_eq!(gate.check(Phase::RequestBody), ReleaseStatus::Wait);
    assert!(gate.record(Phase::RequestBody, 1));
    assert_eq!(gate.check(Phase::RequestBody), ReleaseStatus::Ready);
    assert_eq!(gate.check(Phase::ResponseHeaders), ReleaseStatus::Wait);
    assert!(gate.record(Phase::ResponseHeaders, 1));
    assert_eq!(gate.check(Phase::ResponseHeaders), ReleaseStatus::Ready);
    assert_eq!(gate.check(Phase::ResponseBody), ReleaseStatus::Stop);
}

#[test]
fn rejected_verdicts_preserve_the_original_each_phase_vector() {
    for (reject, phase) in PHASES.into_iter().enumerate() {
        let mut gate = PhaseRelease::new();
        for previous in PHASES.iter().take(reject) {
            assert!(gate.record(*previous, 1));
        }
        assert!(!gate.record(phase, 0));
        assert_stopped(&gate);
        assert!(!gate.record(phase, 1));
    }
}

#[test]
fn only_exactly_one_is_a_final_allow_at_every_phase() {
    for final_allow in [i32::MIN, -1, 2, i32::MAX] {
        for (reject, phase) in PHASES.into_iter().enumerate() {
            let mut gate = PhaseRelease::new();
            for previous in PHASES.iter().take(reject) {
                assert!(gate.record(*previous, 1));
            }
            assert!(!gate.record(phase, final_allow));
            assert_stopped(&gate);
            assert!(!gate.record(phase, 1));
        }
    }
}

#[test]
fn out_of_order_record_latches_stop_before_later_allow() {
    for premature in [Phase::RequestBody, Phase::ResponseHeaders] {
        let mut gate = PhaseRelease::new();
        assert!(!gate.record(premature, 1));
        assert!(!gate.record(Phase::RequestHeaders, 1));
        assert_stopped(&gate);
    }
}

#[test]
fn duplicate_record_latches_stop_at_every_allowed_phase() {
    for (duplicate, phase) in PHASES.into_iter().enumerate() {
        let mut gate = PhaseRelease::new();
        for previous in PHASES.iter().take(duplicate + 1) {
            assert!(gate.record(*previous, 1));
        }
        assert!(!gate.record(phase, 1));
        assert_stopped(&gate);
    }
}

#[test]
fn phases_outside_p1_to_p3_are_never_valid_records() {
    for invalid in [
        Phase::Connection,
        Phase::Uri,
        Phase::ResponseBody,
        Phase::Logging,
    ] {
        let mut gate = PhaseRelease::new();
        assert!(!gate.record(invalid, 1));
        assert_stopped(&gate);
        assert!(!gate.record(Phase::RequestHeaders, 1));
    }
}

#[test]
fn p4_record_is_invalid_even_after_all_three_allows() {
    let mut gate = PhaseRelease::new();
    for phase in PHASES {
        assert!(gate.record(phase, 1));
    }
    assert_eq!(gate.check(Phase::RequestBody), ReleaseStatus::Ready);
    assert_eq!(gate.check(Phase::ResponseHeaders), ReleaseStatus::Ready);
    assert!(!gate.record(Phase::ResponseBody, 1));
    assert_stopped(&gate);
}

#[test]
fn invalid_check_boundary_returns_stop_without_latching_or_mutation() {
    for completed in [false, true] {
        let mut gate = PhaseRelease::new();
        if completed {
            for phase in PHASES {
                assert!(gate.record(phase, 1));
            }
        }
        let before = (gate.next_phase, gate.stopped);
        for invalid in [
            Phase::Connection,
            Phase::Uri,
            Phase::RequestHeaders,
            Phase::ResponseBody,
            Phase::Logging,
        ] {
            assert_eq!(gate.check(invalid), ReleaseStatus::Stop);
            assert_eq!((gate.next_phase, gate.stopped), before);
        }
        let expected = if completed {
            ReleaseStatus::Ready
        } else {
            ReleaseStatus::Wait
        };
        assert_eq!(gate.check(Phase::RequestBody), expected);
        assert_eq!(gate.check(Phase::ResponseHeaders), expected);
    }
}

#[test]
fn invalid_private_progress_cannot_release_or_advance() {
    // External safe callers cannot construct these private corrupted states.
    // The Connection case preserves the original C invalid-state vector.
    for invalid in [Phase::Connection, Phase::Uri, Phase::Logging] {
        let mut gate = PhaseRelease {
            next_phase: invalid,
            stopped: false,
        };
        assert_stopped(&gate);
        assert!(!gate.record(Phase::RequestHeaders, 1));
        assert_stopped(&gate);
    }
}

#[test]
fn explicit_stop_is_idempotent_and_terminal_at_every_progress() {
    for count in 0..=PHASES.len() {
        let mut gate = PhaseRelease::new();
        for phase in PHASES.iter().take(count) {
            assert!(gate.record(*phase, 1));
        }
        let next = gate.next_phase;
        gate.stop();
        gate.stop();
        assert_stopped(&gate);
        assert!(!gate.record(Phase::RequestBody, 1));
        assert_eq!(gate.next_phase, next);
        assert!(gate.stopped);
    }
}

#[test]
fn empty_body_still_requires_its_final_p2_verdict() {
    let mut gate = PhaseRelease::new();
    assert!(gate.record(Phase::RequestHeaders, 1));
    assert_eq!(gate.check(Phase::RequestBody), ReleaseStatus::Wait);
    assert_eq!(gate.check(Phase::ResponseHeaders), ReleaseStatus::Wait);
    assert!(!gate.record(Phase::ResponseHeaders, 1));
    assert_stopped(&gate);
}

#[test]
fn a_fresh_value_reinitializes_a_stopped_gate() {
    let mut gate = PhaseRelease::new();
    assert!(gate.record(Phase::RequestHeaders, 1));
    assert!(!gate.record(Phase::RequestBody, -1));
    assert_stopped(&gate);
    gate = PhaseRelease::new();
    assert_eq!(gate.check(Phase::RequestBody), ReleaseStatus::Wait);
    assert_eq!(gate.check(Phase::ResponseHeaders), ReleaseStatus::Wait);
    assert!(gate.record(Phase::RequestHeaders, 1));
}
