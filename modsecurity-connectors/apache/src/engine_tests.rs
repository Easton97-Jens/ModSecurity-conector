// SPDX-License-Identifier: Apache-2.0
//! Original native transactions stay on one owner while frontend threads move.

use crate::{
    config::{RuleSource, ServerPolicy},
    engine::{self, Client, Configuration, Owner, ServerSpec, Transaction},
};
use modsecurity_core::{
    decision::DecisionKind,
    decision_action::DecisionAction,
    headers::Header,
    request::{Endpoint, Request},
    response::Response,
    runtime::connector_runtime::{HostAction, PreparedEvents},
};
use std::{collections::BTreeMap, fs, os::unix::fs::DirBuilderExt, sync::Barrier, thread};

#[test]
fn frontend_threads_share_one_owner_and_resume_original_native_transactions() {
    let _serial = engine::NATIVE_TEST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let path = std::env::temp_dir().join(format!("apache-actor-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
    let events_path = path.join("events.jsonl");
    let policy = ServerPolicy {
        enable: Some(true),
        rules: vec![RuleSource::Inline(concat!(
            "SecRuleEngine On\nSecRequestBodyAccess On\nSecResponseBodyAccess On\n",
            "SecResponseBodyMimeType text/plain\n",
            "SecRule REQUEST_HEADERS:X-Actor \"@streq deny\" \"id:992901,phase:1,deny,status:403\"\n"
        ).into())],
        phase4_log_path: Some(events_path.to_str().unwrap().into()), ..Default::default()
    };
    let events = PreparedEvents::open(&policy.runtime_configuration().unwrap()).unwrap();
    engine::validate_fragment(&policy.rules).unwrap();
    let configuration = Configuration {
        servers: vec![ServerSpec {
            id: 1,
            policy: policy.clone(),
            events: BTreeMap::from([(policy.phase4_log_path.clone(), events)]),
        }],
        fragments: Vec::new(),
    };
    engine::validate_configuration(configuration.clone()).unwrap();
    let mut owner = Owner::start(configuration, || 1).unwrap();
    let client: Client = owner.client();
    assert_eq!(client.owner_tid(), 1);
    assert_ne!(client.owner_thread(), thread::current().id());
    let barrier = Barrier::new(2);
    thread::scope(|scope| {
        for marker in ["allow", "deny"] {
            let (client, policy, barrier) = (client.clone(), policy.clone(), &barrier);
            scope.spawn(move || {
                assert_ne!(client.owner_thread(), thread::current().id());
                let headers = [
                    Header {
                        name: b"Host",
                        value: Some(b"example.test"),
                    },
                    Header {
                        name: b"X-Actor",
                        value: Some(marker.as_bytes()),
                    },
                ];
                let request = Request {
                    method: Some("GET"),
                    uri: Some(b"/original"),
                    http_version: Some(b"HTTP/1.1"),
                    hostname: Some(b"example.test"),
                    client: Endpoint {
                        address: Some("192.0.2.1"),
                        port: 4321,
                    },
                    server: Endpoint {
                        address: Some("192.0.2.2"),
                        port: 80,
                    },
                    headers: &headers,
                    ..Request::new()
                };
                barrier.wait();
                let (mut transaction, decision): (Transaction, _) = client
                    .begin(
                        1,
                        policy,
                        Vec::new(),
                        &request,
                        &format!("actor-{marker}"),
                        Some("apache-actor-test"),
                        0,
                    )
                    .unwrap();
                assert_eq!(transaction.identity(), format!("actor-{marker}"));
                assert_eq!(
                    decision.view().kind,
                    if marker == "deny" {
                        DecisionKind::Deny
                    } else {
                        DecisionKind::Allow
                    }
                );
                // Event output/cleanup may resume on a different Apache thread.
                thread::spawn(move || {
                    if marker == "allow" {
                        transaction
                            .append_request_body(b"original-request")
                            .unwrap();
                        assert_eq!(
                            transaction.finish_request_body().unwrap().view().kind,
                            DecisionKind::Allow
                        );
                        let response_headers = [Header {
                            name: b"Content-Type",
                            value: Some(b"text/plain"),
                        }];
                        transaction
                            .process_response_headers(&Response {
                                status: 200,
                                http_version: Some(b"HTTP/1.1"),
                                headers: &response_headers,
                                body: modsecurity_core::request::Bytes::EMPTY,
                            })
                            .unwrap();
                        transaction
                            .append_response_body(b"original-response")
                            .unwrap();
                        transaction.set_response_commit_state(true, true).unwrap();
                        let completed = transaction.finish_response_body().unwrap();
                        assert_eq!(completed.view().kind, DecisionKind::Allow);
                        assert!(!transaction
                            .can_continue_committed_safe_response(&completed)
                            .unwrap());
                    } else {
                        transaction
                            .record_host_action(
                                &decision,
                                HostAction {
                                    actual_action: DecisionAction::Deny,
                                    visible_http_status: 403,
                                    transport_result: "http_status",
                                    connection_aborted: false,
                                },
                            )
                            .unwrap();
                    }
                    transaction.finish().unwrap();
                    transaction.finish().unwrap();
                    // A stale APR handle cannot mutate the original transaction.
                    assert!(transaction.fail().is_err());
                    assert!(transaction.cancel().is_err());
                    assert!(transaction
                        .record_safe_response_continuation(&decision, 200, false)
                        .is_err());
                })
                .join()
                .unwrap();
            });
        }
    });
    owner.shutdown().unwrap();
    let rows = fs::read_to_string(&events_path).unwrap();
    assert_eq!(
        rows.lines()
            .filter(|row| row.contains("\"event\":\"transaction_cleanup\""))
            .count(),
        2
    );
    assert_eq!(
        rows.lines()
            .filter(|row| row.contains("\"cleanup_reason\":\"normal\""))
            .count(),
        2
    );
    drop(client);
    fs::remove_dir_all(path).unwrap();
}
