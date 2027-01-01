// SPDX-License-Identifier: Apache-2.0
//! Actual producer control values consumed by the locally bound NGINX callers.
use super::*;

const OK: isize = 0;
const ERROR: isize = -1;
const AGAIN: isize = -2;
const CLOSE: isize = 444;

#[test]
fn body_drop_requests_the_callers_error_control() {
    assert_eq!(
        decision_effect(CLOSE, CLOSE, ERROR, FilterPhase::Body),
        DecisionEffect::Close(ERROR)
    );
}

#[test]
fn body_abort_requests_the_callers_error_control() {
    assert_eq!(
        decision_effect(CLOSE, CLOSE, ERROR, FilterPhase::Body),
        DecisionEffect::Close(ERROR)
    );
}

#[test]
fn body_reset_requests_the_callers_error_control() {
    assert_eq!(
        decision_effect(CLOSE, CLOSE, ERROR, FilterPhase::Body),
        DecisionEffect::Close(ERROR)
    );
}

#[test]
fn header_close_uses_the_header_callers_close_status() {
    assert_eq!(
        decision_effect(CLOSE, CLOSE, ERROR, FilterPhase::Header),
        DecisionEffect::Close(CLOSE)
    );
}

#[test]
fn legitimate_body_close_and_internal_failure_remain_distinct() {
    let close = decision_effect(CLOSE, CLOSE, ERROR, FilterPhase::Body);
    assert_eq!(close, DecisionEffect::Close(ERROR));
    assert_ne!(close, DecisionEffect::InternalFailure);
    assert_eq!(
        decision_effect(ERROR, CLOSE, ERROR, FilterPhase::Body),
        DecisionEffect::InternalFailure
    );
}

#[test]
fn arbitrary_negative_or_invalid_status_is_not_legitimate_close() {
    for phase in [FilterPhase::Header, FilterPhase::Body] {
        for status in [-5, -4, -3, AGAIN, ERROR, OK, 199, 600] {
            assert_eq!(
                decision_effect(status, CLOSE, ERROR, phase),
                DecisionEffect::InternalFailure
            );
        }
    }
}

#[test]
fn ordinary_http_decisions_use_owned_http_output_in_both_phases() {
    for phase in [FilterPhase::Header, FilterPhase::Body] {
        for status in [200, 307, 403, 429, 500] {
            assert_eq!(
                decision_effect(status, CLOSE, ERROR, phase),
                DecisionEffect::Http
            );
        }
    }
}

#[test]
fn no_body_terminal_p4_uses_owned_generated_output() {
    assert_eq!(no_body_route(true), NoBodyRoute::OwnedGenerated);
}

#[test]
fn no_body_p4_uses_same_pending_then_empty_drain_without_finalizer_unwind() {
    assert_eq!(no_body_route(true), NoBodyRoute::OwnedGenerated);
    let state = GeneratedDeny::from_filter_result(AGAIN, OK, AGAIN);
    assert_eq!(state, GeneratedDeny::Pending);
    assert_eq!(
        body_route(true, false, false, state, false, false),
        BodyRoute::DrainGenerated
    );
    assert_eq!(
        body_route(true, false, false, state, true, false),
        BodyRoute::Reject
    );
    assert_eq!(
        body_route(true, false, false, state, false, true),
        BodyRoute::Reject
    );
}

#[test]
fn other_header_decisions_keep_the_existing_header_route() {
    assert_eq!(no_body_route(false), NoBodyRoute::ExistingHeaderDecision);
}

#[test]
fn close_intent_never_claims_generated_http_or_transport_completion() {
    assert!(!GeneratedDeny::CloseRequested.can_drain());
    assert_ne!(GeneratedDeny::CloseRequested, GeneratedDeny::Accepted);
    assert_ne!(GeneratedDeny::CloseRequested, GeneratedDeny::Failed);
    assert_eq!(
        body_route(
            true,
            false,
            false,
            GeneratedDeny::CloseRequested,
            false,
            false
        ),
        BodyRoute::Reject
    );
}

#[test]
fn technical_output_error_never_becomes_close_intent() {
    let failed = GeneratedDeny::from_filter_result(ERROR, OK, AGAIN);
    assert_eq!(failed, GeneratedDeny::Failed);
    assert_ne!(failed, GeneratedDeny::CloseRequested);
}
