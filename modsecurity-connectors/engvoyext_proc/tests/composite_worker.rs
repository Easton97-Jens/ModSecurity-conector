// SPDX-License-Identifier: Apache-2.0
//! Actual SDK/process checks for the explicitly selected singleton composite.
#![cfg(all(target_os = "linux", feature = "native-engine"))]
#![forbid(unsafe_code)]

#[path = "composite_worker/fixture.rs"]
mod fixture;
use envoy_types::pb::{
    envoy::service::{
        auth::v3::{authorization_client::AuthorizationClient, check_response, CheckRequest},
        ext_proc::v3::{
            external_processor_client::ExternalProcessorClient, processing_request,
            processing_response, HttpBody, ProcessingRequest,
        },
    },
    google::protobuf::Struct,
};
use fixture::*;
use std::{fs, time::Duration};
use tokio::{sync::mpsc, time::timeout};
use tokio_stream::wrappers::ReceiverStream;
use tonic::Code;

// Success values can contain native lease metadata. Avoid Debug<T> in the
// unexpected-success diagnostic while preserving every expected error check.
fn expect_failure<T, E>(result: Result<T, E>) -> E {
    match result {
        Ok(_) => panic!("expected RPC/task failure"),
        Err(error) => error,
    }
}

#[tokio::test]
async fn singleton_process_keeps_original_authorization_transaction_through_response() {
    let fixture = Fixture::new();
    let mut service = Running::start(&fixture).await;
    let mut authz = AuthorizationClient::connect(service.address.clone())
        .await
        .unwrap();
    let mut observer = ExternalProcessorClient::connect(service.address.clone())
        .await
        .unwrap();
    let checked = authz
        .check(authorization_request("isolated-composite"))
        .await
        .unwrap()
        .into_inner();
    assert_eq!(checked.status.unwrap().code, 0);
    let (sender, receiver) = mpsc::channel(1);
    sender
        .send(response(checked.dynamic_metadata.unwrap(), true))
        .await
        .unwrap();
    let mut replies = observer
        .process(ReceiverStream::new(receiver))
        .await
        .unwrap()
        .into_inner();
    assert!(matches!(
        replies.message().await.unwrap().unwrap().response,
        Some(processing_response::Response::ResponseHeaders(_))
    ));
    assert!(replies.message().await.unwrap().is_none());
    drop((sender, replies, observer, authz));
    service.stop().await;
    let rows = fixture.events();
    assert_eq!(rows.len(), 5);
    assert!(rows
        .iter()
        .all(|row| row["transaction_id"] == "isolated-composite"
            && row["integration_mode"] == "ext_authz"));
    assert_eq!(
        rows.iter()
            .filter(|row| row["event"] == "transaction_cleanup")
            .count(),
        1
    );
    assert_eq!(rows.last().unwrap()["cleanup_reason"], "normal");
}

#[tokio::test]
async fn native_pending_and_claimed_capacity_remain_held_independently_of_rpc_completion() {
    let fixture = Fixture::new();
    fixture.configure(
        "",
        "response_companion_pending_limit=1\nresponse_companion_total_limit=1",
    );
    let mut command = fixture.command();
    command.env("ENGVOYEXT_PROC_MAX_ACTIVE_STREAMS", "2");
    let mut service = Running::start_command(command).await;
    let mut authz = AuthorizationClient::connect(service.address.clone())
        .await
        .unwrap();
    let mut observer = ExternalProcessorClient::connect(service.address.clone())
        .await
        .unwrap();
    let association = allow(&mut authz, "native-capacity").await;
    assert_eq!(
        expect_failure(authz.check(authorization_request("pending-full")).await).code(),
        Code::ResourceExhausted
    );
    let (bad_sender, mut bad) = open(&mut observer, Struct::default(), true).await;
    assert_eq!(
        expect_failure(bad.message().await).code(),
        Code::FailedPrecondition
    );
    drop((bad_sender, bad));
    let (sender, mut replies) = open(&mut observer, association.clone(), false).await;
    assert!(replies.message().await.unwrap().is_some());
    let (replay_sender, mut replay) = open(&mut observer, association, true).await;
    assert_eq!(
        expect_failure(replay.message().await).code(),
        Code::FailedPrecondition
    );
    drop((replay_sender, replay));
    assert_eq!(
        expect_failure(authz.check(authorization_request("claimed-full")).await).code(),
        Code::ResourceExhausted
    );
    let mut body = HttpBody::default();
    body.body = b"original response".to_vec();
    body.end_of_stream = true;
    let mut request = ProcessingRequest::default();
    request.request = Some(processing_request::Request::ResponseBody(body));
    sender.send(request).await.unwrap();
    assert!(matches!(
        replies.message().await.unwrap().unwrap().response,
        Some(processing_response::Response::ResponseBody(_))
    ));
    assert!(replies.message().await.unwrap().is_none());
    complete(&mut observer, allow(&mut authz, "capacity-recovered").await).await;
    drop((sender, replies, observer, authz));
    service.stop().await;
    let rows = fixture.events();
    assert_eq!(
        rows.iter()
            .filter(|row| row["event"] == "transaction_cleanup")
            .count(),
        2
    );
    assert!(!rows
        .iter()
        .any(|row| row["transaction_id"] == "pending-full"
            || row["transaction_id"] == "claimed-full"));
    assert!(rows
        .iter()
        .filter(|row| row["event"] == "transaction_cleanup")
        .all(|row| row["cleanup_reason"] == "normal"));
}

#[tokio::test]
async fn unclaimed_handoff_expires_in_native_owner_and_releases_capacity_once() {
    let fixture = Fixture::new();
    fixture.configure("", "response_companion_ttl=1000\nresponse_companion_pending_limit=1\nresponse_companion_total_limit=1");
    let mut service = Running::start(&fixture).await;
    let mut authz = AuthorizationClient::connect(service.address.clone())
        .await
        .unwrap();
    let mut observer = ExternalProcessorClient::connect(service.address.clone())
        .await
        .unwrap();
    let expired = allow(&mut authz, "unclaimed-native").await;
    assert_eq!(
        expect_failure(authz.check(authorization_request("native-full")).await).code(),
        Code::ResourceExhausted
    );
    wait_cleanup(&fixture, "unclaimed-native").await;
    let (sender, mut replies) = open(&mut observer, expired, true).await;
    assert_eq!(
        expect_failure(replies.message().await).code(),
        Code::FailedPrecondition
    );
    drop((sender, replies));
    complete(&mut observer, allow(&mut authz, "ttl-recovered").await).await;
    drop((observer, authz));
    service.stop().await;
    let rows = fixture.events();
    assert_eq!(
        rows.iter()
            .filter(|row| row["transaction_id"] == "unclaimed-native"
                && row["event"] == "transaction_cleanup")
            .count(),
        1
    );
    assert!(
        rows.iter()
            .any(|row| row["transaction_id"] == "unclaimed-native"
                && row["event"] == "engine_timeout")
    );
    assert!(!rows
        .iter()
        .any(|row| row["transaction_id"] == "native-full"));
}

#[tokio::test]
async fn isolated_authorization_preserves_phase1_and_phase2_denials_and_recovers() {
    let fixture = Fixture::new();
    fixture.configure("SecRule REQUEST_HEADERS:X-Deny \"@streq deny\" \"id:9201,phase:1,deny,status:403\"\nSecRule ARGS_POST:probe \"@streq blocked\" \"id:9202,phase:2,deny,status:403\"", "");
    let mut service = Running::start(&fixture).await;
    let mut authz = AuthorizationClient::connect(service.address.clone())
        .await
        .unwrap();
    let mut observer = ExternalProcessorClient::connect(service.address.clone())
        .await
        .unwrap();
    for (id, phase) in [("phase1-native", 1), ("phase2-native", 2)] {
        let mut request = authorization_request(id);
        let http = request
            .attributes
            .as_mut()
            .unwrap()
            .request
            .as_mut()
            .unwrap()
            .http
            .as_mut()
            .unwrap();
        if phase == 1 {
            http.headers.insert("x-deny".into(), "deny".into());
        } else {
            http.method = "POST".into();
            http.raw_body = b"probe=blocked".to_vec();
            http.headers.insert(
                "content-type".into(),
                "application/x-www-form-urlencoded".into(),
            );
            http.headers.insert("content-length".into(), "13".into());
        }
        let checked = authz.check(request).await.unwrap().into_inner();
        assert_eq!(checked.status.unwrap().code, 7);
        assert!(
            matches!(checked.http_response,Some(check_response::HttpResponse::DeniedResponse(denied)) if denied.status.unwrap().code==403)
        );
        assert!(!checked
            .dynamic_metadata
            .unwrap()
            .fields
            .contains_key("lease"));
        wait_cleanup(&fixture, id).await;
    }
    complete(&mut observer, allow(&mut authz, "deny-recovered").await).await;
    drop((observer, authz));
    service.stop().await;
    let rows = fixture.events();
    for (id, phase) in [
        ("phase1-native", "request_headers"),
        ("phase2-native", "request_body"),
    ] {
        assert!(rows.iter().any(|row| row["transaction_id"] == id
            && row["phase"] == phase
            && row["action"] == "deny"));
        assert_eq!(
            rows.iter()
                .filter(|row| row["transaction_id"] == id && row["event"] == "transaction_cleanup")
                .count(),
            1
        );
    }
}

#[tokio::test]
async fn observer_eof_cancel_and_idle_finish_the_original_transaction_and_recover() {
    for cause in ["eof", "cancel", "idle"] {
        let fixture = Fixture::new();
        let mut command = fixture.command();
        command.env("ENGVOYEXT_PROC_STREAM_IDLE_TIMEOUT_MS", "150");
        let mut service = Running::start_command(command).await;
        let mut authz = AuthorizationClient::connect(service.address.clone())
            .await
            .unwrap();
        let mut observer = ExternalProcessorClient::connect(service.address.clone())
            .await
            .unwrap();
        let (sender, mut replies) =
            open(&mut observer, allow(&mut authz, cause).await, false).await;
        assert!(replies.message().await.unwrap().is_some());
        if cause == "cancel" {
            drop((sender, replies));
        } else {
            if cause == "eof" {
                drop(sender);
            }
            let status = expect_failure(
                timeout(Duration::from_secs(3), replies.message())
                    .await
                    .unwrap(),
            );
            assert_eq!(
                status.code(),
                if cause == "eof" {
                    Code::FailedPrecondition
                } else {
                    Code::DeadlineExceeded
                }
            );
            drop(replies);
        }
        wait_cleanup(&fixture, cause).await;
        complete(&mut observer, allow(&mut authz, "observer-recovered").await).await;
        drop((observer, authz));
        service.stop().await;
        let rows = fixture.events();
        assert_eq!(
            rows.iter()
                .filter(
                    |row| row["transaction_id"] == cause && row["event"] == "transaction_cleanup"
                )
                .count(),
            1
        );
        if cause == "idle" {
            assert!(rows
                .iter()
                .any(|row| row["transaction_id"] == cause && row["event"] == "engine_timeout"));
        }
        if cause == "eof" {
            assert!(rows
                .iter()
                .any(|row| row["transaction_id"] == cause && row["event"] == "protocol_error"));
        }
        assert!(rows.iter().all(
            |row| row["client_disconnected"] == false && row["upstream_disconnected"] == false
        ));
    }
}

#[tokio::test]
async fn composite_http_and_underfunded_worker_counts_reject_before_binding_or_native_start() {
    for selection in ["http", "2", "auto"] {
        let fixture = Fixture::new();
        fixture.configure(
            "",
            "response_companion_pending_limit=1\nresponse_companion_total_limit=1",
        );
        let mut command = fixture.command();
        if selection == "http" {
            command.env("ENGVOYEXT_PROC_AUTHZ_TRANSPORT", "http").env(
                "ENGVOYEXT_PROC_AUTHZ_HTTP_SOCKET",
                fixture.0.join("authorization.sock"),
            );
        } else {
            command
                .env("ENGVOYEXT_PROC_ENGINE_WORKERS", selection)
                .env("ENGVOYEXT_PROC_MAX_ACTIVE_STREAMS", "128");
        }
        let output = timeout(Duration::from_secs(8), command.output())
            .await
            .unwrap()
            .unwrap();
        assert!(!output.status.success());
        let logs = String::from_utf8_lossy(&output.stderr);
        assert!(!logs.contains("spawned pid="));
        assert!(!logs.contains("loaded ModSecurity v"));
        assert!(!fixture.0.join("authorization.sock").exists());
        assert!(!fixture.0.join("pool").exists());
    }
}

#[tokio::test]
async fn failed_or_stalled_composite_child_closes_the_frontend_and_is_reaped_without_fake_cleanup()
{
    for stop_signal in ["-KILL", "-STOP"] {
        let fixture = Fixture::new();
        let mut command = fixture.command();
        command.env("ENGVOYEXT_PROC_WORKER_STALL_MS", "200");
        let mut service = Running::start_command(command).await;
        let mut authz = AuthorizationClient::connect(service.address.clone())
            .await
            .unwrap();
        let _pending = allow(&mut authz, "abnormal-native").await;
        signal(service.worker, stop_signal).await;
        assert!(!timeout(Duration::from_secs(8), service.child.wait())
            .await
            .unwrap()
            .unwrap()
            .success());
        timeout(Duration::from_secs(2), service.logs.take().unwrap())
            .await
            .unwrap()
            .unwrap();
        assert_ne!(
            start_time(service.worker).as_ref(),
            Some(&service.worker_start)
        );
        assert!(!fixture.0.join("pool").exists());
        assert!(!fixture
            .events()
            .iter()
            .any(|row| row["event"] == "transaction_cleanup"));
        drop(authz);
    }
}

#[tokio::test]
async fn cancelled_unary_releases_transport_admission_without_waiting_for_a_stopped_child() {
    let fixture = Fixture::new();
    let mut service = Running::start(&fixture).await;
    let mut authz = AuthorizationClient::connect(service.address.clone())
        .await
        .unwrap();
    let mut pending_client = authz.clone();
    signal(service.worker, "-STOP").await;
    // A deliberately invalid request isolates parent RPC ownership: it cannot
    // create a native transaction even if already queued when the client aborts.
    let pending = tokio::spawn(async move { pending_client.check(CheckRequest::default()).await });
    tokio::time::sleep(Duration::from_millis(40)).await;
    let rejected = expect_failure(
        timeout(
            Duration::from_millis(200),
            authz.check(CheckRequest::default()),
        )
        .await
        .unwrap(),
    );
    assert_eq!(rejected.code(), Code::ResourceExhausted);
    pending.abort();
    assert!(expect_failure(pending.await).is_cancelled());
    signal(service.worker, "-CONT").await;
    tokio::time::sleep(Duration::from_millis(40)).await;
    assert_eq!(
        expect_failure(authz.check(CheckRequest::default()).await).code(),
        Code::InvalidArgument
    );
    assert!(fixture.events().is_empty());
    let mut observer = ExternalProcessorClient::connect(service.address.clone())
        .await
        .unwrap();
    complete(&mut observer, allow(&mut authz, "unary-recovered").await).await;
    drop((observer, authz));
    service.stop().await;
    assert_eq!(
        fixture
            .events()
            .iter()
            .filter(|row| row["event"] == "transaction_cleanup")
            .count(),
        1
    );
}

#[tokio::test]
async fn active_observer_shutdown_cancels_tracked_work_before_reaping_the_child() {
    let fixture = Fixture::new();
    let mut command = fixture.command();
    command.env("ENGVOYEXT_PROC_WORKER_SHUTDOWN_MS", "100");
    let mut service = Running::start_command(command).await;
    let mut authz = AuthorizationClient::connect(service.address.clone())
        .await
        .unwrap();
    let mut observer = ExternalProcessorClient::connect(service.address.clone())
        .await
        .unwrap();
    let (sender, mut replies) = open(
        &mut observer,
        allow(&mut authz, "shutdown-active").await,
        false,
    )
    .await;
    assert!(replies.message().await.unwrap().is_some());
    signal(service.child.id().unwrap(), "-TERM").await;
    assert!(!timeout(Duration::from_secs(5), service.child.wait())
        .await
        .unwrap()
        .unwrap()
        .success());
    timeout(Duration::from_secs(2), service.logs.take().unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_ne!(
        start_time(service.worker).as_ref(),
        Some(&service.worker_start)
    );
    assert!(!fixture.0.join("pool").exists());
    assert_eq!(
        fixture
            .events()
            .iter()
            .filter(|row| row["event"] == "transaction_cleanup")
            .count(),
        1
    );
    drop((sender, replies, observer, authz));
}

#[tokio::test]
async fn phase1_native_tx_marker_survives_into_phase3_and_phase4_rules_on_real_response_body() {
    let fixture = Fixture::new();
    fixture.configure(concat!(
        "SecRule REQUEST_HEADERS:X-Continuity \"@streq seed-original\" \"id:9301,phase:1,pass,nolog,setvar:tx.worker_identity=1\"\n",
        "SecRule &TX:worker_identity \"@eq 0\" \"id:9303,phase:3,deny,status:403\"\n",
        "SecRule TX:worker_identity \"@eq 1\" \"id:9304,phase:4,deny,status:403,chain\"\n",
        "SecRule RESPONSE_BODY \"@contains phase4 continuity marker\"\n"
    ), "");
    let runtime = fixture.0.join("runtime.conf");
    fs::write(
        &runtime,
        fs::read_to_string(&runtime)
            .unwrap()
            .replace("phase4_mode=off", "phase4_mode=safe"),
    )
    .unwrap();
    let mut service = Running::start(&fixture).await;
    let mut authz = AuthorizationClient::connect(service.address.clone())
        .await
        .unwrap();
    let mut observer = ExternalProcessorClient::connect(service.address.clone())
        .await
        .unwrap();
    for (id, seed, body) in [
        ("marker-allow", true, b"ordinary response".as_slice()),
        ("marker-p3-control", false, b"ordinary response".as_slice()),
        ("marker-p4", true, b"phase4 continuity marker".as_slice()),
    ] {
        let mut request = authorization_request(id);
        if seed {
            request
                .attributes
                .as_mut()
                .unwrap()
                .request
                .as_mut()
                .unwrap()
                .http
                .as_mut()
                .unwrap()
                .headers
                .insert("x-continuity".into(), "seed-original".into());
        }
        let checked = authz.check(request).await.unwrap().into_inner();
        assert_eq!(checked.status.unwrap().code, 0);
        let (sender, mut replies) =
            open(&mut observer, checked.dynamic_metadata.unwrap(), false).await;
        let head = replies.message().await.unwrap().unwrap().response.unwrap();
        if seed {
            assert!(matches!(
                head,
                processing_response::Response::ResponseHeaders(_)
            ));
            let mut chunk = HttpBody::default();
            chunk.body = body.to_vec();
            chunk.end_of_stream = true;
            let mut event = ProcessingRequest::default();
            event.request = Some(processing_request::Request::ResponseBody(chunk));
            sender.send(event).await.unwrap();
            // Safe late-rule mode records the native P4 decision and continues;
            // this service fixture does not claim a physical host abort.
            assert!(matches!(
                replies.message().await.unwrap().unwrap().response,
                Some(processing_response::Response::ResponseBody(_))
            ));
        } else {
            assert!(
                matches!(head,processing_response::Response::ImmediateResponse(deny) if deny.status.unwrap().code==403)
            );
        }
        assert!(replies.message().await.unwrap().is_none());
        drop((sender, replies));
    }
    drop((observer, authz));
    service.stop().await;
    let rows = fixture.events();
    for id in ["marker-allow", "marker-p3-control", "marker-p4"] {
        assert_eq!(
            rows.iter()
                .filter(|row| row["transaction_id"] == id && row["event"] == "transaction_cleanup")
                .count(),
            1
        );
    }
    assert!(rows
        .iter()
        .any(|row| row["transaction_id"] == "marker-p3-control"
            && row["phase"] == "response_headers"
            && row["rule_id"] == "9303"));
    assert!(rows.iter().any(|row| row["transaction_id"] == "marker-p4"
        && row["phase"] == "response_body"
        && row["rule_id"] == "9304"));
    assert!(!rows
        .iter()
        .any(|row| row["transaction_id"] == "marker-allow"
            && (row["rule_id"] == "9303" || row["rule_id"] == "9304")));
    assert!(!rows
        .iter()
        .any(|row| row["event"] == "host_action" || row["connection_aborted"] == true));
}
