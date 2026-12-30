// SPDX-License-Identifier: Apache-2.0
//! Real two-child composite continuity; build/run requires the native SDK.
#![cfg(all(target_os = "linux", feature = "native-engine"))]
#![forbid(unsafe_code)]

#[path = "composite_pool/fixture.rs"]
mod fixture;

use envoy_types::pb::{
    envoy::service::{
        auth::v3::{authorization_client::AuthorizationClient, CheckResponse},
        ext_proc::v3::{external_processor_client::ExternalProcessorClient, processing_response},
    },
    google::protobuf::{value::Kind, Struct},
};
use fixture::{authorize, body, open, receive, Fixture, Pool, EXISTING_COUNT_GUARD};
use std::collections::BTreeSet;

fn unsigned_field(metadata: &Struct, name: &str) -> u64 {
    let raw = match metadata
        .fields
        .get(name)
        .and_then(|value| value.kind.as_ref())
    {
        Some(Kind::StringValue(value)) => value,
        _ => panic!("pool association must contain a decimal-string {name}"),
    };
    assert!(!raw.is_empty() && raw.bytes().all(|byte| byte.is_ascii_digit()));
    let value = raw.parse::<u64>().expect("bounded unsigned pool identity");
    assert_eq!(raw, &value.to_string(), "canonical unsigned pool identity");
    value
}

fn association(checked: CheckResponse) -> (Struct, usize, u64) {
    assert_eq!(checked.status.expect("authorization status").code, 0);
    let metadata = checked.dynamic_metadata.expect("native association");
    assert!(matches!(
        metadata.fields.get("version").and_then(|value| value.kind.as_ref()),
        Some(Kind::NumberValue(value)) if *value == 1.0
    ));
    let lease = match metadata
        .fields
        .get("lease")
        .and_then(|value| value.kind.as_ref())
    {
        Some(Kind::StringValue(value)) => value,
        _ => panic!("native lease is missing"),
    };
    // Do not include an opaque lease in assertion diagnostics.
    assert_eq!(lease.len(), 64, "native lease length");
    assert!(lease
        .bytes()
        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')));
    let slot = usize::try_from(unsigned_field(&metadata, "pool_slot")).unwrap();
    let generation = unsigned_field(&metadata, "pool_generation");
    assert!(slot < 2 && generation > 0, "live two-child pool identity");
    (metadata, slot, generation)
}

#[tokio::test]
async fn two_workers_keep_original_transactions_with_reversed_observer_order() {
    let fixture = Fixture::new();
    let mut pool = match Pool::start(&fixture).await {
        Ok(pool) => pool,
        Err(failure) => {
            assert!(
                failure.existing_count_guard,
                "startup failed outside the existing composite count guard; exit={:?}",
                failure.exit_code
            );
            assert!(!fixture.root.join("pool").exists());
            panic!("existing product admission rejected funded N=2: {EXISTING_COUNT_GUARD}");
        }
    };
    let mut authz = AuthorizationClient::connect(pool.address.clone())
        .await
        .unwrap();
    let mut observer_a = ExternalProcessorClient::connect(pool.address.clone())
        .await
        .unwrap();
    let mut observer_b = ExternalProcessorClient::connect(pool.address.clone())
        .await
        .unwrap();

    let (a, slot_a, generation_a) = association(authorize(&mut authz, "pool-marker-a", true).await);
    let (b, slot_b, generation_b) = association(authorize(&mut authz, "pool-marker-b", true).await);
    assert_ne!(
        slot_a, slot_b,
        "both native child owners must execute authorization"
    );
    assert_eq!(
        BTreeSet::from([slot_a, slot_b]),
        BTreeSet::from([0, 1]),
        "both configured slots execute"
    );
    assert!(generation_a > 0 && generation_b > 0);

    // Authorization arrived A then B. Open B then A on distinct connections;
    // round-robin observer dispatch would send B's lease to the wrong owner.
    let (sender_b, mut replies_b) = open(&mut observer_b, b).await;
    assert!(matches!(
        receive(&mut replies_b).await.unwrap().response,
        Some(processing_response::Response::ResponseHeaders(_))
    ));
    let (sender_a, mut replies_a) = open(&mut observer_a, a).await;
    assert!(matches!(
        receive(&mut replies_a).await.unwrap().response,
        Some(processing_response::Response::ResponseHeaders(_))
    ));
    sender_a
        .send(body(b"phase4 continuity marker"))
        .await
        .unwrap();
    sender_b.send(body(b"ordinary response")).await.unwrap();
    for replies in [&mut replies_b, &mut replies_a] {
        assert!(matches!(
            receive(replies).await.unwrap().response,
            Some(processing_response::Response::ResponseBody(_))
        ));
        assert!(receive(replies).await.is_none());
    }
    drop((sender_a, sender_b, replies_a, replies_b));

    // The negative marker control proves the P3 rule is live, rather than
    // merely observing a permissive response path on two idle processes.
    let (control, control_slot, _) =
        association(authorize(&mut authz, "pool-p3-control", false).await);
    let (control_sender, mut control_replies) = open(&mut observer_a, control).await;
    assert!(matches!(
        receive(&mut control_replies).await.unwrap().response,
        Some(processing_response::Response::ImmediateResponse(deny))
            if deny.status.unwrap().code == 403
    ));
    assert!(receive(&mut control_replies).await.is_none());
    drop((
        control_sender,
        control_replies,
        observer_a,
        observer_b,
        authz,
    ));
    pool.stop().await;

    let partitions = fixture.partitions(&pool);
    for (id, slot) in [
        ("pool-marker-a", slot_a),
        ("pool-marker-b", slot_b),
        ("pool-p3-control", control_slot),
    ] {
        let owner_slots: BTreeSet<_> = partitions
            .iter()
            .filter(|(_, rows)| rows.iter().any(|row| row["transaction_id"] == id))
            .map(|(slot, _)| *slot)
            .collect();
        assert_eq!(
            owner_slots,
            BTreeSet::from([slot]),
            "one original owner per TX"
        );
        let rows: Vec<_> = partitions[&slot]
            .iter()
            .filter(|row| row["transaction_id"] == id)
            .collect();
        assert!(rows
            .iter()
            .all(|row| row["integration_mode"] == "ext_authz"));
        assert!(rows.iter().any(|row| row["phase"] == "request_headers"));
        assert!(rows.iter().any(|row| row["phase"] == "response_headers"));
        assert_eq!(
            rows.iter()
                .filter(|row| row["event"] == "transaction_cleanup")
                .count(),
            1,
            "exactly one original native cleanup"
        );
    }
    let rows_a = &partitions[&slot_a];
    assert!(rows_a
        .iter()
        .any(|row| row["transaction_id"] == "pool-marker-a"
            && row["phase"] == "response_body"
            && row["rule_id"] == "9304"));
    let rows_b = &partitions[&slot_b];
    assert!(!rows_b
        .iter()
        .any(|row| row["transaction_id"] == "pool-marker-b"
            && (row["rule_id"] == "9303" || row["rule_id"] == "9304")));
    assert!(partitions[&control_slot]
        .iter()
        .any(|row| row["transaction_id"] == "pool-p3-control"
            && row["phase"] == "response_headers"
            && row["rule_id"] == "9303"));
    assert!(!partitions
        .values()
        .flatten()
        .any(|row| row["event"] == "host_action" || row["connection_aborted"] == true));
}

fn expect_failure<T, E>(result: Result<T, E>) -> E {
    match result {
        Ok(_) => panic!("expected RPC failure without exposing response metadata"),
        Err(error) => error,
    }
}

fn set_pool_identity(metadata: &mut Struct, name: &str, value: u64) {
    metadata
        .fields
        .get_mut(name)
        .expect("pool identity field")
        .kind = Some(Kind::StringValue(value.to_string()));
}

async fn reject_association(
    observer: &mut ExternalProcessorClient<tonic::transport::Channel>,
    metadata: Struct,
) {
    let (sender, mut replies) = open(observer, metadata).await;
    assert_eq!(
        expect_failure(fixture::receive_result(&mut replies).await).code(),
        tonic::Code::FailedPrecondition,
        "invalid association must not search for or consume another owner"
    );
    drop((sender, replies));
}

async fn finish_response(
    sender: tokio::sync::mpsc::Sender<
        envoy_types::pb::envoy::service::ext_proc::v3::ProcessingRequest,
    >,
    mut replies: tonic::Streaming<
        envoy_types::pb::envoy::service::ext_proc::v3::ProcessingResponse,
    >,
    payload: &[u8],
) {
    sender.send(body(payload)).await.unwrap();
    assert!(matches!(
        receive(&mut replies).await.unwrap().response,
        Some(processing_response::Response::ResponseBody(_))
    ));
    assert!(receive(&mut replies).await.is_none());
}

fn assert_original_transactions(
    partitions: &std::collections::BTreeMap<usize, Vec<serde_json::Value>>,
    expected: &[(&str, usize)],
) {
    let actual_ids: BTreeSet<_> = partitions
        .values()
        .flatten()
        .filter_map(|row| row["transaction_id"].as_str())
        .filter(|id| !id.is_empty())
        .collect();
    assert_eq!(
        actual_ids,
        expected.iter().map(|(id, _)| *id).collect::<BTreeSet<_>>(),
        "rejected attempts must not create additional native transactions"
    );
    for &(id, owner) in expected {
        let slots: BTreeSet<_> = partitions
            .iter()
            .filter(|(_, rows)| rows.iter().any(|row| row["transaction_id"] == id))
            .map(|(slot, _)| *slot)
            .collect();
        assert_eq!(slots, BTreeSet::from([owner]), "one original child per TX");
        let rows: Vec<_> = partitions[&owner]
            .iter()
            .filter(|row| row["transaction_id"] == id)
            .collect();
        assert!(rows
            .iter()
            .all(|row| row["integration_mode"] == "ext_authz"));
        assert!(rows.iter().any(|row| row["phase"] == "request_headers"));
        assert!(rows.iter().any(|row| row["phase"] == "response_headers"));
        let cleanup: Vec<_> = rows
            .iter()
            .filter(|row| row["event"] == "transaction_cleanup")
            .collect();
        assert_eq!(cleanup.len(), 1, "exactly one original native cleanup");
        assert_eq!(cleanup[0]["cleanup_reason"], "normal");
    }
    assert!(!partitions
        .values()
        .flatten()
        .any(|row| row["event"] == "host_action" || row["connection_aborted"] == true));
}

#[tokio::test]
async fn rejected_pool_associations_preserve_the_original_single_claim_and_transaction() {
    let fixture = Fixture::new();
    let mut pool = Pool::start(&fixture)
        .await
        .unwrap_or_else(|_| panic!("funded two-child composite startup"));
    let mut authz = AuthorizationClient::connect(pool.address.clone())
        .await
        .unwrap();
    let mut observer = ExternalProcessorClient::connect(pool.address.clone())
        .await
        .unwrap();
    let (a, slot_a, generation_a) = association(authorize(&mut authz, "pool-route-a", true).await);
    let (b, slot_b, generation_b) = association(authorize(&mut authz, "pool-route-b", true).await);
    assert_ne!(slot_a, slot_b, "two genuine native owners");

    let mut missing_slot = a.clone();
    missing_slot.fields.remove("pool_slot");
    reject_association(&mut observer, missing_slot).await;
    let mut missing_generation = a.clone();
    missing_generation.fields.remove("pool_generation");
    reject_association(&mut observer, missing_generation).await;
    let mut stale = a.clone();
    set_pool_identity(
        &mut stale,
        "pool_generation",
        generation_a.checked_add(1).expect("non-current generation"),
    );
    reject_association(&mut observer, stale).await;
    let mut wrong_owner = a.clone();
    set_pool_identity(
        &mut wrong_owner,
        "pool_slot",
        u64::try_from(slot_b).unwrap(),
    );
    set_pool_identity(&mut wrong_owner, "pool_generation", generation_b);
    reject_association(&mut observer, wrong_owner).await;

    // Every invalid association left A's original P1-marked native TX pending.
    let (sender_a, mut replies_a) = open(&mut observer, a.clone()).await;
    assert!(matches!(
        receive(&mut replies_a).await.unwrap().response,
        Some(processing_response::Response::ResponseHeaders(_))
    ));
    finish_response(sender_a, replies_a, b"phase4 continuity marker").await;
    fixture.wait_cleanup("pool-route-a").await;
    // Reject the replay with free transport capacity; Ai=1 must not mask
    // the consumed native association with an unrelated admission error.
    reject_association(&mut observer, a).await;
    let (sender_b, mut replies_b) = open(&mut observer, b).await;
    assert!(matches!(
        receive(&mut replies_b).await.unwrap().response,
        Some(processing_response::Response::ResponseHeaders(_))
    ));
    finish_response(sender_b, replies_b, b"ordinary response").await;
    drop((observer, authz));
    pool.stop().await;

    let partitions = fixture.partitions(&pool);
    assert_original_transactions(
        &partitions,
        &[("pool-route-a", slot_a), ("pool-route-b", slot_b)],
    );
    assert!(partitions[&slot_a].iter().any(|row| {
        row["transaction_id"] == "pool-route-a"
            && row["phase"] == "response_body"
            && row["rule_id"] == "9304"
    }));
    assert!(!partitions
        .values()
        .flatten()
        .any(|row| row["rule_id"] == "9303"));
}

async fn exhausted_without_native_cleanup(
    fixture: &Fixture,
    authz: &mut AuthorizationClient<tonic::transport::Channel>,
    id: &str,
) {
    let error = expect_failure(fixture::authorize_result(authz, id, true).await);
    assert_eq!(error.code(), tonic::Code::ResourceExhausted);
    assert_eq!(
        error.message(),
        "Envoy authorization stream limit reached",
        "refusal must come from the child's native transaction admission"
    );
    let events = fixture.events();
    assert!(!events.iter().any(|row| row["transaction_id"] == id));
    assert!(
        !events.iter().any(|row| {
            (row["transaction_id"] == "pool-capacity-a"
                || row["transaction_id"] == "pool-capacity-b")
                && row["event"] == "transaction_cleanup"
        }),
        "pending/claimed native permits outlive unary/header completion"
    );
}

#[tokio::test]
async fn two_worker_capacity_stays_held_until_original_native_cleanup() {
    // Native N=P=T=2; transport A=4/B=40MiB leaves a unary slot per owner.
    let fixture = Fixture::new();
    let mut pool = Pool::start_with_limits(&fixture, 4, 40 * 1024 * 1024)
        .await
        .unwrap_or_else(|_| panic!("funded two-child composite startup"));
    let mut authz = AuthorizationClient::connect(pool.address.clone())
        .await
        .unwrap();
    let mut observer = ExternalProcessorClient::connect(pool.address.clone())
        .await
        .unwrap();
    let (a, slot_a, _) = association(authorize(&mut authz, "pool-capacity-a", true).await);
    let (b, slot_b, _) = association(authorize(&mut authz, "pool-capacity-b", true).await);
    assert_ne!(slot_a, slot_b);

    // Unary RPC EOF did not free the pending native transactions.
    exhausted_without_native_cleanup(&fixture, &mut authz, "pending-full").await;
    let (sender_a, mut replies_a) = open(&mut observer, a).await;
    assert!(matches!(
        receive(&mut replies_a).await.unwrap().response,
        Some(processing_response::Response::ResponseHeaders(_))
    ));
    // Distinct requests cover both round-robin slots without retrying a request.
    exhausted_without_native_cleanup(&fixture, &mut authz, "mixed-full-a").await;
    exhausted_without_native_cleanup(&fixture, &mut authz, "mixed-full-b").await;
    let (sender_b, mut replies_b) = open(&mut observer, b).await;
    assert!(matches!(
        receive(&mut replies_b).await.unwrap().response,
        Some(processing_response::Response::ResponseHeaders(_))
    ));
    exhausted_without_native_cleanup(&fixture, &mut authz, "claimed-full").await;

    finish_response(sender_a, replies_a, b"ordinary response a").await;
    finish_response(sender_b, replies_b, b"ordinary response b").await;
    fixture.wait_cleanup("pool-capacity-a").await;
    fixture.wait_cleanup("pool-capacity-b").await;
    let cleanup = fixture.events();
    for id in ["pool-capacity-a", "pool-capacity-b"] {
        assert_eq!(
            cleanup
                .iter()
                .filter(|row| {
                    row["transaction_id"] == id
                        && row["event"] == "transaction_cleanup"
                        && row["cleanup_reason"] == "normal"
                })
                .count(),
            1,
            "capacity recovery follows actual normal native cleanup"
        );
    }
    let (recovered, recovered_slot, _) =
        association(authorize(&mut authz, "pool-capacity-recovered", true).await);
    let (sender, mut replies) = open(&mut observer, recovered).await;
    assert!(matches!(
        receive(&mut replies).await.unwrap().response,
        Some(processing_response::Response::ResponseHeaders(_))
    ));
    finish_response(sender, replies, b"ordinary recovered response").await;
    drop((observer, authz));
    pool.stop().await;

    let partitions = fixture.partitions(&pool);
    assert_original_transactions(
        &partitions,
        &[
            ("pool-capacity-a", slot_a),
            ("pool-capacity-b", slot_b),
            ("pool-capacity-recovered", recovered_slot),
        ],
    );
}
