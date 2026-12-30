// SPDX-License-Identifier: Apache-2.0
use super::*;

fn capture(limit: usize, child_bytes: usize, child_buckets: usize) -> Capture {
    Capture::with_quota(limit, Arc::new(Quota::new(child_bytes, child_buckets))).unwrap()
}

#[test]
fn eos_is_required_once_and_replay_cannot_precede_it() {
    let mut body = capture(26, 52, 16);
    assert_eq!(body.start_replay(), Err(Failure::Order));
    body.reserve_data(13).unwrap();
    body.reserve_metadata(Metadata::Flush).unwrap();
    body.reserve_data(13).unwrap();
    assert_eq!(body.bytes(), 26);
    assert_eq!(body.stage(), Stage::Collecting);
    body.reserve_metadata(Metadata::Eos).unwrap();
    body.finish_inspection().unwrap();
    assert_eq!(body.stage(), Stage::Complete);
    assert_eq!(body.reserve_metadata(Metadata::Eos), Err(Failure::Order));
    assert_eq!(body.reserve_data(1), Err(Failure::Order));
    body.start_replay().unwrap();
    assert_eq!(body.start_replay(), Err(Failure::Order));
    assert_eq!(body.discard(), Err(Failure::Order));
}

#[test]
fn zero_body_flush_and_unknown_metadata_do_not_commit_or_complete() {
    let mut body = capture(26, 26, 16);
    body.reserve_data(0).unwrap();
    body.reserve_metadata(Metadata::Flush).unwrap();
    body.reserve_metadata(Metadata::Other).unwrap();
    assert_eq!(body.bytes(), 0);
    assert_eq!(body.stage(), Stage::Collecting);
    assert_eq!(body.start_replay(), Err(Failure::Order));
    body.reserve_metadata(Metadata::Eos).unwrap();
    body.finish_inspection().unwrap();
    body.start_replay().unwrap();
}

#[test]
fn per_response_overflow_never_reserves_or_admits_partial_bytes() {
    let mut body = capture(26, 52, 16);
    body.reserve_data(26).unwrap();
    assert_eq!(body.reserve_data(1), Err(Failure::ResponseLimit));
    assert_eq!(body.bytes(), 26);
    assert_eq!(body.quota.bytes.load(Ordering::Acquire), 26);
    assert_eq!(body.quota.buckets.load(Ordering::Acquire), 1);
    assert_eq!(body.reserve_data(usize::MAX), Err(Failure::ResponseLimit));
}

#[test]
fn child_quota_is_shared_across_transactions_and_survives_thread_handoff() {
    let quota = Arc::new(Quota::new(26, 8));
    let mut first = Capture::with_quota(26, Arc::clone(&quota)).unwrap();
    let mut second = Capture::with_quota(26, Arc::clone(&quota)).unwrap();
    first.reserve_data(26).unwrap();
    assert_eq!(second.reserve_data(1), Err(Failure::ChildQuota));
    assert_eq!(second.bytes(), 0);
    std::thread::spawn(move || drop(first)).join().unwrap();
    second.reserve_data(26).unwrap();
    second.reserve_metadata(Metadata::Eos).unwrap();
    second.finish_inspection().unwrap();
    second.start_replay().unwrap();
    assert_eq!(quota.bytes.load(Ordering::Acquire), 26);
    drop(second);
    assert_eq!(quota.bytes.load(Ordering::Acquire), 0);
    assert_eq!(quota.buckets.load(Ordering::Acquire), 0);
}

#[test]
fn bucket_quota_rolls_back_bytes_and_bounds_flush_only_responses() {
    let mut body = capture(26, 26, 2);
    body.reserve_metadata(Metadata::Flush).unwrap();
    body.reserve_metadata(Metadata::Other).unwrap();
    assert_eq!(body.reserve_data(26), Err(Failure::ChildQuota));
    assert_eq!(body.bytes(), 0);
    assert_eq!(body.quota.bytes.load(Ordering::Acquire), 0);
    assert_eq!(
        body.reserve_metadata(Metadata::Eos),
        Err(Failure::ChildQuota)
    );
    body.fail();
    assert_eq!(body.reserve_data(1), Err(Failure::Order));
    let quota = Arc::clone(&body.quota);
    drop(body);
    assert_eq!(quota.buckets.load(Ordering::Acquire), 0);
}

#[test]
fn metadata_flood_is_bounded_even_when_child_has_capacity() {
    let mut body = capture(26, 26, MAX_RESPONSE_BUCKETS + 2);
    for _ in 0..MAX_RESPONSE_BUCKETS {
        body.reserve_metadata(Metadata::Flush).unwrap();
    }
    assert_eq!(
        body.reserve_metadata(Metadata::Eos),
        Err(Failure::BucketLimit)
    );
}

#[test]
fn discard_releases_after_apr_capture_is_destroyed_and_is_once_only() {
    let mut body = capture(26, 26, 8);
    body.reserve_data(26).unwrap();
    body.reserve_metadata(Metadata::Eos).unwrap();
    body.finish_inspection().unwrap();
    body.discard().unwrap();
    assert_eq!(body.stage(), Stage::Discarded);
    assert_eq!(body.quota.bytes.load(Ordering::Acquire), 0);
    assert_eq!(body.quota.buckets.load(Ordering::Acquire), 0);
    assert_eq!(body.discard(), Err(Failure::Order));
    drop(body);
}

#[test]
fn failed_capture_cannot_emit_eos_or_replay_and_keeps_quota_until_cleanup() {
    let mut body = capture(26, 26, 8);
    body.reserve_data(26).unwrap();
    body.fail();
    assert_eq!(body.reserve_metadata(Metadata::Eos), Err(Failure::Order));
    assert_eq!(body.start_replay(), Err(Failure::Order));
    assert_eq!(body.quota.bytes.load(Ordering::Acquire), 26);
    let quota = Arc::clone(&body.quota);
    drop(body);
    assert_eq!(quota.bytes.load(Ordering::Acquire), 0);
}

#[test]
fn capture_limit_is_explicit_bounded_and_streaming_has_no_capture() {
    assert!(Capture::with_quota(0, Arc::new(Quota::new(26, 8))).is_err());
    assert!(Capture::with_quota(CHILD_BYTES + 1, Arc::new(Quota::new(26, 8))).is_err());
    assert_eq!(ResponseMode::default(), ResponseMode::Streaming);
    assert_eq!(
        ResponseMode::parse("buffered"),
        Some(ResponseMode::Buffered)
    );
    assert_eq!(
        ResponseMode::parse("streaming"),
        Some(ResponseMode::Streaming)
    );
    assert_eq!(ResponseMode::parse("none"), None);
}

#[test]
fn eos_does_not_authorize_replay_before_the_native_p4_callback_completes() {
    let mut body = capture(26, 26, 16);
    body.reserve_data(26).unwrap();
    body.reserve_metadata(Metadata::Eos).unwrap();
    assert_eq!(body.stage(), Stage::Sealed);
    assert_eq!(body.start_replay(), Err(Failure::Order));
    body.finish_inspection().unwrap();
    assert_eq!(body.finish_inspection(), Err(Failure::Order));
    body.start_replay().unwrap();
}

#[test]
fn eor_cannot_be_owned_by_the_request_pool_capture_even_after_eos() {
    let mut body = capture(26, 26, 16);
    assert_eq!(body.reserve_metadata(Metadata::Eor), Err(Failure::Order));
    assert_eq!(body.quota.buckets.load(Ordering::Acquire), 0);
    body.reserve_metadata(Metadata::Eos).unwrap();
    assert_eq!(body.reserve_metadata(Metadata::Eor), Err(Failure::Order));
    assert_eq!(body.quota.buckets.load(Ordering::Acquire), 1);
}

#[test]
fn native_p4_error_prevents_replay_after_a_complete_spool() {
    let mut body = capture(26, 26, 16);
    body.reserve_data(26).unwrap();
    body.reserve_metadata(Metadata::Eos).unwrap();
    body.fail();
    assert_eq!(body.finish_inspection(), Err(Failure::Order));
    assert_eq!(body.start_replay(), Err(Failure::Order));
    assert_eq!(body.quota.bytes.load(Ordering::Acquire), 26);
}

#[test]
fn production_captures_use_the_same_child_ledger() {
    let first = Capture::new(26).unwrap();
    let second = Capture::new(26).unwrap();
    assert!(Arc::ptr_eq(&first.quota, &second.quota));
}

#[test]
fn empty_pending_captures_are_bounded_and_cancel_releases_the_slot() {
    let quota = Arc::new(Quota::new(26, 16));
    let mut pending = Vec::new();
    for _ in 0..CHILD_CAPTURES {
        pending.push(Capture::with_quota(26, Arc::clone(&quota)).unwrap());
    }
    assert!(matches!(
        Capture::with_quota(26, Arc::clone(&quota)),
        Err(Failure::ChildQuota)
    ));
    assert_eq!(quota.bytes.load(Ordering::Acquire), 0);
    assert_eq!(quota.buckets.load(Ordering::Acquire), 0);
    drop(pending.pop());
    let admitted = Capture::with_quota(26, Arc::clone(&quota)).unwrap();
    drop(pending);
    drop(admitted);
    assert_eq!(quota.captures.load(Ordering::Acquire), 0);
}
