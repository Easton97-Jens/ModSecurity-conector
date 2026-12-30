// SPDX-License-Identifier: Apache-2.0
//! Functional bounded-wait regression; a queue barrier never fakes an engine result.
use super::*;

fn occupied() -> (Owner, SyncSender<()>) {
    let owner = Owner::start(
        Configuration {
            servers: Vec::new(),
            fragments: Vec::new(),
        },
        || 1,
    )
    .unwrap();
    let client = owner.client();
    let release = occupy(&client);
    (owner, release)
}

fn occupy(client: &Client) -> SyncSender<()> {
    let (release, hold) = mpsc::sync_channel(1);
    let (entered, observed) = mpsc::sync_channel(1);
    assert!(client
        .queue
        .send(Message::Call(Box::new(move |_| {
            entered.send(()).unwrap();
            let _ = hold.recv_timeout(Duration::from_secs(2));
        })))
        .is_ok());
    observed.recv_timeout(Duration::from_secs(2)).unwrap();
    for _ in 0..MAX_QUEUED {
        assert!(client
            .queue
            .try_send(Message::Call(Box::new(|_| {})))
            .is_ok());
    }
    release
}

#[test]
fn saturated_submission_and_reply_share_one_deadline() {
    let (mut owner, release) = occupied();
    let mut client = owner.client();
    client.wait = Duration::from_millis(40);
    let start = Instant::now();
    let result = client.call(None, |_| Ok(()));
    let elapsed = start.elapsed();
    let _ = release.send(());
    owner.shutdown().unwrap();
    assert!(
        result.is_err(),
        "full submission queue escaped its call deadline"
    );
    assert!(
        elapsed < Duration::from_secs(1),
        "submission blocked outside its deadline: {elapsed:?}"
    );
}

#[test]
fn saturated_shutdown_returns_a_bounded_failure_and_then_drains() {
    let (mut owner, release) = occupied();
    owner.wait = Duration::from_millis(40);
    let start = Instant::now();
    let result = owner.shutdown();
    let elapsed = start.elapsed();
    let _ = release.send(());
    owner.wait = Duration::from_secs(2);
    owner.shutdown().unwrap();
    assert!(
        result.is_err(),
        "shutdown silently waited beyond its decision deadline"
    );
    assert!(
        elapsed < Duration::from_secs(1),
        "shutdown blocked outside its deadline: {elapsed:?}"
    );
}

fn native_transaction(complete: bool) -> (Owner, Transaction, std::path::PathBuf) {
    use modsecurity_core::{
        headers::Header, request::Endpoint, runtime::connector_runtime::PreparedEvents,
    };
    use std::{fs, os::unix::fs::DirBuilderExt};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let path = std::env::temp_dir().join(format!(
        "apache-reap-{}-{}",
        std::process::id(),
        super::super::next_identity(&NEXT).unwrap()
    ));
    fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
    let policy = ServerPolicy { enable: Some(true),
        rules: vec![RuleSource::Inline("SecRuleEngine On\nSecRequestBodyAccess On\nSecResponseBodyAccess On\nSecResponseBodyMimeType text/plain\n".into())],
        phase4_log_path: Some(path.join("events.jsonl").to_str().unwrap().into()), ..Default::default() };
    let events = PreparedEvents::open(&policy.runtime_configuration().unwrap()).unwrap();
    let owner = Owner::start(
        Configuration {
            servers: vec![ServerSpec {
                id: 1,
                policy: policy.clone(),
                events: BTreeMap::from([(policy.phase4_log_path.clone(), events)]),
            }],
            fragments: Vec::new(),
        },
        || 1,
    )
    .unwrap();
    let client = owner.client();
    let request_headers = [Header {
        name: b"Host",
        value: Some(b"example.test"),
    }];
    let request = Request {
        method: Some("GET"),
        uri: Some(b"/reap"),
        http_version: Some(b"HTTP/1.1"),
        hostname: Some(b"example.test"),
        headers: &request_headers,
        client: Endpoint {
            address: Some("192.0.2.1"),
            port: 4321,
        },
        server: Endpoint {
            address: Some("192.0.2.2"),
            port: 80,
        },
        ..Request::new()
    };
    let (mut transaction, decision) = client
        .begin(
            1,
            policy,
            Vec::new(),
            &request,
            "owned-reap",
            Some("apache-reap-test"),
            0,
        )
        .unwrap();
    assert_eq!(
        decision.view().kind,
        modsecurity_core::decision::DecisionKind::Allow
    );
    if complete {
        transaction.finish_request_body().unwrap();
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
            .append_response_body(b"real native response")
            .unwrap();
        transaction.finish_response_body().unwrap();
    }
    assert_eq!(
        client.call(None, |state| Ok(state.active.len())).unwrap(),
        1
    );
    (owner, transaction, path)
}

fn verify_native_reap(finish: bool) {
    let _serial = super::super::NATIVE_TEST
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let (mut owner, mut transaction, path) = native_transaction(finish);
    let client = owner.client();
    let release = occupy(&client);
    transaction.client.wait = Duration::from_millis(40);
    let failed_finish = if finish {
        transaction.finish().is_err()
    } else {
        true
    };
    let repeated = Instant::now();
    let repeat_failed = !finish || transaction.finish().is_err();
    let repeat_elapsed = repeated.elapsed();
    drop(transaction);
    let _ = release.send(());
    let active = client.call(None, |state| Ok(state.active.len())).unwrap();
    let before = std::fs::read_to_string(path.join("events.jsonl")).unwrap();
    owner.shutdown().unwrap();
    let after = std::fs::read_to_string(path.join("events.jsonl")).unwrap();
    std::fs::remove_dir_all(path).unwrap();
    assert!(
        failed_finish,
        "saturated finish unexpectedly claimed P5 completion"
    );
    assert!(repeat_failed, "failed P5 was hidden by a successful repeat");
    assert!(
        repeat_elapsed < Duration::from_secs(1),
        "failed finish repeated the full RPC wait"
    );
    assert_eq!(
        active, 0,
        "native TX slot was lost when cleanup could not enter the full queue"
    );
    assert_eq!(
        before
            .lines()
            .filter(|row| row.contains("\"event\":\"transaction_cleanup\""))
            .count(),
        1,
        "cleanup must execute on the original owner before its shutdown"
    );
    let cleanup = before
        .lines()
        .find(|row| row.contains("\"event\":\"transaction_cleanup\""))
        .unwrap();
    assert!(cleanup.contains("\"transaction_id\":\"owned-reap\""));
    assert!(cleanup.contains(if finish {
        "\"cleanup_reason\":\"transaction_error\""
    } else {
        "\"cleanup_reason\":\"client_cancel\""
    }));
    assert_eq!(
        before, after,
        "shutdown duplicated an already reaped transaction"
    );
}

#[test]
fn saturated_finish_reaps_the_real_native_transaction_once() {
    verify_native_reap(true);
}

#[test]
fn saturated_drop_reaps_the_real_native_transaction_once() {
    verify_native_reap(false);
}

#[test]
fn drop_after_shutdown_deadline_does_not_wait_a_second_time() {
    let (mut owner, release) = occupied();
    owner.wait = Duration::from_millis(40);
    let result = owner.shutdown();
    let client = owner.client();
    let start = Instant::now();
    drop(owner);
    let elapsed = start.elapsed();
    let _ = release.send(());
    let (lock, changed) = &*client.wake;
    let mut completed = lock.lock().unwrap_or_else(PoisonError::into_inner);
    while !*completed {
        let (next, wait) = changed
            .wait_timeout(completed, Duration::from_secs(2))
            .unwrap_or_else(PoisonError::into_inner);
        completed = next;
        assert!(!wait.timed_out(), "released owner survived test cleanup");
    }
    assert!(result.is_err());
    assert!(
        elapsed < Duration::from_secs(1),
        "Drop repeated the already expired shutdown wait: {elapsed:?}"
    );
}
