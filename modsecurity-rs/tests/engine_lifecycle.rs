//! Engine-backend tests (`engine` feature) against the installed
//! libmodsecurity.
//!
//! They pin, against the real library:
//! - the return-value conventions (transaction calls: positive = success;
//!   rules calls: negative = error, zero or more = number of rules loaded),
//! - the request-method semantics of the third `msc_process_uri` parameter
//!   (the installed header names it `protocol`),
//! - that a deny rule enforces only for a matching request,
//! - that concurrent rule loading through the safe wrapper is sound.
#![cfg(feature = "engine")]

use modsecurity_rs::{Engine, Error, RuleSet, Transaction};

/// `SecRuleEngine On` is required for disruptive actions: without it the
/// engine evaluates rules but does not execute `deny`.
const DENY_GET: &str = concat!(
    "SecRuleEngine On\n",
    "SecRule REQUEST_METHOD \"@streq GET\" \"id:1001,phase:1,deny,status:403\"\n",
);

fn run_request_headers(rules: &RuleSet, method: &str, uri: &str) -> modsecurity_rs::Intervention {
    let engine = Engine::new().expect("engine init");
    let mut txn = Transaction::new(&engine, rules).expect("transaction");
    txn.process_connection(Some("127.0.0.1"), 12345, Some("10.0.0.1"), 80)
        .expect("process_connection");
    txn.process_uri(uri, method, "1.1").expect("process_uri");
    txn.add_request_header(b"Host", b"example.com")
        .expect("add_request_header");
    txn.process_request_headers()
        .expect("process_request_headers");
    txn.intervention()
}

#[test]
fn engine_init_and_identity() {
    let engine = Engine::new().expect("engine init");
    let who = engine.who_am_i().expect("who_am_i");
    assert!(!who.is_empty(), "who_am_i must be non-empty");
    engine
        .set_connector_info("modsecurity-rs/0.1.0 (engine test)")
        .expect("connector info");
}

#[test]
fn ruleset_reports_load_errors() {
    let rules = RuleSet::new().expect("rules set");
    // A SecRule without operator and actions must fail to load.
    let error = rules
        .add_plain("SecRule REQUEST_URI\n")
        .expect_err("invalid rule");
    let Error::RulesSet { code, message } = error else {
        unreachable!("expected RulesSet error");
    };
    assert!(code < 0, "load failure must be a negative code, got {code}");
    assert!(!message.is_empty(), "library error message must be present");
}

#[test]
fn directive_only_config_loads_with_zero_rules() {
    // A configuration without SecRule lines loads zero rules; the C API
    // returns 0 here, which is success, not failure.
    let rules = RuleSet::new().expect("rules set");
    rules
        .add_plain("SecRuleEngine On\n")
        .expect("directive-only configuration loads");
}

#[test]
fn deny_rule_enforces_on_matching_method() {
    let rules = RuleSet::new().expect("rules set");
    rules.add_plain(DENY_GET).expect("deny rule loads");

    let intervention = run_request_headers(&rules, "GET", "/protected");
    assert!(intervention.reported, "intervention must be reported");
    assert!(
        intervention.disruptive,
        "GET must be denied; got {intervention:?}"
    );
    assert_eq!(intervention.status, 403);
}

#[test]
fn deny_rule_ignores_non_matching_method() {
    let rules = RuleSet::new().expect("rules set");
    rules.add_plain(DENY_GET).expect("deny rule loads");

    let intervention = run_request_headers(&rules, "POST", "/protected");
    assert!(
        !intervention.disruptive,
        "POST must pass; got {intervention:?}"
    );
    assert_eq!(intervention.status, 200);
}

#[test]
fn deny_rule_without_engine_on_does_not_enforce() {
    // Same rule without `SecRuleEngine On`: the rule matches but the engine
    // does not execute the disruptive action.
    let rules = RuleSet::new().expect("rules set");
    rules
        .add_plain("SecRule REQUEST_METHOD \"@streq GET\" \"id:1001,phase:1,deny,status:403\"\n")
        .expect("deny rule loads");

    let intervention = run_request_headers(&rules, "GET", "/protected");
    assert!(
        !intervention.disruptive,
        "engine not On must not deny; got {intervention:?}"
    );
}

#[test]
fn deny_rule_loaded_from_file_enforces() {
    let dir = std::env::temp_dir().join(format!("msc-rs-engine-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let path = dir.join("deny-get.conf");
    std::fs::write(&path, DENY_GET).expect("write rule file");

    let rules = RuleSet::new().expect("rules set");
    rules
        .add_file(path.to_str().expect("utf-8 path"))
        .expect("rule file loads");
    std::fs::remove_file(&path).expect("remove rule file");

    let intervention = run_request_headers(&rules, "GET", "/protected");
    assert!(intervention.disruptive, "file-loaded rule must deny GET");
    assert_eq!(intervention.status, 403);
}

#[test]
fn transaction_lifecycle_without_rules() {
    let engine = Engine::new().expect("engine init");
    let rules = RuleSet::new().expect("rules set");
    let mut txn = Transaction::new(&engine, &rules).expect("transaction");

    txn.process_connection(Some("127.0.0.1"), 12345, Some("10.0.0.1"), 80)
        .expect("process_connection");
    txn.process_uri("/", "GET", "1.1").expect("process_uri");
    txn.add_request_header(b"Host", b"example.com")
        .expect("add_request_header");
    txn.process_request_headers()
        .expect("process_request_headers");

    let intervention = txn.intervention();
    assert!(!intervention.disruptive, "empty rules must not intervene");
    assert_eq!(intervention.status, 200);

    txn.append_request_body(b"hello")
        .expect("append_request_body");
    txn.process_request_body().expect("process_request_body");
    txn.process_response_headers(200, "HTTP/1.1")
        .expect("process_response_headers");
    txn.add_response_header(b"Content-Type", b"text/plain")
        .expect("add_response_header");
    txn.append_response_body(b"ok")
        .expect("append_response_body");
    txn.process_response_body().expect("process_response_body");
    txn.process_logging().expect("process_logging");
}

#[test]
fn transaction_with_fixed_id_runs() {
    let engine = Engine::new().expect("engine init");
    let rules = RuleSet::new().expect("rules set");
    let mut txn =
        Transaction::new_with_id(&engine, &rules, "test-txn-0001").expect("transaction with id");
    txn.process_connection(Some("127.0.0.1"), 1, Some("10.0.0.1"), 80)
        .expect("process_connection");
    txn.process_uri("/", "POST", "1.1").expect("process_uri");
    txn.process_request_headers()
        .expect("process_request_headers");
    txn.process_request_body().expect("process_request_body");
    txn.process_response_headers(200, "HTTP/1.1")
        .expect("process_response_headers");
    txn.process_response_body().expect("process_response_body");
    txn.process_logging().expect("process_logging");
}

#[test]
fn concurrent_rule_loading_is_sound() {
    // libmodsecurity's rule parser keeps process-global state; the safe
    // wrapper must serialize loads so that independent rule sets on
    // different threads parse correctly.
    let workers: Vec<_> = (0..8)
        .map(|worker| {
            std::thread::spawn(move || {
                for round in 0..25 {
                    let rules = RuleSet::new().expect("rules set");
                    let valid = format!(
                        "SecRule REQUEST_URI \"@beginsWith /w{worker}r{round}\" \"id:{},phase:1,pass\"\n",
                        10_000 + worker * 100 + round
                    );
                    rules
                        .add_plain(&valid)
                        .unwrap_or_else(|error| panic!("worker {worker} round {round}: {error}"));
                    let invalid = rules.add_plain("SecRule REQUEST_URI\n");
                    assert!(invalid.is_err(), "worker {worker} round {round}: invalid rule accepted");
                }
            })
        })
        .collect();
    for worker in workers {
        worker.join().expect("worker thread");
    }
}
