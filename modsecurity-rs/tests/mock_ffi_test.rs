// SPDX-License-Identifier: Apache-2.0
//! Mock-backend tests (`mock` feature).
//!
//! These tests exercise the safe wrapper against the pure-Rust mock backend,
//! so they run in environments without the libModSecurity SDK. Run with:
//! `cargo test -p modsecurity-rs --no-default-features --features mock`.
#![cfg(feature = "mock")]

use modsecurity_rs::{BodyAppend, Engine, Error, RuleSet, Transaction};

fn start(txn: &mut Transaction<'_>) {
    txn.process_connection("127.0.0.1", 12345, "10.0.0.1", 80)
        .expect("process_connection");
    txn.process_uri("/protected", "GET", "1.1")
        .expect("process_uri");
    txn.add_request_header(b"Host", b"example.com")
        .expect("add_request_header");
    txn.process_request_headers()
        .expect("process_request_headers");
}

#[test]
fn engine_identity_and_connector_info() {
    let engine = Engine::new().expect("mock engine init");
    assert_eq!(
        engine.who_am_i().as_deref(),
        Some("ModSecurity mock backend")
    );
    engine
        .set_connector_info("modsecurity-rs/0.1.0 (mock test)")
        .expect("connector info");
}

#[test]
fn transaction_lifecycle_happy_path() {
    let engine = Engine::new().expect("engine init");
    let rules = RuleSet::new().expect("rules set");
    let mut txn = Transaction::new(&engine, &rules).expect("transaction");
    start(&mut txn);
    txn.set_request_hostname("example.com")
        .expect("set_request_hostname");

    let intervention = txn.intervention();
    assert!(!intervention.reported);
    assert!(!intervention.disruptive);
    assert_eq!(intervention.status, 200);

    assert_eq!(
        txn.append_request_body(b"hello").expect("append"),
        BodyAppend::Accepted
    );
    txn.process_request_body().expect("process_request_body");
    txn.process_response_headers(200, "HTTP/1.1")
        .expect("process_response_headers");
    txn.add_response_header(b"Content-Type", b"text/plain")
        .expect("add_response_header");
    assert_eq!(
        txn.append_response_body(b"ok").expect("append"),
        BodyAppend::Accepted
    );
    txn.process_response_body().expect("process_response_body");
    txn.update_status_code(200).expect("update_status_code");
    txn.process_logging().expect("process_logging");
}

#[test]
fn mock_block_rule_reports_a_disruptive_intervention_once() {
    let engine = Engine::new().expect("engine init");
    let rules = RuleSet::new().expect("rules set");
    rules
        .add_plain("mock:block:403:1001")
        .expect("mock rule accepted");

    let mut txn = Transaction::new(&engine, &rules).expect("transaction");
    start(&mut txn);

    let intervention = txn.intervention();
    assert!(intervention.reported);
    assert!(intervention.disruptive);
    assert_eq!(intervention.status, 403);
    assert_eq!(txn.logged_rule_ids(), vec![1001]);

    // Like the engine, a disruptive intervention is reported once.
    assert!(!txn.intervention().disruptive);
}

#[test]
fn out_of_order_phases_are_accepted_like_the_engine() {
    let engine = Engine::new().expect("engine init");
    let rules = RuleSet::new().expect("rules set");
    let mut txn = Transaction::new(&engine, &rules).expect("transaction");
    // The engine returns 1 here; the mock must not invent stricter rules.
    txn.process_request_headers()
        .expect("process_request_headers");
    txn.process_response_headers(200, "HTTP/1.1")
        .expect("process_response_headers");
}

#[test]
fn simulated_process_partial_limit_is_not_an_error() {
    let engine = Engine::new().expect("engine init");
    let rules = RuleSet::new().expect("rules set");
    rules
        .add_plain("mock:request-body-limit:4")
        .expect("mock limit accepted");
    let mut txn = Transaction::new(&engine, &rules).expect("transaction");
    start(&mut txn);
    assert_eq!(
        txn.append_request_body(b"abc").expect("append"),
        BodyAppend::Accepted
    );
    assert_eq!(txn.request_body_length(), 3);
    assert_eq!(
        txn.append_request_body(b"defgh").expect("append"),
        BodyAppend::LimitReachedProcessPartial
    );
    assert_eq!(
        txn.request_body_length(),
        4,
        "the mock keeps the body up to the limit"
    );
}

#[test]
fn interior_nul_in_string_arguments_is_rejected() {
    let engine = Engine::new().expect("engine init");
    let rules = RuleSet::new().expect("rules set");
    let mut txn = Transaction::new(&engine, &rules).expect("transaction");
    assert!(matches!(
        txn.set_request_hostname("example.com\0tail"),
        Err(Error::InvalidInput(_))
    ));
}

#[test]
fn rules_merge_carries_mock_rule() {
    let engine = Engine::new().expect("engine init");
    let base = RuleSet::new().expect("rules set");
    let mut extra = RuleSet::new().expect("rules set");
    extra
        .add_plain("mock:block:501")
        .expect("mock rule accepted");
    base.merge_from(&mut extra).expect("merge");

    let mut txn = Transaction::new(&engine, &base).expect("transaction");
    start(&mut txn);
    let intervention = txn.intervention();
    assert!(intervention.disruptive);
    assert_eq!(intervention.status, 501);
}

#[test]
fn rules_return_codes_follow_the_engine_convention() {
    // Zero loaded rules is success, as in the real library.
    let base = RuleSet::new().expect("rules set");
    let mut empty = RuleSet::new().expect("rules set");
    base.merge_from(&mut empty)
        .expect("merging an empty set succeeds");
    base.add_plain("SecRuleEngine On\n")
        .expect("non-mock lines load as no-ops");

    // A malformed mock directive is a negative-code load error.
    let error = base
        .add_plain("mock:block:not-a-status")
        .expect_err("malformed directive");
    assert!(matches!(error, Error::RulesSet { code, .. } if code < 0));
}

#[test]
fn unreadable_rules_file_reports_a_read_error() {
    let rules = RuleSet::new().expect("rules set");
    let error = rules
        .add_file("/nonexistent/modsecurity-rs-mock/rules.conf")
        .expect_err("missing file must fail");
    let Error::RulesSet { code, message } = error else {
        unreachable!("expected RulesSet error");
    };
    assert!(code < 0);
    assert_eq!(message, "mock backend could not read the rules file");
}

#[test]
fn remote_rules_are_unsupported_in_mock() {
    let rules = RuleSet::new().expect("rules set");
    let error = rules
        .add_remote("", "https://example.invalid/rules.conf")
        .expect_err("mock rejects remote rules");
    assert!(matches!(error, Error::RulesSet { .. }));
}
