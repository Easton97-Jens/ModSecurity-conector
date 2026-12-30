// SPDX-License-Identifier: Apache-2.0
//! Engine-backend tests (`engine` feature) against libModSecurity >= 3.0.18.
//!
//! They pin, against the real library:
//! - the version baseline (v3.0.18 or newer);
//! - the return-value conventions (transaction calls: 1 = success;
//!   body appends: 1 accepted, 0 = ProcessPartial limit reached; rules
//!   calls: negative = error, otherwise the number of rules loaded);
//! - the request-method semantics of the third `msc_process_uri` parameter;
//! - that a deny rule enforces only for a matching request and only with
//!   `SecRuleEngine On`, and that the intervention is reported once;
//! - the v3.0.18 rule-id API;
//! - that concurrent rule loading, rule-set cleanup with `SecDebugLog` and
//!   transactions on other threads are sound under the wrapper's lock.
#![cfg(feature = "engine")]

use modsecurity_rs::{BodyAppend, Engine, Error, RuleSet, Transaction};

/// `SecRuleEngine On` is required for disruptive actions: without it the
/// engine evaluates rules but does not execute `deny`.
const DENY_GET: &str = concat!(
    "SecRuleEngine On\n",
    "SecRule REQUEST_METHOD \"@streq GET\" \"id:1001,phase:1,deny,status:403\"\n",
);

fn start(txn: &mut Transaction<'_>, method: &str, uri: &str) {
    txn.process_connection("127.0.0.1", 12345, "10.0.0.1", 80)
        .expect("process_connection");
    txn.process_uri(uri, method, "1.1").expect("process_uri");
    txn.add_request_header(b"Host", b"example.com")
        .expect("add_request_header");
    txn.process_request_headers()
        .expect("process_request_headers");
}

fn scratch_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("msc-rs-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

#[test]
fn engine_is_libmodsecurity_3_0_18_or_newer() {
    let engine = Engine::new().expect("engine init");
    let who = engine.who_am_i().expect("who_am_i");
    let version = who
        .strip_prefix("ModSecurity v")
        .and_then(|rest| rest.split_whitespace().next())
        .unwrap_or_else(|| panic!("unexpected who_am_i: {who}"));
    eprintln!("LIBMODSECURITY_RUNTIME_VERSION={version}");
    let parts: Vec<u32> = version
        .split('.')
        .map(|part| part.parse().expect("numeric version part"))
        .collect();
    assert!(
        parts.as_slice() >= [3, 0, 18].as_slice(),
        "linked libModSecurity {version} is older than 3.0.18"
    );
    engine
        .set_connector_info("modsecurity-rs/0.1.0 (engine test)")
        .expect("connector info");
}

#[test]
fn ruleset_reports_load_errors() {
    let rules = RuleSet::new().expect("rules set");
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
    let rules = RuleSet::new().expect("rules set");
    rules
        .add_plain("SecRuleEngine On\n")
        .expect("directive-only configuration loads");
}

#[test]
fn deny_rule_enforces_on_matching_method_and_logs_its_id() {
    let engine = Engine::new().expect("engine init");
    let rules = RuleSet::new().expect("rules set");
    rules.add_plain(DENY_GET).expect("deny rule loads");
    let mut txn = Transaction::new(&engine, &rules).expect("transaction");
    start(&mut txn, "GET", "/protected");

    let intervention = txn.intervention();
    assert!(intervention.reported);
    assert!(
        intervention.disruptive,
        "GET must be denied; got {intervention:?}"
    );
    assert_eq!(intervention.status, 403);
    assert_eq!(txn.logged_rule_ids(), vec![1001]);
}

#[test]
fn deny_rule_ignores_non_matching_method() {
    let engine = Engine::new().expect("engine init");
    let rules = RuleSet::new().expect("rules set");
    rules.add_plain(DENY_GET).expect("deny rule loads");
    let mut txn = Transaction::new(&engine, &rules).expect("transaction");
    start(&mut txn, "POST", "/protected");

    let intervention = txn.intervention();
    assert!(
        !intervention.disruptive,
        "POST must pass; got {intervention:?}"
    );
    assert_eq!(intervention.status, 200);
    assert!(txn.logged_rule_ids().is_empty());
}

#[test]
fn deny_rule_without_engine_on_does_not_enforce() {
    let engine = Engine::new().expect("engine init");
    let rules = RuleSet::new().expect("rules set");
    rules
        .add_plain("SecRule REQUEST_METHOD \"@streq GET\" \"id:1001,phase:1,deny,status:403\"\n")
        .expect("deny rule loads");
    let mut txn = Transaction::new(&engine, &rules).expect("transaction");
    start(&mut txn, "GET", "/protected");

    let intervention = txn.intervention();
    assert!(
        !intervention.disruptive,
        "engine not On must not deny; got {intervention:?}"
    );
}

#[test]
fn intervention_is_reported_once() {
    let engine = Engine::new().expect("engine init");
    let rules = RuleSet::new().expect("rules set");
    rules.add_plain(DENY_GET).expect("deny rule loads");
    let mut txn = Transaction::new(&engine, &rules).expect("transaction");
    start(&mut txn, "GET", "/protected");

    assert!(txn.intervention().disruptive);
    let second = txn.intervention();
    assert!(!second.disruptive, "second fetch reports none: {second:?}");
    assert!(!second.reported);
}

#[test]
fn deny_rule_loaded_from_file_enforces() {
    let dir = scratch_dir("file-rule");
    let path = dir.join("deny-get.conf");
    std::fs::write(&path, DENY_GET).expect("write rule file");

    let engine = Engine::new().expect("engine init");
    let rules = RuleSet::new().expect("rules set");
    rules
        .add_file(path.to_str().expect("utf-8 path"))
        .expect("rule file loads");
    std::fs::remove_file(&path).expect("remove rule file");

    let mut txn = Transaction::new(&engine, &rules).expect("transaction");
    start(&mut txn, "GET", "/protected");
    let intervention = txn.intervention();
    assert!(intervention.disruptive, "file-loaded rule must deny GET");
    assert_eq!(intervention.status, 403);
}

#[test]
fn redirect_url_keeps_the_exact_bytes() {
    let engine = Engine::new().expect("engine init");
    let rules = RuleSet::new().expect("rules set");
    rules
        .add_plain(concat!(
            "SecRuleEngine On\n",
            "SecRule REQUEST_HEADERS:X-T \"@rx .\" ",
            "\"id:3001,phase:1,redirect:'http://x.example/?t=%{REQUEST_HEADERS.X-T}'\"\n",
        ))
        .expect("redirect rule loads");
    let mut txn = Transaction::new(&engine, &rules).expect("transaction");
    txn.process_connection("127.0.0.1", 1, "10.0.0.1", 80)
        .expect("process_connection");
    txn.process_uri("/", "GET", "1.1").expect("process_uri");
    txn.add_request_header(b"X-T", b"a\xffb")
        .expect("add_request_header");
    txn.process_request_headers()
        .expect("process_request_headers");

    let intervention = txn.intervention();
    assert!(
        intervention.disruptive,
        "redirect expected: {intervention:?}"
    );
    assert_eq!(
        intervention.url.as_deref(),
        Some(&b"http://x.example/?t=a\xffb"[..])
    );
}

fn body_limit_rules(action: &str) -> RuleSet {
    let rules = RuleSet::new().expect("rules set");
    rules
        .add_plain(&format!(
            "SecRuleEngine On\nSecRequestBodyAccess On\nSecRequestBodyLimit 16\n\
             SecRequestBodyLimitAction {action}\n"
        ))
        .expect("body limit config loads");
    rules
}

#[test]
fn request_body_limit_with_process_partial_is_not_an_error() {
    let engine = Engine::new().expect("engine init");
    let rules = body_limit_rules("ProcessPartial");
    let mut txn = Transaction::new(&engine, &rules).expect("transaction");
    start(&mut txn, "POST", "/upload");

    assert_eq!(
        txn.append_request_body(&[b'a'; 32])
            .expect("append is not an error"),
        BodyAppend::LimitReachedProcessPartial
    );
    assert_eq!(
        txn.request_body_length(),
        16,
        "ProcessPartial keeps the body up to the limit"
    );
    txn.process_request_body()
        .expect("partial body is processed");
    assert!(!txn.intervention().disruptive);
}

#[test]
fn request_body_length_counts_the_accepted_bytes() {
    let engine = Engine::new().expect("engine init");
    let rules = body_limit_rules("ProcessPartial");
    let mut txn = Transaction::new(&engine, &rules).expect("transaction");
    start(&mut txn, "POST", "/upload");

    assert_eq!(txn.request_body_length(), 0);
    assert_eq!(
        txn.append_request_body(b"abc").expect("append"),
        BodyAppend::Accepted
    );
    assert_eq!(
        txn.append_request_body(b"defg").expect("append"),
        BodyAppend::Accepted
    );
    assert_eq!(txn.request_body_length(), 7);
}

#[test]
fn request_body_limit_with_reject_sets_an_intervention() {
    let engine = Engine::new().expect("engine init");
    let rules = body_limit_rules("Reject");
    let mut txn = Transaction::new(&engine, &rules).expect("transaction");
    start(&mut txn, "POST", "/upload");

    assert_eq!(
        txn.append_request_body(&[b'a'; 32]).expect("append"),
        BodyAppend::Accepted
    );
    let intervention = txn.intervention();
    assert!(
        intervention.disruptive,
        "Reject must block: {intervention:?}"
    );
    assert_eq!(intervention.status, 403);
}

#[test]
fn string_arguments_with_interior_nul_are_rejected() {
    let engine = Engine::new().expect("engine init");
    let rules = RuleSet::new().expect("rules set");
    let mut txn = Transaction::new(&engine, &rules).expect("transaction");
    assert!(matches!(
        txn.set_request_hostname("example.com\0tail"),
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        txn.process_connection("127.0.0.1\0", 1, "10.0.0.1", 80),
        Err(Error::InvalidInput(_))
    ));
    txn.set_request_hostname("example.com")
        .expect("valid hostname");
}

#[test]
fn request_body_from_missing_file_is_an_input_error() {
    let engine = Engine::new().expect("engine init");
    let rules = RuleSet::new().expect("rules set");
    let mut txn = Transaction::new(&engine, &rules).expect("transaction");
    start(&mut txn, "POST", "/");
    assert!(matches!(
        txn.request_body_from_file("/nonexistent/modsecurity-rs/body"),
        Err(Error::InvalidInput(_))
    ));
}

#[test]
fn transaction_lifecycle_without_rules() {
    let engine = Engine::new().expect("engine init");
    let rules = RuleSet::new().expect("rules set");
    let mut txn = Transaction::new(&engine, &rules).expect("transaction");
    start(&mut txn, "GET", "/");
    txn.set_request_hostname("example.com")
        .expect("set_request_hostname");

    let intervention = txn.intervention();
    assert!(!intervention.disruptive, "empty rules must not intervene");
    assert_eq!(intervention.status, 200);

    assert_eq!(
        txn.append_request_body(b"hello")
            .expect("append_request_body"),
        BodyAppend::Accepted
    );
    txn.process_request_body().expect("process_request_body");
    txn.process_response_headers(200, "HTTP/1.1")
        .expect("process_response_headers");
    txn.add_response_header(b"Content-Type", b"text/plain")
        .expect("add_response_header");
    assert_eq!(
        txn.append_response_body(b"ok")
            .expect("append_response_body"),
        BodyAppend::Accepted
    );
    txn.process_response_body().expect("process_response_body");
    txn.update_status_code(200).expect("update_status_code");
    txn.process_logging().expect("process_logging");
}

#[test]
fn transaction_with_fixed_id_runs() {
    let engine = Engine::new().expect("engine init");
    let rules = RuleSet::new().expect("rules set");
    let mut txn =
        Transaction::new_with_id(&engine, &rules, "test-txn-0001").expect("transaction with id");
    start(&mut txn, "POST", "/");
    txn.process_request_body().expect("process_request_body");
    txn.process_response_headers(200, "HTTP/1.1")
        .expect("process_response_headers");
    txn.process_response_body().expect("process_response_body");
    txn.process_logging().expect("process_logging");
}

#[test]
fn concurrent_rule_loading_is_sound() {
    // The rule parser keeps process-global state; the wrapper serializes
    // loads so that independent rule sets on different threads parse
    // correctly. Without the lock this crashed with SIGSEGV.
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
                    assert!(
                        invalid.is_err(),
                        "worker {worker} round {round}: invalid rule accepted"
                    );
                }
            })
        })
        .collect();
    for worker in workers {
        worker.join().expect("worker thread");
    }
}

#[test]
fn rule_reload_with_debug_log_while_transactions_run_is_sound() {
    // Rule loading and rule-set cleanup with SecDebugLog modify the
    // process-wide shared-files map that every transaction call reads. An
    // FFI review crashed this pattern (SIGSEGV within about a second) before
    // transactions took the read side of the wrapper's lock.
    let dir = scratch_dir("shared-files");
    let log = dir.join("debug.log");
    let config = format!(
        "SecRuleEngine On\nSecDebugLog {}\nSecDebugLogLevel 9\n\
         SecRule REQUEST_URI \"@beginsWith /x\" \"id:2001,phase:1,pass,log\"\n",
        log.display()
    );
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));

    let reloader = {
        let dir = dir.clone();
        let stop = std::sync::Arc::clone(&stop);
        std::thread::spawn(move || {
            let mut rounds = 0_u32;
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                // A new log file per round inserts and erases entries of the
                // process-wide shared-files map. Without the read side of the
                // lock this crashed with SIGSEGV in 3 of 3 release runs.
                let reload_config = format!(
                    "SecDebugLog {}\nSecDebugLogLevel 9\n",
                    dir.join(format!("reload-{}.log", rounds % 64)).display()
                );
                let rules = RuleSet::new().expect("rules set");
                rules.add_plain(&reload_config).expect("reload");
                drop(rules);
                rounds += 1;
            }
            rounds
        })
    };

    let engine = Engine::new().expect("engine init");
    let rules = RuleSet::new().expect("rules set");
    rules.add_plain(&config).expect("rules load");
    let started = std::time::Instant::now();
    let mut transactions = 0_u32;
    while started.elapsed() < std::time::Duration::from_millis(1500) {
        let mut txn = Transaction::new(&engine, &rules).expect("transaction");
        start(&mut txn, "GET", "/x");
        txn.process_logging().expect("process_logging");
        transactions += 1;
    }
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let rounds = reloader.join().expect("reloader thread");
    assert!(transactions > 0 && rounds > 0);
    let _ = std::fs::remove_dir_all(&dir);
}
