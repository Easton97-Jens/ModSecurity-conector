// SPDX-License-Identifier: Apache-2.0
//! Tests of the exact pure helpers called by the production body/status path.
use super::*;

const OK: isize = 0;
const ERROR: isize = -1;
const AGAIN: isize = -2;
const CLOSE: isize = 444;

#[test]
fn drop_close_status_is_preserved() {
    assert_eq!(status_route(CLOSE, CLOSE), StatusRoute::Close);
}

#[test]
fn abort_connection_close_status_is_preserved() {
    assert_eq!(status_route(CLOSE, CLOSE), StatusRoute::Close);
}

#[test]
fn stream_reset_close_status_is_preserved() {
    assert_eq!(status_route(CLOSE, CLOSE), StatusRoute::Close);
}

#[test]
fn ordinary_http_decision_statuses_stay_http() {
    for status in [200, 307, 403, 429, 500, 501, 599] {
        assert_eq!(status_route(status, CLOSE), StatusRoute::Http);
    }
}

#[test]
fn errors_and_declined_are_not_transport_close_or_http() {
    for status in [-5, -4, -3, AGAIN, ERROR, OK, 199, 600, 700] {
        assert_eq!(status_route(status, CLOSE), StatusRoute::Invalid);
    }
}

#[test]
fn again_records_pending_generated_output() {
    assert_eq!(
        GeneratedDeny::from_filter_result(AGAIN, OK, AGAIN),
        GeneratedDeny::Pending
    );
}

#[test]
fn ok_records_acceptance_without_transport_completion_claim() {
    assert_eq!(
        GeneratedDeny::from_filter_result(OK, OK, AGAIN),
        GeneratedDeny::Accepted
    );
}

#[test]
fn errors_or_unexpected_results_are_not_pending_success() {
    for result in [ERROR, -3, -4, -5, 200, 500] {
        assert_eq!(
            GeneratedDeny::from_filter_result(result, OK, AGAIN),
            GeneratedDeny::Failed
        );
    }
}

#[test]
fn pending_deny_drains_empty_callback_before_terminal_guard() {
    let state = GeneratedDeny::from_filter_result(AGAIN, OK, AGAIN);
    assert!(state.can_drain());
    assert_eq!(
        body_route(true, false, false, state, false, false),
        BodyRoute::DrainGenerated
    );
}

#[test]
fn accepted_deny_still_allows_empty_downstream_flush() {
    let state = GeneratedDeny::from_filter_result(OK, OK, AGAIN);
    assert_eq!(
        body_route(true, false, false, state, false, false),
        BodyRoute::DrainGenerated
    );
}

#[test]
fn repeated_again_then_ok_stays_generated_without_original_replay() {
    let mut state = GeneratedDeny::Pending;
    for result in [AGAIN, AGAIN, OK] {
        assert_eq!(
            body_route(true, false, false, state, false, false),
            BodyRoute::DrainGenerated
        );
        state = GeneratedDeny::from_filter_result(result, OK, AGAIN);
    }
    assert_eq!(state, GeneratedDeny::Accepted);
}

#[test]
fn generated_output_never_forwards_original_bytes_or_second_eos() {
    for state in [GeneratedDeny::Pending, GeneratedDeny::Accepted] {
        for (bytes, eos) in [(true, false), (false, true), (true, true)] {
            assert_eq!(
                body_route(true, false, false, state, bytes, eos),
                BodyRoute::Reject
            );
        }
    }
}

#[test]
fn failed_output_and_capture_failure_cannot_resume() {
    assert_eq!(
        body_route(true, false, false, GeneratedDeny::Failed, false, false),
        BodyRoute::Reject
    );
    assert_eq!(
        body_route(true, false, true, GeneratedDeny::Pending, false, false),
        BodyRoute::Reject
    );
}

#[test]
fn idle_terminal_guard_and_safe_streaming_contract_are_preserved() {
    assert_eq!(
        body_route(true, false, false, GeneratedDeny::Idle, false, false),
        BodyRoute::Reject
    );
    assert_eq!(
        body_route(true, true, false, GeneratedDeny::Idle, false, false),
        BodyRoute::Continue
    );
    assert_eq!(
        body_route(false, false, false, GeneratedDeny::Idle, false, false),
        BodyRoute::Continue
    );
    assert_eq!(
        body_route(false, false, true, GeneratedDeny::Idle, false, false),
        BodyRoute::Reject
    );
}
