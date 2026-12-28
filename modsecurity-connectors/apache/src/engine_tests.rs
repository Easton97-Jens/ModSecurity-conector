// SPDX-License-Identifier: Apache-2.0
//! Original native transactions stay on one owner while frontend threads move.

use crate::{config::{RuleSource, ServerPolicy}, engine::{Configuration, Owner, ServerSpec}};
use modsecurity_core::{
    decision::DecisionKind, headers::Header, request::{Endpoint, Request}, response::Response,
    runtime::connector_runtime::PreparedEvents,
};
use std::{collections::BTreeMap, fs, os::unix::fs::DirBuilderExt, sync::Barrier, thread};

#[test]
fn frontend_threads_share_one_owner_and_resume_original_native_transactions() {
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
    let mut owner = Owner::start(Configuration {
        servers: vec![ServerSpec { id: 1, policy: policy.clone(),
            events: BTreeMap::from([(policy.phase4_log_path.clone(), events)]) }], fragments: Vec::new(),
    }, || 1).unwrap();
    let client = owner.client();
    assert_ne!(client.owner_thread(), thread::current().id());
    let barrier = Barrier::new(2);
    thread::scope(|scope| {
        for marker in ["allow", "deny"] {
            let (client, policy, barrier) = (client.clone(), policy.clone(), &barrier);
            scope.spawn(move || {
                assert_ne!(client.owner_thread(), thread::current().id());
                let headers = [Header { name: b"Host", value: Some(b"example.test") },
                    Header { name: b"X-Actor", value: Some(marker.as_bytes()) }];
                let request = Request { method: Some("GET"), uri: Some(b"/original"),
                    http_version: Some(b"HTTP/1.1"), hostname: Some(b"example.test"),
                    client: Endpoint { address: Some("192.0.2.1"), port: 4321 },
                    server: Endpoint { address: Some("192.0.2.2"), port: 80 },
                    headers: &headers, ..Request::new() };
                barrier.wait();
                let (mut transaction, decision) = client.begin(1, policy, Vec::new(), &request,
                    &format!("actor-{marker}"), None, 0).unwrap();
                assert_eq!(decision.view().kind,
                    if marker == "deny" { DecisionKind::Deny } else { DecisionKind::Allow });
                // Event output/cleanup may resume on a different Apache thread.
                thread::spawn(move || {
                    if marker == "allow" {
                        assert_eq!(transaction.finish_request_body().unwrap().view().kind, DecisionKind::Allow);
                        let response_headers = [Header { name: b"Content-Type", value: Some(b"text/plain") }];
                        transaction.process_response_headers(&Response { status: 200,
                            http_version: Some(b"HTTP/1.1"), headers: &response_headers,
                            body: modsecurity_core::request::Bytes::EMPTY }).unwrap();
                        transaction.append_response_body(b"original-response").unwrap();
                        assert_eq!(transaction.finish_response_body().unwrap().view().kind, DecisionKind::Allow);
                    }
                    transaction.finish().unwrap();
                    transaction.finish().unwrap();
                }).join().unwrap();
            });
        }
    });
    owner.shutdown().unwrap();
    let rows = fs::read_to_string(&events_path).unwrap();
    assert_eq!(rows.lines().filter(|row| row.contains("\"event\":\"transaction_cleanup\"")).count(), 2);
    assert_eq!(rows.lines().filter(|row| row.contains("\"cleanup_reason\":\"normal\"")).count(), 2);
    drop(client);
    fs::remove_dir_all(path).unwrap();
}
