// SPDX-License-Identifier: Apache-2.0
//! Shared Runtime integration against the actual libModSecurity backend.

use std::fs::{self, DirBuilder};
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use modsecurity_connector_native_engine::{LoadedEngine, NativeOps};
use modsecurity_core::{
    decision::{DecisionKind, OwnedDecision},
    headers::Header,
    request::{Bytes, Endpoint, Request},
    response::Response,
    runtime::connector_runtime::{CompanionRegistry, Runtime},
    transaction_contract::{self, ContractStatus, Profile, PHASE_MASK_ALL},
};

static SERIAL: Mutex<()> = Mutex::new(());

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "msc-native-runtime-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        DirBuilder::new().mode(0o700).create(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

const RULES: &str = concat!(
    "SecRuleEngine On\nSecRequestBodyAccess On\nSecResponseBodyAccess On\n",
    "SecResponseBodyMimeType text/plain\n",
    "SecRule REQUEST_HEADERS:X-Rust-Phase \"@streq 1\" \"id:9001,phase:1,deny,status:403\"\n",
    "SecRule ARGS:marker \"@streq rust-phase-2\" \"id:9002,phase:2,deny,status:403\"\n",
    "SecRule RESPONSE_HEADERS:X-Rust-Phase \"@streq 3\" \"id:9003,phase:3,deny,status:403\"\n",
    "SecRule RESPONSE_BODY \"@contains rust-phase-4\" \"id:9004,phase:4,deny,status:403\"\n",
);

fn run(phase: Option<u8>) {
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = Scratch::new();
    let rules = scratch.0.join("rules.conf");
    fs::write(&rules, RULES).unwrap();
    let config = scratch.0.join("runtime.conf");
    fs::write(
        &config,
        format!(
            "enabled=on\nrules_file={}\nresponse_body_mode=streaming\n",
            rules.display()
        ),
    )
    .unwrap();
    let mut runtime = Runtime::create("rust-runtime-test", config.to_str().unwrap(), |_| {
        NativeOps::new("rust-runtime-test")
    })
    .unwrap();
    assert!(runtime.set_transaction_profile(Profile {
        profile_id: 7,
        profile_name: Some("test"),
        connector_id: Some("test"),
        host_adapter_id: Some("test-adapter"),
        direct_phase_mask: PHASE_MASK_ALL,
        companion_phase_mask: 0,
        strict_post_commit_action: 0,
        private_default_binding: 0,
    }));
    // Both entrypoints share the process reservation; a second initialization
    // must stop before constructing or tearing down another native engine.
    assert!(LoadedEngine::load("second-owner", rules.to_str().unwrap()).is_err());
    let body = if phase == Some(2) {
        b"marker=rust-phase-2".as_slice()
    } else {
        b"marker=ordinary".as_slice()
    };
    let request_headers = [
        Header {
            name: b"Host",
            value: Some(b"example.test"),
        },
        Header {
            name: b"Content-Type",
            value: Some(b"application/x-www-form-urlencoded"),
        },
        Header {
            name: b"X-Rust-Phase",
            value: Some(if phase == Some(1) { b"1" } else { b"0" }),
        },
    ];
    let request = Request {
        method: Some("POST"),
        uri: Some(b"/runtime"),
        http_version: Some(b"HTTP/1.1"),
        hostname: Some(b"example.test"),
        client: Endpoint {
            address: Some("192.0.2.1"),
            port: 12345,
        },
        server: Endpoint {
            address: Some("192.0.2.2"),
            port: 80,
        },
        headers: &request_headers,
        body: Bytes::Present(body),
    };
    let mut decision = OwnedDecision::new();
    let mut transaction = runtime
        .transaction_begin(&request, None, &mut decision)
        .unwrap();
    if matches!(phase, Some(1 | 2)) {
        assert_eq!(decision.view().kind, DecisionKind::Deny);
    } else {
        assert_eq!(decision.view().kind, DecisionKind::Allow);
        let headers = [
            Header {
                name: b"Content-Type",
                value: Some(b"text/plain"),
            },
            Header {
                name: b"X-Rust-Phase",
                value: Some(if phase == Some(3) { b"3" } else { b"0" }),
            },
        ];
        let body = if phase == Some(4) {
            b"rust-phase-4".as_slice()
        } else {
            b"ordinary response".as_slice()
        };
        transaction
            .process_response(
                &Response {
                    status: 200,
                    http_version: Some(b"HTTP/1.1"),
                    headers: &headers,
                    body: Bytes::Present(body),
                },
                &mut decision,
            )
            .unwrap();
        assert_eq!(
            decision.view().kind,
            if phase.is_some() {
                DecisionKind::Deny
            } else {
                DecisionKind::Allow
            }
        );
    }
    if let Some(phase) = phase {
        assert_eq!(decision.view().http_status, 403);
        assert_eq!(
            decision.view().rule_id,
            Some(format!("900{phase}").as_str())
        );
        assert_eq!(
            decision.view().reason,
            Some("ModSecurity rule requested an intervention")
        );
    } else {
        assert_eq!(decision.view().reason, None);
    }
    let snapshot = transaction.finalize_and_snapshot().unwrap();
    assert!(snapshot.finished && snapshot.contract.cleanup_complete);
    assert_eq!(snapshot.contract.status, ContractStatus::Cleaned);
    assert_eq!(
        snapshot.contract.engine_decision,
        if phase.is_some() {
            transaction_contract::DecisionKind::Block
        } else {
            transaction_contract::DecisionKind::Allow
        }
    );
    println!("MSC_RUNTIME_CASE {{\"case\":{},\"kind\":{},\"http_status\":{},\"rule_id\":\"{}\",\"request_seen\":{},\"response_seen\":{},\"finished\":{},\"cleanup_complete\":{}}}",
        phase.unwrap_or(0), decision.view().kind as i32, decision.view().http_status,
        decision.view().rule_id.unwrap_or(""), snapshot.request_body.bytes_seen,
        snapshot.response_body.bytes_seen, i32::from(snapshot.finished), i32::from(snapshot.contract.cleanup_complete));
    drop(runtime);
    // Ownership is released only after all native cleanup has completed.
    drop(LoadedEngine::load("next-owner", rules.to_str().unwrap()).unwrap());
}

#[test]
fn allow_completes_p1_through_p5() {
    run(None);
}
#[test]
fn p1_deny_is_preserved() {
    run(Some(1));
}
#[test]
fn p2_deny_is_preserved() {
    run(Some(2));
}
#[test]
fn p3_deny_is_preserved() {
    run(Some(3));
}
#[test]
fn p4_deny_is_preserved() {
    run(Some(4));
}

fn native_limit(response_limit: bool) {
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = Scratch::new();
    let rules = scratch.0.join("native-limit.conf");
    let control = if response_limit {
        "SecResponseBodyLimit 8\nSecResponseBodyLimitAction Reject\n"
    } else {
        "SecRequestBodyLimit 8\nSecRequestBodyNoFilesLimit 8\nSecRequestBodyLimitAction Reject\n"
    };
    fs::write(
        &rules,
        format!("SecRuleEngine On\nSecRequestBodyAccess On\nSecResponseBodyAccess On\nSecResponseBodyMimeType text/plain\n{control}"),
    )
    .unwrap();
    let config = scratch.0.join("runtime.conf");
    fs::write(
        &config,
        format!(
            "enabled=on\nrules_file={}\nresponse_body_mode=streaming\n",
            rules.display()
        ),
    )
    .unwrap();
    let mut runtime = Runtime::create("rust-runtime-test", config.to_str().unwrap(), |_| {
        NativeOps::new("rust-runtime-test")
    })
    .unwrap();
    assert!(runtime.set_transaction_profile(Profile {
        profile_id: 7,
        profile_name: Some("test"),
        connector_id: Some("test"),
        host_adapter_id: Some("test-adapter"),
        direct_phase_mask: PHASE_MASK_ALL,
        companion_phase_mask: 0,
        strict_post_commit_action: 0,
        private_default_binding: 0,
    }));
    // Same inputs as the immutable C Runtime probe controls. The native
    // request-limit contract permits 403/413; this selected SDK/reference
    // fixture produces 403. Do not invent a fixed 413 for every native limit.
    let request_data = if response_limit {
        b"marker=ordinary".as_slice()
    } else {
        b"marker=rust-phase-2".as_slice()
    };
    let response_data = b"rust-phase-4";
    let request_headers = [
        Header {
            name: b"Host",
            value: Some(b"example.test"),
        },
        Header {
            name: b"Content-Type",
            value: Some(b"application/x-www-form-urlencoded"),
        },
        Header {
            name: b"X-Rust-Phase",
            value: Some(b"0"),
        },
    ];
    let request = Request {
        method: Some("POST"),
        uri: Some(b"/runtime"),
        http_version: Some(b"HTTP/1.1"),
        hostname: Some(b"example.test"),
        client: Endpoint {
            address: Some("192.0.2.1"),
            port: 12345,
        },
        server: Endpoint {
            address: Some("192.0.2.2"),
            port: 80,
        },
        headers: &request_headers,
        body: Bytes::Present(request_data),
    };
    let mut decision = OwnedDecision::new();
    let mut transaction = runtime
        .transaction_begin(&request, None, &mut decision)
        .unwrap();
    if response_limit {
        assert_eq!(decision.view().kind, DecisionKind::Allow);
        let response_headers = [
            Header {
                name: b"Content-Type",
                value: Some(b"text/plain"),
            },
            Header {
                name: b"X-Rust-Phase",
                value: Some(b"0"),
            },
        ];
        transaction
            .process_response(
                &Response {
                    status: 200,
                    http_version: Some(b"HTTP/1.1"),
                    headers: &response_headers,
                    body: Bytes::Present(response_data),
                },
                &mut decision,
            )
            .unwrap();
    }
    let result = decision.view();
    assert_eq!(result.kind, DecisionKind::Deny);
    assert_eq!(result.http_status, 403);
    assert_eq!(result.body_limit, 1);
    assert_eq!(result.rule_id, None);
    assert_eq!(
        result.reason,
        Some("ModSecurity rule requested an intervention")
    );
    let snapshot = transaction.finalize_and_snapshot().unwrap();
    assert!(snapshot.finished && snapshot.contract.cleanup_complete);
    assert_eq!(snapshot.contract.status, ContractStatus::Cleaned);
    assert_eq!(snapshot.request_body.bytes_seen, request_data.len() as u64);
    assert_eq!(
        snapshot.response_body.bytes_seen,
        if response_limit { 12 } else { 0 }
    );
    println!("MSC_NATIVE_LIMIT {{\"case\":{},\"kind\":{},\"http_status\":{},\"rule_id\":\"{}\",\"request_seen\":{},\"response_seen\":{},\"finished\":{},\"cleanup_complete\":{}}}",
        if response_limit {4} else {2}, result.kind as i32, result.http_status,
        result.rule_id.unwrap_or(""), snapshot.request_body.bytes_seen,
        snapshot.response_body.bytes_seen, i32::from(snapshot.finished), i32::from(snapshot.contract.cleanup_complete));
}

#[test]
fn native_request_body_limit_preserves_403_explanation_and_cleanup() {
    native_limit(false);
}

#[test]
fn native_response_body_limit_preserves_403_explanation_and_cleanup() {
    native_limit(true);
}

#[test]
fn native_companion_keeps_one_transaction_across_response_phases_and_reuse() {
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = Scratch::new();
    let rules = scratch.0.join("rules.conf");
    fs::write(&rules, RULES).unwrap();
    let config = scratch.0.join("runtime.conf");
    fs::write(
        &config,
        format!("enabled=on\nrules_file={}\n", rules.display()),
    )
    .unwrap();
    let mut runtime = Runtime::create("rust-runtime-test", config.to_str().unwrap(), |_| {
        NativeOps::new("rust-runtime-test")
    })
    .unwrap();
    assert!(runtime.set_transaction_profile(Profile {
        profile_id: 7,
        profile_name: Some("test"),
        connector_id: Some("test"),
        host_adapter_id: Some("test-adapter"),
        direct_phase_mask: transaction_contract::PHASE_MASK_P1
            | transaction_contract::PHASE_MASK_P2,
        companion_phase_mask: transaction_contract::PHASE_MASK_P3
            | transaction_contract::PHASE_MASK_P4,
        strict_post_commit_action: 0,
        private_default_binding: 0,
    }));
    let registry = CompanionRegistry::new();
    let headers = [Header {
        name: b"Host",
        value: Some(b"example.test"),
    }];
    let request = Request {
        method: Some("GET"),
        uri: Some(b"/companion"),
        http_version: Some(b"HTTP/1.1"),
        hostname: Some(b"example.test"),
        client: Endpoint {
            address: Some("192.0.2.1"),
            port: 12345,
        },
        server: Endpoint {
            address: Some("192.0.2.2"),
            port: 80,
        },
        headers: &headers,
        body: Bytes::EMPTY,
    };
    // Allow, a P4 block, then an allowed follow-up on the same loaded engine.
    for blocked in [false, true, false] {
        let mut decision = OwnedDecision::new();
        let transaction = runtime
            .transaction_begin(&request, None, &mut decision)
            .unwrap();
        assert_eq!(decision.view().kind, DecisionKind::Allow);
        let handle = registry.handoff(transaction, 30_000).unwrap();
        let mut session = registry.claim_handle(&handle).unwrap();
        let headers = [Header {
            name: b"Content-Type",
            value: Some(b"text/plain"),
        }];
        session
            .process_response_headers(
                &Response {
                    status: 200,
                    http_version: Some(b"HTTP/1.1"),
                    headers: &headers,
                    body: Bytes::EMPTY,
                },
                &mut decision,
            )
            .unwrap();
        session
            .append_response_body_chunk(if blocked {
                b"rust-phase-4"
            } else {
                b"ordinary response"
            })
            .unwrap();
        session.finish_response_body(&mut decision).unwrap();
        assert_eq!(
            decision.view().kind,
            if blocked {
                DecisionKind::Deny
            } else {
                DecisionKind::Allow
            }
        );
        if blocked {
            assert_eq!(decision.view().rule_id, Some("9004"));
            session.cancel(false).unwrap();
        } else {
            session.release().unwrap();
        }
        assert_eq!(registry.stats().unwrap().occupied, 0);
    }
    // The MRC1 server stays on this native engine's owner thread. The observer
    // thread owns only a socket/client and receives no native engine handle.
    use modsecurity_core::decision_action::DecisionAction;
    use modsecurity_core::runtime::response_companion_client::{
        Client, CompanionResult, FrameStream,
    };
    use modsecurity_core::runtime::response_companion_transport::{Config, Connection};
    use std::os::unix::net::UnixStream;
    let (observer, server) = UnixStream::pair().unwrap();
    let peer = server.peer_identity().unwrap();
    let handles: Vec<_> = (0..3)
        .map(|_| {
            let mut decision = OwnedDecision::new();
            let transaction = runtime
                .transaction_begin(&request, None, &mut decision)
                .unwrap();
            registry
                .handoff(transaction, 30_000)
                .unwrap()
                .as_str()
                .to_owned()
        })
        .collect();
    let observer = std::thread::spawn(move || {
        let mut client = Client::default();
        let mut result = CompanionResult::default();
        let mut error =
            modsecurity_core::error::Error::new(modsecurity_core::error::ErrorCode::None);
        assert!(client.open_stream(observer, 5_000, peer.0, peer.1, Some(&mut error)));
        for (index, handle) in handles.iter().enumerate() {
            let blocked = index == 1;
            assert!(
                client.claim(handle, &mut result, Some(&mut error)),
                "{error:?}"
            );
            let headers = [Header {
                name: b"Content-Type",
                value: Some(b"text/plain"),
            }];
            let response = Response {
                status: 200,
                http_version: Some(b"HTTP/1.1"),
                headers: &headers,
                body: Bytes::EMPTY,
            };
            assert!(
                client.response_headers(&response, &mut result, Some(&mut error)),
                "{error:?}"
            );
            assert!(
                client.commit(1, 0, &mut result, Some(&mut error)),
                "{error:?}"
            );
            assert!(
                client.body_chunk(
                    if blocked {
                        b"rust-phase-4"
                    } else {
                        b"ordinary response"
                    },
                    &mut result,
                    Some(&mut error)
                ),
                "{error:?}"
            );
            assert!(client.body_eos(&mut result, Some(&mut error)), "{error:?}");
            assert_eq!(
                result.decision,
                if blocked {
                    DecisionKind::Deny
                } else {
                    DecisionKind::Allow
                }
            );
            if blocked {
                assert_eq!(result.rule_id.as_deref(), Some(b"9004".as_slice()));
                // This sample's Safe-mode host has already committed. Retain
                // native rule intent and record its actual log-only outcome.
                assert!(
                    client.outcome(
                        DecisionAction::LogOnly,
                        200,
                        0,
                        &mut result,
                        Some(&mut error)
                    ),
                    "{error:?}"
                );
            }
            assert!(client.release(&mut result, Some(&mut error)), "{error:?}");
        }
    });
    let mut connection = Connection::new(
        &registry,
        server,
        Config {
            expected_peer: peer,
            io_timeout_ms: 5_000,
            max_header_count: 256,
            max_header_bytes: 65_536,
        },
    )
    .unwrap();
    for _ in 0..19 {
        connection.serve_next().unwrap();
    }
    observer.join().unwrap();
    assert_eq!(registry.stats().unwrap().occupied, 0);
    registry.shutdown().unwrap();
}

#[test]
fn native_authorization_preserves_p1_p2_and_hands_allow_to_the_original_companion() {
    use modsecurity_core::runtime::http_authorization_service::Service;
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = Scratch::new();
    let rules = scratch.0.join("rules.conf");
    fs::write(&rules, RULES).unwrap();
    let config = scratch.0.join("runtime.conf");
    fs::write(
        &config,
        format!("enabled=on\nrules_file={}\n", rules.display()),
    )
    .unwrap();
    let mut runtime = Runtime::create("rust-runtime-test", config.to_str().unwrap(), |_| {
        NativeOps::new("rust-runtime-test")
    })
    .unwrap();
    assert!(runtime.set_transaction_profile(Profile {
        profile_id: 7,
        profile_name: Some("test"),
        connector_id: Some("test"),
        host_adapter_id: Some("test-adapter"),
        direct_phase_mask: transaction_contract::PHASE_MASK_P1
            | transaction_contract::PHASE_MASK_P2,
        companion_phase_mask: transaction_contract::PHASE_MASK_P3
            | transaction_contract::PHASE_MASK_P4,
        strict_post_commit_action: 0,
        private_default_binding: 0,
    }));
    let registry = CompanionRegistry::new();
    let service = Service::new(&runtime, &registry, None, None).unwrap();
    for phase in [None, Some(1), Some(2), None] {
        let body = if phase == Some(2) {
            b"marker=rust-phase-2".as_slice()
        } else {
            b"marker=ordinary".as_slice()
        };
        let headers = [
            Header {
                name: b"Host",
                value: Some(b"example.test"),
            },
            Header {
                name: b"Content-Type",
                value: Some(b"application/x-www-form-urlencoded"),
            },
            Header {
                name: b"X-Rust-Phase",
                value: Some(if phase == Some(1) { b"1" } else { b"0" }),
            },
        ];
        let request = Request {
            method: Some("POST"),
            uri: Some(b"/authorization"),
            http_version: Some(b"HTTP/1.1"),
            hostname: Some(b"example.test"),
            client: Endpoint {
                address: Some("192.0.2.1"),
                port: 12345,
            },
            server: Endpoint {
                address: Some("192.0.2.2"),
                port: 80,
            },
            headers: &headers,
            body: Bytes::Present(body),
        };
        let reply = service.authorize_buffered(&request);
        assert_eq!(reply.status(), if phase.is_some() { 403 } else { 200 });
        assert_eq!(reply.error_code(), modsecurity_core::error::ErrorCode::None);
        let handle = reply.response_handle().map(|text| {
            modsecurity_core::runtime::connector_runtime::ResponseHandle::try_from(text).unwrap()
        });
        reply
            .write_with(|bytes| {
                assert!(bytes.starts_with(if phase.is_some() {
                    b"HTTP/1.1 403 Forbidden\r\n"
                } else {
                    b"HTTP/1.1 200 OK\r\n"
                }));
                Ok(())
            })
            .unwrap();
        if let Some(handle) = handle {
            assert!(phase.is_none());
            let mut session = registry.claim_handle(&handle).unwrap();
            assert_eq!(
                session.snapshot().unwrap().request_body.bytes_seen,
                body.len() as u64
            );
            let mut decision = OwnedDecision::new();
            let headers = [Header {
                name: b"Content-Type",
                value: Some(b"text/plain"),
            }];
            session
                .process_response_headers(
                    &Response {
                        status: 200,
                        http_version: Some(b"HTTP/1.1"),
                        headers: &headers,
                        body: Bytes::EMPTY,
                    },
                    &mut decision,
                )
                .unwrap();
            session
                .append_response_body_chunk(b"ordinary response")
                .unwrap();
            session.finish_response_body(&mut decision).unwrap();
            assert_eq!(decision.view().kind, DecisionKind::Allow);
            session.release().unwrap();
        } else {
            assert!(phase.is_some());
        }
        assert_eq!(registry.stats().unwrap().occupied, 0);
    }
}

#[test]
fn native_incremental_authorization_interleaves_real_p2_and_original_companion_state() {
    use modsecurity_core::runtime::{
        connector_runtime::ResponseHandle,
        http_authorization_service::{Attestation, Service, TrustedBinding},
    };
    // Owner-controlled fixture identity enables native cleanup receipts; these
    // identifiers are never obtained from the HTTP request under test.
    struct FixtureBinding(std::cell::Cell<usize>);
    impl TrustedBinding for FixtureBinding {
        fn token_header(&self) -> &'static str {
            "x-fixture-private"
        }
        fn claim(&self, _: &Request<'_>) -> Result<Attestation, modsecurity_core::error::Error> {
            self.0.set(self.0.get() + 1);
            Ok(Attestation {
                run_id: "native-incremental".to_owned().into(),
                transport_case_id: format!("case-{}", self.0.get()).into(),
                connection_id: format!("connection-{}", self.0.get()).into(),
                connection_reused: false,
            })
        }
    }
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = Scratch::new();
    let rules = scratch.0.join("rules.conf");
    fs::write(&rules, RULES).unwrap();
    let config = scratch.0.join("runtime.conf");
    let events = scratch.0.join("events.jsonl");
    fs::write(
        &config,
        format!(
            "enabled=on\nrules_file={}\nevent_path={}\n",
            rules.display(),
            events.display()
        ),
    )
    .unwrap();
    let mut runtime = Runtime::create("rust-runtime-test", config.to_str().unwrap(), |_| {
        NativeOps::new("rust-runtime-test")
    })
    .unwrap();
    assert!(runtime.set_transaction_profile(Profile {
        profile_id: 7,
        profile_name: Some("test"),
        connector_id: Some("test"),
        host_adapter_id: Some("test-adapter"),
        direct_phase_mask: transaction_contract::PHASE_MASK_P1
            | transaction_contract::PHASE_MASK_P2,
        companion_phase_mask: transaction_contract::PHASE_MASK_P3
            | transaction_contract::PHASE_MASK_P4,
        strict_post_commit_action: 0,
        private_default_binding: 0,
    }));
    let registry = CompanionRegistry::new();
    let binding = FixtureBinding(std::cell::Cell::new(0));
    let service = Service::new(&runtime, &registry, Some(&binding), None).unwrap();
    let headers = [Header {
        name: b"Content-Type",
        value: Some(b"application/x-www-form-urlencoded"),
    }];
    let request = Request {
        method: Some("POST"),
        uri: Some(b"/interleaved"),
        http_version: Some(b"HTTP/1.1"),
        hostname: Some(b"example.test"),
        client: Endpoint {
            address: Some("192.0.2.1"),
            port: 12345,
        },
        server: Endpoint {
            address: Some("192.0.2.2"),
            port: 80,
        },
        headers: &headers,
        body: Bytes::EMPTY,
    };
    let body = b"marker=rust-phase-2";
    let mut slow = service.begin(&request, body.len() as u64);
    slow.append(&body[..7]).unwrap();
    assert_eq!(slow.remaining(), (body.len() - 7) as u64);
    let reply = service.authorize_buffered(&Request {
        body: Bytes::Present(b"marker=ordinary"),
        ..request
    });
    assert_eq!(reply.status(), 200);
    let handle = ResponseHandle::try_from(reply.response_handle().unwrap()).unwrap();
    reply.write_with(|_| Ok(())).unwrap();
    let mut observer = registry.claim_handle(&handle).unwrap();
    assert_eq!(observer.snapshot().unwrap().request_body.bytes_seen, 15);
    for chunk in body[7..].chunks(3) {
        slow.append(chunk).unwrap();
    }
    let denied = slow.finish();
    assert_eq!(denied.status(), 403);
    assert_eq!(
        denied.error_code(),
        modsecurity_core::error::ErrorCode::None
    );
    assert!(denied.response_handle().is_none());
    let mut decision = OwnedDecision::new();
    let response_headers = [Header {
        name: b"Content-Type",
        value: Some(b"text/plain"),
    }];
    observer
        .process_response_headers(
            &Response {
                status: 200,
                http_version: Some(b"HTTP/1.1"),
                headers: &response_headers,
                body: Bytes::EMPTY,
            },
            &mut decision,
        )
        .unwrap();
    observer
        .append_response_body_chunk(b"rust-phase-4")
        .unwrap();
    observer.finish_response_body(&mut decision).unwrap();
    assert_eq!(decision.view().kind, DecisionKind::Deny);
    assert_eq!(decision.view().rule_id, Some("9004"));
    observer.release().unwrap();
    assert_eq!(registry.stats().unwrap().occupied, 0);
    let mut abandoned = service.begin(&request, 8);
    abandoned.append(b"part").unwrap();
    drop(abandoned);
    let next = service.authorize_buffered(&Request {
        body: Bytes::Present(b"marker=ordinary"),
        ..request
    });
    assert_eq!(next.status(), 200);
    drop(next);
    assert_eq!(registry.stats().unwrap().occupied, 0);
    let events = fs::read_to_string(events).unwrap();
    assert!(events.contains("\"rule_id\":\"9002\""));
    assert!(events.contains("\"rule_id\":\"9004\""));
    assert_eq!(
        events
            .lines()
            .filter(|line| line.contains("\"event\":\"transaction_cleanup\""))
            .count(),
        4
    );
}

#[test]
fn native_prepared_http_write_keeps_its_lease_on_the_owner_until_acknowledged() {
    use modsecurity_core::{
        memory,
        runtime::{connector_runtime::ResponseHandle, http_authorization_service::Service},
    };
    use std::{
        io::{Read, Write},
        net::{Shutdown, TcpListener, TcpStream},
        time::Duration,
    };
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = Scratch::new();
    let rules = scratch.0.join("rules.conf");
    fs::write(&rules, RULES).unwrap();
    let config = scratch.0.join("runtime.conf");
    fs::write(
        &config,
        format!("enabled=on\nrules_file={}\n", rules.display()),
    )
    .unwrap();
    let mut runtime = Runtime::create("rust-runtime-test", config.to_str().unwrap(), |_| {
        NativeOps::new("rust-runtime-test")
    })
    .unwrap();
    assert!(runtime.set_transaction_profile(Profile {
        profile_id: 7,
        profile_name: Some("prepared-http"),
        connector_id: Some("test"),
        host_adapter_id: Some("test-adapter"),
        direct_phase_mask: transaction_contract::PHASE_MASK_P1
            | transaction_contract::PHASE_MASK_P2,
        companion_phase_mask: transaction_contract::PHASE_MASK_P3
            | transaction_contract::PHASE_MASK_P4,
        strict_post_commit_action: 0,
        private_default_binding: 0,
    }));
    let registry = CompanionRegistry::new();
    let service = Service::new(&runtime, &registry, None, None).unwrap();
    let headers = [Header {
        name: b"Host",
        value: Some(b"example.test"),
    }];
    let request = Request {
        method: Some("GET"),
        uri: Some(b"/prepared-http"),
        http_version: Some(b"HTTP/1.1"),
        hostname: Some(b"example.test"),
        headers: &headers,
        client: Endpoint {
            address: Some("127.0.0.1"),
            port: 12345,
        },
        server: Endpoint {
            address: Some("127.0.0.1"),
            port: 8080,
        },
        ..Request::new()
    };
    struct Wiped([u8; 2048]);
    impl Drop for Wiped {
        fn drop(&mut self) {
            memory::secure_zero(&mut self.0);
        }
    }
    for mode in ["abandoned", "failed", "written", "already-claimed"] {
        let reply = service.authorize_buffered(&request);
        assert_eq!(reply.status(), 200);
        let handle = ResponseHandle::try_from(reply.response_handle().unwrap()).unwrap();
        let (receipt, encoded) = reply.prepare().unwrap();
        let mut receipt = Some(receipt);
        assert!(encoded.as_bytes().starts_with(b"HTTP/1.1 200 OK\r\n"));
        assert!(encoded.as_bytes().len() < 2048);
        assert_eq!(registry.stats().unwrap().pending, 1);
        if mode == "abandoned" {
            drop(encoded);
            drop(receipt);
            assert_eq!(registry.stats().unwrap().occupied, 0);
            assert!(registry.claim_handle(&handle).is_err());
            continue;
        }
        if mode != "already-claimed" {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            client
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_write_timeout(Some(Duration::from_secs(1)))
                .unwrap();
            let fail = mode == "failed";
            // Only owned response bytes and a socket cross to this I/O thread.
            // The Runtime, registry, native transaction and receipt stay here.
            let writer = std::thread::spawn(move || {
                if fail {
                    socket.shutdown(Shutdown::Write)?;
                }
                socket.write_all(encoded.as_bytes())
            });
            let mut received = Wiped([0; 2048]);
            let mut used = 0;
            loop {
                let count = client.read(&mut received.0[used..]).unwrap();
                if count == 0 {
                    break;
                }
                used += count;
                assert!(used < received.0.len());
            }
            let acknowledgement = writer.join().unwrap();
            assert_eq!(registry.stats().unwrap().pending, 1);
            if fail {
                assert!(acknowledgement.is_err());
                assert_eq!(used, 0);
                drop(receipt);
                assert_eq!(registry.stats().unwrap().occupied, 0);
                assert!(registry.claim_handle(&handle).is_err());
                continue;
            }
            acknowledgement.unwrap();
            assert!(received.0[..used].starts_with(b"HTTP/1.1 200 OK\r\n"));
            receipt.take().unwrap().written();
            assert_eq!(registry.stats().unwrap().pending, 1);
        } else {
            drop(encoded);
        }
        let mut session = registry.claim_handle(&handle).unwrap();
        if mode == "already-claimed" {
            // Failed delivery cannot revoke a transaction already owned by an
            // observer. That observer remains responsible for release/expiry.
            drop(receipt);
            assert_eq!(registry.stats().unwrap().occupied, 1);
        }
        let mut decision = OwnedDecision::new();
        let headers = [Header {
            name: b"Content-Type",
            value: Some(b"text/plain"),
        }];
        session
            .process_response_headers(
                &Response {
                    status: 200,
                    http_version: Some(b"HTTP/1.1"),
                    headers: &headers,
                    body: Bytes::EMPTY,
                },
                &mut decision,
            )
            .unwrap();
        session.append_response_body_chunk(b"rust-phase-4").unwrap();
        session.finish_response_body(&mut decision).unwrap();
        assert_eq!(decision.view().kind, DecisionKind::Deny);
        assert_eq!(decision.view().rule_id, Some("9004"));
        session.release().unwrap();
        assert_eq!(registry.stats().unwrap().occupied, 0);
    }
}

#[test]
fn native_http_mapping_preserves_raw_metadata_through_rules_contract_and_events() {
    use modsecurity_core::runtime::http_authorization_service::request_head::{parse, Limits};
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = Scratch::new();
    let rules = scratch.0.join("rules.conf");
    fs::write(
        &rules,
        concat!(
            "SecRuleEngine On\nSecRequestBodyAccess On\n",
            "SecRule REQUEST_URI_RAW \"@rx \\xFF\" \"id:9011,phase:1,deny,status:403,t:none\"\n",
            "SecRule SERVER_NAME \"@rx \\xFE\" \"id:9012,phase:1,deny,status:406,t:none\"\n",
            "SecRule REQUEST_PROTOCOL \"@rx \\x80\" \"id:9013,phase:1,deny,status:409,t:none\"\n",
            "SecRule RESPONSE_PROTOCOL \"@rx \\x81\" \"id:9014,phase:3,deny,status:410,t:none\"\n",
        ),
    )
    .unwrap();
    let event_path = scratch.0.join("events.jsonl");
    let config = scratch.0.join("runtime.conf");
    fs::write(
        &config,
        format!(
            "enabled=on\nrules_file={}\nevent_path={}\n",
            rules.display(),
            event_path.display()
        ),
    )
    .unwrap();
    let mut runtime = Runtime::create("rust-runtime-test", config.to_str().unwrap(), |_| {
        NativeOps::new("rust-runtime-test")
    })
    .unwrap();
    assert!(runtime.set_transaction_profile(Profile {
        profile_id: 7,
        profile_name: Some("test"),
        connector_id: Some("test"),
        host_adapter_id: Some("test-adapter"),
        direct_phase_mask: PHASE_MASK_ALL,
        companion_phase_mask: 0,
        strict_post_commit_action: 0,
        private_default_binding: 0,
    }));
    let endpoint = Endpoint {
        address: Some("127.0.0.1"),
        port: 12345,
    };
    for (wire, response_version, status, rule) in [
        (
            b"GET /normal HTTP/1.1\r\nHost: h\r\n\r\n".as_slice(),
            b"HTTP/1.1".as_slice(),
            200,
            None,
        ),
        (
            b"GET /raw-\xff?private=value HTTP/1.1\r\nHost: h\r\n\r\n",
            b"HTTP/1.1",
            403,
            Some("9011"),
        ),
        (
            b"GET /raw-host HTTP/1.1\r\nHost: h-\xfe\r\n\r\n",
            b"HTTP/1.1",
            406,
            Some("9012"),
        ),
        (
            b"GET /raw-version HTTP/1.\x80\r\nHost: h\r\n\r\n",
            b"HTTP/1.1",
            409,
            Some("9013"),
        ),
        (
            b"GET /raw-response HTTP/1.1\r\nHost: h\r\n\r\n",
            b"HTTP/1.\x81",
            410,
            Some("9014"),
        ),
    ] {
        let head = parse(
            wire,
            Limits::from_configuration(runtime.configuration()).unwrap(),
        )
        .unwrap()
        .unwrap();
        let request = head
            .map_request(
                &[],
                endpoint,
                endpoint,
                &runtime.configuration().request_contract(),
            )
            .unwrap();
        let mut decision = OwnedDecision::new();
        let mut transaction = runtime
            .transaction_begin(&request, None, &mut decision)
            .unwrap();
        if decision.view().kind == DecisionKind::Allow {
            transaction
                .process_response(
                    &Response {
                        status: 200,
                        http_version: Some(response_version),
                        headers: &[],
                        body: Bytes::EMPTY,
                    },
                    &mut decision,
                )
                .unwrap();
        }
        assert_eq!(
            decision.view().kind,
            if rule.is_some() {
                DecisionKind::Deny
            } else {
                DecisionKind::Allow
            }
        );
        if rule.is_some() {
            assert_eq!(decision.view().http_status, status);
        }
        assert_eq!(decision.view().rule_id, rule);
        let snapshot = transaction.finalize_and_snapshot().unwrap();
        assert_eq!(snapshot.contract.request_uri, request.uri.unwrap());
    }
    let events = fs::read_to_string(event_path).unwrap();
    assert!(events.contains("/raw-\\u00ff?<redacted>"));
    assert!(!events.contains("private=value"));
}

#[test]
fn native_tcp_authorization_preserves_decisions_and_original_response_transaction() {
    use modsecurity_core::runtime::http_authorization_service::{tcp, Service};
    use std::io::{Read, Write};
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = Scratch::new();
    let rules = scratch.0.join("rules.conf");
    fs::write(&rules, RULES).unwrap();
    let config = scratch.0.join("runtime.conf");
    fs::write(
        &config,
        format!("enabled=on\nrules_file={}\n", rules.display()),
    )
    .unwrap();
    let mut runtime = Runtime::create("rust-runtime-test", config.to_str().unwrap(), |_| {
        NativeOps::new("rust-runtime-test")
    })
    .unwrap();
    assert!(runtime.set_transaction_profile(Profile {
        profile_id: 7,
        profile_name: Some("test"),
        connector_id: Some("test"),
        host_adapter_id: Some("test-adapter"),
        direct_phase_mask: transaction_contract::PHASE_MASK_P1
            | transaction_contract::PHASE_MASK_P2,
        companion_phase_mask: transaction_contract::PHASE_MASK_P3
            | transaction_contract::PHASE_MASK_P4,
        strict_post_commit_action: 0,
        private_default_binding: 0,
    }));
    let registry = CompanionRegistry::new();
    let service = Service::new(&runtime, &registry, None, None).unwrap();
    let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
    for (wire, expected, body_size) in [
        (b"GET /tcp HTTP/1.1\r\nHost: h\r\n\r\n".as_slice(), 200, 0),
        (b"GET /tcp HTTP/1.1\r\nHost: h\r\nX-Rust-Phase: 1\r\nContent-Length: 9999\r\n\r\n", 403, 0),
        (b"POST /tcp HTTP/1.1\r\nHost: h\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: 19\r\n\r\nmarker=rust-phase-2", 403, 19),
        (b"GET /tcp HTTP/1.1\r\nHost: h\r\nHOST: duplicate\r\n\r\n", 400, 0),
        (b"POST /raw-\xff HTTP/1.1\r\nHost: h\r\nContent-Length: 3\r\n\r\nabc", 200, 3),
    ] {
        let address = listener.local_addr().unwrap();
        let peer = std::thread::spawn(move || {
            let mut socket = std::net::TcpStream::connect(address).unwrap();
            socket.write_all(wire).unwrap();
            let mut reply = String::new();
            socket.read_to_string(&mut reply).unwrap();
            reply
        });
        let (accepted, _) = listener.accept().unwrap();
        let report = tcp::Connection::adopt(accepted, 2000).unwrap().serve(&service, &[]).unwrap();
        assert_eq!(report.status, expected);
        let wire = peer.join().unwrap();
        assert!(wire.starts_with(&format!("HTTP/1.1 {expected} ")));
        let handle = wire.lines().find_map(|line| line.strip_prefix("x-msconnector-response-handle: "));
        if expected == 200 {
            let handle = modsecurity_core::runtime::connector_runtime::ResponseHandle::try_from(handle.unwrap()).unwrap();
            let mut session = registry.claim_handle(&handle).unwrap();
            assert_eq!(session.snapshot().unwrap().request_body.bytes_seen, body_size);
            let mut decision = OwnedDecision::new();
            session.process_response_headers(&Response {
                status: 200, http_version: Some(b"HTTP/1.1"), headers: &[], body: Bytes::EMPTY,
            }, &mut decision).unwrap();
            session.finish_response_body(&mut decision).unwrap();
            assert_eq!(decision.view().kind, DecisionKind::Allow);
            session.release().unwrap();
        } else {
            assert!(handle.is_none());
        }
        assert_eq!(registry.stats().unwrap().occupied, 0);
    }
}

#[test]
fn shared_native_instance_keeps_rules_separate_and_releases_last_owner() {
    use modsecurity_core::runtime::connector_runtime::RuntimeConfig;
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let configuration = |marker: &str, id: u32| {
        let rules = format!("SecRuleEngine On\nSecRule REQUEST_HEADERS:X-Scope \"@streq {marker}\" \"id:{id},phase:1,deny,status:403\"\n");
        RuntimeConfig::from_pairs("nginx", &[("enabled", "on"), ("rules_inline", &rules)]).unwrap()
    };
    let first =
        Runtime::from_configuration(configuration("alpha", 99101), |_| NativeOps::new("nginx"))
            .unwrap();
    let weak = first.engine().unwrap().ops().downgrade().unwrap();
    let mut second =
        Runtime::from_configuration(configuration("beta", 99102), |_| weak.upgrade().unwrap())
            .unwrap();
    assert!(second.set_transaction_profile(Profile {
        profile_id: 2,
        profile_name: Some("nginx"),
        connector_id: Some("nginx"),
        host_adapter_id: Some("native-nginx-http-module"),
        direct_phase_mask: PHASE_MASK_ALL,
        companion_phase_mask: 0,
        strict_post_commit_action: 1,
        private_default_binding: 0,
    }));
    drop(first);
    assert!(weak.upgrade().is_some());
    let scratch = Scratch::new();
    let rules = scratch.0.join("rules.conf");
    fs::write(&rules, RULES).unwrap();
    assert!(LoadedEngine::load("conflicting-owner", rules.to_str().unwrap()).is_err());
    for (marker, expected) in [
        (b"alpha".as_slice(), DecisionKind::Allow),
        (b"beta".as_slice(), DecisionKind::Deny),
    ] {
        let headers = [
            Header {
                name: b"Host",
                value: Some(b"example.test"),
            },
            Header {
                name: b"X-Scope",
                value: Some(marker),
            },
        ];
        let request = Request {
            method: Some("GET"),
            uri: Some(b"/"),
            http_version: Some(b"HTTP/1.1"),
            hostname: Some(b"example.test"),
            headers: &headers,
            client: Endpoint {
                address: Some("127.0.0.1"),
                port: 12345,
            },
            server: Endpoint {
                address: Some("127.0.0.1"),
                port: 8080,
            },
            ..Request::new()
        };
        let mut decision = OwnedDecision::new();
        let mut tx = second
            .transaction_begin(
                &request,
                Some(if marker == b"alpha" {
                    "shared-alpha"
                } else {
                    "shared-beta"
                }),
                &mut decision,
            )
            .unwrap();
        assert_eq!(decision.view().kind, expected);
        if expected == DecisionKind::Allow {
            tx.cancel(false).unwrap();
        }
        tx.finish().unwrap();
    }
    drop(second);
    assert!(weak.upgrade().is_none());
    drop(LoadedEngine::load("next-owner", rules.to_str().unwrap()).unwrap());
}

#[test]
fn native_trusted_trace_preserves_allow_phases_and_safe_rule_eligibility() {
    use modsecurity_core::{phase::Phase, runtime::connector_runtime::RuntimeConfig};
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = Scratch::new();
    let rules = scratch.0.join("rules.conf");
    fs::write(&rules, RULES).unwrap();
    let events = scratch.0.join("events.jsonl");
    let configuration = RuntimeConfig::from_pairs(
        "nginx",
        &[
            ("enabled", "on"),
            ("rules_file", rules.to_str().unwrap()),
            ("request_body_mode", "streaming"),
            ("response_body_mode", "streaming"),
            ("phase4_mode", "safe"),
            ("event_path", events.to_str().unwrap()),
        ],
    )
    .unwrap();
    let mut runtime =
        Runtime::from_configuration(configuration, |_| NativeOps::new("nginx")).unwrap();
    assert!(runtime.set_transaction_profile(Profile {
        profile_id: 2,
        profile_name: Some("nginx"),
        connector_id: Some("nginx"),
        host_adapter_id: Some("native-nginx-http-module"),
        direct_phase_mask: PHASE_MASK_ALL,
        companion_phase_mask: 0,
        strict_post_commit_action: 1,
        private_default_binding: 0,
    }));
    let headers = [Header {
        name: b"Host",
        value: Some(b"example.test"),
    }];
    let request = Request {
        method: Some("GET"),
        uri: Some(b"/trace"),
        http_version: Some(b"HTTP/1.1"),
        hostname: Some(b"example.test"),
        headers: &headers,
        client: Endpoint {
            address: Some("127.0.0.1"),
            port: 12345,
        },
        server: Endpoint {
            address: Some("127.0.0.1"),
            port: 8080,
        },
        ..Request::new()
    };
    let mut decision = OwnedDecision::new();
    let mut tx = runtime
        .transaction_begin_request_stream_with_trusted_run_id(
            &request,
            Some("native-trace-1"),
            "native-trace",
            &mut decision,
        )
        .unwrap();
    assert_eq!(decision.view().phase, Phase::RequestHeaders);
    tx.finish_request_body(&mut decision).unwrap();
    assert_eq!(decision.view().phase, Phase::RequestBody);
    let headers = [Header {
        name: b"Content-Type",
        value: Some(b"text/plain"),
    }];
    tx.process_response_headers(
        &Response {
            status: 200,
            http_version: Some(b"HTTP/1.1"),
            headers: &headers,
            body: Bytes::EMPTY,
        },
        &mut decision,
    )
    .unwrap();
    assert_eq!(decision.view().phase, Phase::ResponseHeaders);
    assert!(tx
        .record_safe_response_continuation(&decision.view(), 200, true)
        .is_err());
    tx.set_response_commit_state(true, false).unwrap();
    tx.append_response_body_chunk(b"rust-phase-4").unwrap();
    tx.finish_response_body(&mut decision).unwrap();
    assert_eq!(decision.view().phase, Phase::ResponseBody);
    assert!(tx.can_continue_committed_safe_response(&decision.view()));
    let mut unrelated = decision.view();
    unrelated.rule_id = Some("991999");
    assert!(tx
        .record_safe_response_continuation(&unrelated, 200, true)
        .is_err());
    tx.record_safe_response_continuation(&decision.view(), 200, true)
        .unwrap();
    assert!(tx
        .record_safe_response_continuation(&decision.view(), 200, true)
        .is_err());
    tx.finish().unwrap();
    assert!(tx
        .record_safe_response_continuation(&decision.view(), 200, true)
        .is_err());
    let snapshot = tx.finalize_and_snapshot().unwrap();
    assert!(snapshot.contract.cleanup_complete && snapshot.response_body_started);
    let lines = fs::read_to_string(events).unwrap();
    for phase in [
        "request_headers",
        "request_body",
        "response_headers",
        "response_body",
        "logging",
    ] {
        assert!(
            lines.contains(&format!("\"phase\":\"{phase}\"")),
            "missing {phase}"
        );
    }
    assert_eq!(
        lines.matches("\"event\":\"transaction_cleanup\"").count(),
        1
    );
}

#[test]
fn prepared_scopes_keep_private_rules_and_rotated_event_descriptor_alive() {
    use modsecurity_core::runtime::connector_runtime::{PreparedEvents, RuntimeConfig};
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = Scratch::new();
    let source = scratch.0.join("private-rules.conf");
    fs::write(
        &source,
        "SecRuleEngine On\nSecRule REQUEST_HEADERS:X-Parent \"@streq hit\" \"id:99201,phase:1,deny,status:403\"\n",
    )
    .unwrap();
    let event_path = scratch.0.join("events.jsonl");
    let moved_path = scratch.0.join("rotated.jsonl");
    let configuration = || {
        RuntimeConfig::from_pairs(
            "apache",
            &[
                ("enabled", "on"),
                ("rules_file", source.to_str().unwrap()),
                ("event_path", event_path.to_str().unwrap()),
            ],
        )
        .unwrap()
    };
    let mut events = PreparedEvents::open(&configuration()).unwrap();
    let mut owner = NativeOps::new("apache");
    let mut parent = owner.prepare_rules().unwrap();
    parent.add_file(source.to_str().unwrap()).unwrap();
    let mut child = owner.prepare_rules().unwrap();
    child
        .add_inline(
            "SecRule REQUEST_HEADERS:X-Child \"@streq hit\" \"id:99202,phase:1,deny,status:406\"\n",
        )
        .unwrap();
    let weak = owner.downgrade().unwrap();
    drop(owner);
    assert!(weak.upgrade().is_some());
    fs::remove_file(&source).unwrap();
    fs::rename(&event_path, &moved_path).unwrap();
    for pass in 0..2 {
        let mut runtime = Runtime::from_prepared_rules(
            configuration(),
            |_| weak.upgrade().unwrap(),
            |ops, rules, _| {
                ops.merge_prepared_rules(rules, &parent)?;
                ops.merge_prepared_rules(rules, &child)
            },
            &events,
        )
        .unwrap();
        assert!(runtime.set_transaction_profile(Profile {
            profile_id: 1,
            profile_name: Some("apache"),
            connector_id: Some("apache"),
            host_adapter_id: Some("native-httpd-module"),
            direct_phase_mask: PHASE_MASK_ALL,
            companion_phase_mask: 0,
            strict_post_commit_action: 1,
            private_default_binding: 0,
        }));
        // A runtime owner may disappear while its event destination survives.
        events = runtime.prepared_events();
        for (parent_hit, child_hit, rule, status) in [
            (true, false, "99201", 403),
            (false, true, "99202", 406),
            (true, true, "99201", 403),
        ] {
            let headers = [
                Header {
                    name: b"Host",
                    value: Some(b"example.test"),
                },
                Header {
                    name: b"X-Parent",
                    value: Some(if parent_hit { b"hit" } else { b"no" }),
                },
                Header {
                    name: b"X-Child",
                    value: Some(if child_hit { b"hit" } else { b"no" }),
                },
            ];
            let request = Request {
                method: Some("GET"),
                uri: Some(b"/prepared"),
                http_version: Some(b"HTTP/1.1"),
                hostname: Some(b"example.test"),
                headers: &headers,
                client: Endpoint {
                    address: Some("127.0.0.1"),
                    port: 12345,
                },
                server: Endpoint {
                    address: Some("127.0.0.1"),
                    port: 8080,
                },
                ..Request::new()
            };
            let mut decision = OwnedDecision::new();
            let mut tx = runtime
                .transaction_begin_request_stream_with_trusted_run_id(
                    &request,
                    Some(&format!("prepared-{pass}-{rule}")),
                    "prepared-scope-test",
                    &mut decision,
                )
                .unwrap();
            assert_eq!(decision.view().kind, DecisionKind::Deny);
            assert_eq!(decision.view().rule_id, Some(rule));
            assert_eq!(decision.view().http_status, status);
            tx.finish().unwrap();
            assert!(
                tx.finalize_and_snapshot()
                    .unwrap()
                    .contract
                    .cleanup_complete
            );
        }
    }
    assert!(!source.exists() && !event_path.exists());
    let lines = fs::read_to_string(&moved_path).unwrap();
    assert_eq!(
        lines.matches("\"event\":\"transaction_cleanup\"").count(),
        6
    );
    let number = |line: &str, field| -> u64 {
        line.split_once(&format!("\"{field}\":"))
            .unwrap()
            .1
            .split(|c: char| !c.is_ascii_digit())
            .next()
            .unwrap()
            .parse()
            .unwrap()
    };
    let mut previous = 0;
    for line in lines.lines() {
        assert_eq!(number(line, "previous_event_hash"), previous);
        previous = number(line, "event_hash");
        assert_ne!(previous, 0);
    }
    drop(events);
    drop(parent);
    assert!(weak.upgrade().is_some());
    drop(child);
    assert!(weak.upgrade().is_none());
}
