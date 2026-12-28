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

/// Reproduce the actual host's master validation separately from child startup.
#[test]
fn five_host_servers_and_scopes_prepare_before_child_owner_start() {
    let _serial = engine::NATIVE_TEST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let path = std::env::temp_dir().join(format!("apache-multi-vhost-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
    fs::create_dir(path.join("audit")).unwrap();
    let primary = path.join("rules.conf");
    fs::write(&primary, r###"# Canonical connector-neutral No-CRS verification rules.
#
# This file intentionally contains no CRS include and no payload logging.  The
# reserved 1100000-1100999 range belongs to the framework baseline.  A host
# runner may exercise only the rules supported by its declared capabilities;
# loading a rule does not by itself verify the matching host phase.

SecRuleEngine On
SecRequestBodyAccess On
SecResponseBodyAccess On
SecResponseBodyMimeType text/plain text/html application/json

# Native core probe compatibility: keep this exact header/value/ID contract.
SecRule REQUEST_HEADERS:X-Modsec-Smoke "@streq block" \
    "id:1100001,phase:1,deny,status:403,log,t:none,msg:'no-crs phase-1 deny'"

SecRule REQUEST_HEADERS:X-Modsec-Smoke "@streq alternative-status" \
    "id:1100002,phase:1,deny,status:429,log,t:none,msg:'no-crs phase-1 alternative status'"

SecRule REQUEST_HEADERS:X-Modsec-Transaction-Id "@rx ^[A-Za-z0-9._:-]{1,128}$" \
    "id:1100003,phase:1,pass,log,t:none,msg:'no-crs transaction-id metadata'"

SecRule REQUEST_BODY "@contains no-crs-request-body-marker" \
    "id:1100101,phase:2,deny,status:403,log,t:none,msg:'no-crs phase-2 deny'"

SecRule RESPONSE_HEADERS:X-Modsec-Upstream "@streq block" \
    "id:1100201,phase:3,deny,status:403,log,t:none,msg:'no-crs phase-3 intervention probe'"

SecRule RESPONSE_HEADERS:X-Modsec-Upstream "@streq redirect" \
    "id:1100202,phase:3,redirect:'https://no-crs.invalid/phase3-redirect',status:302,log,t:none,msg:'no-crs phase-3 redirect probe'"

SecRule RESPONSE_BODY "@contains no-crs-response-body-marker" \
    "id:1100301,phase:4,deny,status:403,log,t:none,msg:'no-crs phase-4 intervention probe'"

# A non-disruptive body-only witness proves Phase-4 inspection for allow controls.
SecRule RESPONSE_BODY "@contains no-crs-phase4-exec-sentinel" \
    "id:1100399,phase:4,pass,log,t:none,msg:'no-crs phase-4 execution sentinel'"

SecRule REQUEST_HEADERS:X-Modsec-Smoke "@streq redirect" \
    "id:1100401,phase:1,redirect:'https://no-crs.invalid/redirect',status:302,log,t:none,msg:'no-crs redirect'"

SecRule REQUEST_HEADERS:X-Modsec-Smoke "@streq log-only" \
    "id:1100402,phase:1,pass,log,t:none,msg:'no-crs log-only'"

SecRule REQUEST_HEADERS:X-Modsec-Smoke "@streq drop" \
    "id:1100403,phase:1,drop,log,t:none,msg:'no-crs drop or abort'"
SecRuleEngine On
SecAuditEngine RelevantOnly
SecAuditLogType Serial
SecAuditLogParts ABHZ
SecAuditLog "@STATE@/audit.log"
SecAuditLogStorageDir "@STATE@/audit"
"###.replace("@STATE@", path.to_str().unwrap())).unwrap();
    let directory = path.join("directory-rules.conf");
    fs::write(
        &directory,
        r###"SecRule REQUEST_HEADERS:X-Directory "@streq block" "id:992101,phase:1,deny,status:406"
SecRule ARGS:marker "@streq directory-block" "id:992102,phase:2,deny,status:406"
SecRule RESPONSE_BODY "@contains directory-phase-4" "id:992103,phase:4,deny,status:406"
"###,
    )
    .unwrap();
    let main_events = path.join("events.jsonl").to_str().unwrap().to_owned();
    let scope_events = path
        .join("scoped-events.jsonl")
        .to_str()
        .unwrap()
        .to_owned();
    let base = ServerPolicy {
        enable: Some(true),
        rules: vec![RuleSource::File(primary.to_str().unwrap().into())],
        phase4_mode: Some(modsecurity_core::options::Phase4Mode::Safe),
        phase4_log_path: Some(main_events),
        event_run_id: Some("apache-multi-vhost".into()),
        ..Default::default()
    };
    let fragments = vec![
            engine::Fragment {
                id: 101,
                rules: vec![RuleSource::File(directory.to_str().unwrap().into())],
            },
            engine::Fragment {
                id: 102,
                rules: vec![RuleSource::Inline(
                    "SecRule REQUEST_HEADERS:X-Location \"@streq block\" \"id:992201,phase:1,deny,status:409\"".into(),
                )],
            },
        ];
    let mut configuration = None;
    // Apache reparses both scoped sources before each of two master passes.
    // These are native lifecycle checks; actual host merge IDs need host proof.
    for cycle in 0..2 {
        drop(configuration.take());
        for fragment in &fragments {
            assert!(
                engine::validate_fragment(&fragment.rules).is_ok(),
                "both scoped sources must parse before master pass {cycle}"
            );
        }
        let mut servers = Vec::new();
        for slot in 1..=5 {
            let mut policy = base.clone();
            match slot {
                3 => policy.phase4_mode = Some(modsecurity_core::options::Phase4Mode::Strict),
                4 => policy.phase4_mode = Some(modsecurity_core::options::Phase4Mode::Off),
                5 => policy.enable = Some(false),
                _ => {}
            }
            // Static global Directory/Location scopes can enable an Off vhost,
            // so both destinations are opened before privilege drop as in the hook.
            let mut event_policy = policy.clone();
            event_policy.enable = Some(true);
            let primary_events =
                PreparedEvents::open(&event_policy.runtime_configuration().unwrap()).unwrap();
            event_policy.phase4_log_path = Some(scope_events.clone());
            let directory_events =
                PreparedEvents::open(&event_policy.runtime_configuration().unwrap()).unwrap();
            servers.push(ServerSpec {
                id: cycle * 5 + slot,
                events: BTreeMap::from([
                    (policy.phase4_log_path.clone(), primary_events),
                    (Some(scope_events.clone()), directory_events),
                ]),
                policy,
            });
        }
        let prepared = Configuration {
            servers,
            fragments: fragments.clone(),
        };
        assert!(
            engine::validate_configuration(prepared.clone()).is_ok(),
            "native master preparation must succeed after parsing pass {cycle}"
        );
        configuration = Some(prepared);
    }
    let mut owner = Owner::start(configuration.unwrap(), || 1)
        .expect("child owner preparation is separate from both master passes");
    owner.shutdown().unwrap();
    for destination in ["events.jsonl", "scoped-events.jsonl"] {
        assert_eq!(fs::read(path.join(destination)).unwrap(), b"");
    }
    fs::remove_dir_all(path).unwrap();
}
