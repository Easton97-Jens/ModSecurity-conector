// SPDX-License-Identifier: Apache-2.0
//! Thread-owned Core Runtime sessions for the direct HAProxy HTX integration.
//!
//! This owner does not register host callbacks or claim a native HTX capability.
//! It keeps the original transaction and its runtime alive together. Native
//! handles remain on the creating thread; no Tokio runtime is started here.
#![forbid(unsafe_code)]

use modsecurity_connector_native_engine::{NativeOps, NativeOpsWeak};
use modsecurity_core::{
    decision::OwnedDecision,
    error::{Error, ErrorCode},
    modsecurity_engine::Ops,
    options::Phase4Mode,
    profile_registry,
    request::Request,
    runtime::connector_runtime::{Runtime, RuntimeConfig, RuntimeTransaction},
    transaction_contract::ErrorClass,
};
use std::{cell::RefCell, rc::Rc};

thread_local! {
    // A weak seed never prolongs native-engine lifetime or resurrects its
    // process reservation. Overlapping configurations share the initialized
    // native instance while retaining separate Core runtimes and rulesets.
    static ENGINE_SEED: RefCell<Option<NativeOpsWeak>> = const { RefCell::new(None) };
}

/// A configuration/runtime owner on the actual native engine thread.
/// Clones retain the same runtime; independently prepared configurations own
/// separate rulesets on the same live process engine.
#[derive(Clone)]
pub struct DirectEngine {
    runtime: Rc<Runtime<NativeOps>>,
}

impl DirectEngine {
    /// Validate and load an owned direct-profile configuration.
    ///
    /// # Errors
    /// The existing Core configuration/native loader refused startup, or the
    /// canonical profile cannot implement the requested phase-4 policy.
    /// Another thread's live engine cannot be borrowed through this seed.
    pub fn prepare(configuration: RuntimeConfig) -> Result<Self, String> {
        if configuration.connector_name() != "haproxy" {
            return Err("direct HAProxy configuration belongs to another connector".into());
        }
        let profile = *profile_registry::find("haproxy-htx")
            .ok_or("missing canonical direct HAProxy profile")?;
        if configuration.phase4_mode() == Phase4Mode::Strict
            && profile.strict_post_commit_action == 0
        {
            return Err("unsupported direct HAProxy phase-4 policy".into());
        }
        let mut ops = ENGINE_SEED
            .with(|slot| slot.borrow().as_ref().and_then(NativeOpsWeak::upgrade))
            .unwrap_or_else(|| NativeOps::new("haproxy"));
        let seed = if configuration.snapshot().enabled {
            let mut error = Error::new(ErrorCode::None);
            if ops.init(&mut error) == 0 {
                return Err(error
                    .message
                    .unwrap_or_else(|| "cannot initialize the HAProxy native engine".into()));
            }
            Some(ops.downgrade().map_err(str::to_owned)?)
        } else {
            None
        };
        let mut runtime = Runtime::from_configuration(configuration, |_| ops)?;
        if !runtime.set_transaction_profile(profile)
            || !runtime.set_event_integration_mode("htx-filter")
        {
            return Err("unsupported direct HAProxy runtime profile or phase-4 policy".into());
        }
        if let Some(seed) = seed {
            ENGINE_SEED.with(|slot| *slot.borrow_mut() = Some(seed));
        }
        Ok(Self {
            runtime: Rc::new(runtime),
        })
    }

    /// The validated configuration used by this owner.
    #[must_use]
    pub fn configuration(&self) -> &RuntimeConfig {
        self.runtime.configuration()
    }

    /// Begin P1 on the original Core streaming transaction.
    /// The supplied identity comes from the host, not a client request header.
    ///
    /// # Errors
    /// Core request/profile/identity validation, resource admission, native
    /// transaction setup or P1 processing failed.
    pub fn begin(
        &self,
        request: &Request<'_>,
        identity: &str,
        trusted_run_id: Option<&str>,
        decision: &mut OwnedDecision,
    ) -> Result<DirectSession, Error> {
        let session = Session::try_new(Rc::clone(&self.runtime), |runtime| match trusted_run_id {
            Some(run_id) => runtime.transaction_begin_request_stream_with_trusted_run_id(
                request,
                Some(identity),
                run_id,
                decision,
            ),
            None => runtime.transaction_begin_request_stream(request, Some(identity), decision),
        })?;
        Ok(DirectSession { session })
    }
}

type Transaction<'a> = RuntimeTransaction<'a, NativeOps>;
self_cell::self_cell!(
    struct Session {
        owner: Rc<Runtime<NativeOps>>,
        #[not_covariant]
        dependent: Transaction,
    }
);

/// Original native stream transaction, retaining its runtime through cleanup.
/// Core owns all phase, policy, cancellation and exactly-once finalization logic.
/// An unfinished owner records an unknown connector failure through Core before
/// cleanup; it invents no client abort and preserves already recorded causes.
pub struct DirectSession {
    session: Session,
}

impl Drop for DirectSession {
    fn drop(&mut self) {
        self.session.with_dependent_mut(|_, transaction| {
            let snapshot = transaction.snapshot();
            if !snapshot.finished && snapshot.contract.error_class == ErrorClass::None {
                let _ = transaction.fail(ErrorClass::Connector);
            }
        });
    }
}

impl DirectSession {
    /// Borrow the original Core transaction for bounded metadata inspection.
    pub fn with_transaction<R>(&self, call: impl FnOnce(&Transaction<'_>) -> R) -> R {
        self.session
            .with_dependent(|_, transaction| call(transaction))
    }

    /// Run one operation on the original Core transaction on its owner thread.
    /// Host callbacks must end this borrow before any reentrant host action.
    pub fn with_transaction_mut<R>(&mut self, call: impl FnOnce(&mut Transaction<'_>) -> R) -> R {
        self.session
            .with_dependent_mut(|_, transaction| call(transaction))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modsecurity_core::{
        decision::DecisionKind,
        headers::Header,
        phase::Phase,
        request::{Bytes, Endpoint},
        response::Response,
    };
    use std::{
        fs::{self, DirBuilder, OpenOptions},
        io::Write,
        os::unix::fs::{DirBuilderExt, OpenOptionsExt},
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "haproxy-direct-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            DirBuilder::new().mode(0o700).create(&path).unwrap();
            Self(path)
        }

        fn configuration(&self, rules: &str) -> RuntimeConfig {
            let path = self.0.join("rules.conf");
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)
                .unwrap();
            file.write_all(rules.as_bytes()).unwrap();
            RuntimeConfig::from_pairs(
                "haproxy",
                &[
                    ("enabled", "on"),
                    ("rules_file", path.to_str().unwrap()),
                    ("event_path", self.0.join("events.jsonl").to_str().unwrap()),
                    ("request_body_mode", "streaming"),
                    ("response_body_mode", "streaming"),
                    ("phase4_mode", "safe"),
                ],
            )
            .unwrap()
        }

        fn events(&self) -> Vec<serde_json::Value> {
            fs::read_to_string(self.0.join("events.jsonl"))
                .unwrap()
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            for name in ["rules.conf", "events.jsonl"] {
                let path = self.0.join(name);
                if path.exists() {
                    fs::remove_file(path).unwrap();
                }
            }
            fs::remove_dir(&self.0).unwrap();
        }
    }

    fn request() -> Request<'static> {
        Request {
            method: Some("GET"),
            uri: Some(b"/direct"),
            http_version: Some(b"1.1"),
            hostname: Some(b"example.test"),
            client: Endpoint {
                address: Some("192.0.2.1"),
                port: 40000,
            },
            server: Endpoint {
                address: Some("192.0.2.2"),
                port: 80,
            },
            ..Request::new()
        }
    }

    #[tokio::test(flavor = "current_thread")]
    async fn original_native_session_survives_config_owner_and_overlapping_rulesets() {
        let _owner = crate::NATIVE_SDK_TEST_OWNER.lock().await;
        let first = Fixture::new();
        let refused = Fixture::new();
        let second = Fixture::new();
        let engine = DirectEngine::prepare(first.configuration(
            "SecRuleEngine On\nSecAction \"id:885001,phase:1,pass,nolog,setvar:tx.direct_owner=original\"\nSecRule TX:direct_owner \"@streq original\" \"id:885003,phase:3,deny,status:403\"\n"
        )).unwrap();
        let mut decision = OwnedDecision::new();
        let mut original = engine
            .begin(
                &request(),
                "direct-original",
                Some("direct-native-component"),
                &mut decision,
            )
            .unwrap();
        drop(engine);
        // A failed replacement must release its own rules/engine lease while
        // leaving the original session and its native TX variables intact.
        assert!(
            DirectEngine::prepare(refused.configuration("NotAModSecurityDirective\n")).is_err()
        );
        // The outstanding original session retains the process engine. A new
        // config must share it without borrowing the first config's ruleset.
        let engine = DirectEngine::prepare(second.configuration("SecRuleEngine On\n")).unwrap();
        let mut allowed = engine
            .begin(
                &request(),
                "direct-separate",
                Some("direct-native-component"),
                &mut decision,
            )
            .unwrap();
        original
            .with_transaction_mut(|tx| tx.finish_request_body(&mut decision))
            .unwrap();
        let response = Response {
            status: 200,
            http_version: Some(b"HTTP/1.1"),
            headers: &[Header {
                name: b"content-type",
                value: Some(b"text/plain"),
            }],
            body: Bytes::EMPTY,
        };
        original
            .with_transaction_mut(|tx| tx.process_response_headers(&response, &mut decision))
            .unwrap();
        assert_eq!(decision.view().kind, DecisionKind::Deny);
        assert_eq!(decision.view().phase, Phase::ResponseHeaders);
        assert_eq!(decision.view().rule_id, Some("885003"));
        original.with_transaction_mut(|tx| tx.finish()).unwrap();
        allowed
            .with_transaction_mut(|tx| tx.finish_request_body(&mut decision))
            .unwrap();
        allowed
            .with_transaction_mut(|tx| tx.process_response_headers(&response, &mut decision))
            .unwrap();
        assert_eq!(decision.view().kind, DecisionKind::Allow);
        allowed
            .with_transaction_mut(|tx| tx.finish_response_body(&mut decision))
            .unwrap();
        allowed.with_transaction_mut(|tx| tx.finish()).unwrap();
        drop((original, allowed, engine));
        for fixture in [&first, &second] {
            assert_eq!(
                fixture
                    .events()
                    .iter()
                    .filter(|row| row["event"] == "transaction_cleanup")
                    .count(),
                1,
                "native event names: {:?}",
                fixture
                    .events()
                    .iter()
                    .map(|row| (&row["event"], &row["phase"], &row["message_id"]))
                    .collect::<Vec<_>>()
            );
        }
    }

    #[tokio::test(flavor = "current_thread")]
    async fn unfinished_drop_keeps_original_connector_cause_without_fake_client_or_eos() {
        let _owner = crate::NATIVE_SDK_TEST_OWNER.lock().await;
        let fixture = Fixture::new();
        let engine = DirectEngine::prepare(fixture.configuration("SecRuleEngine On\n")).unwrap();
        let mut decision = OwnedDecision::new();
        let original = engine
            .begin(
                &request(),
                "direct-unfinished",
                Some("direct-native-component"),
                &mut decision,
            )
            .unwrap();
        drop((original, engine));
        let events = fixture.events();
        assert_eq!(
            events
                .iter()
                .filter(|row| row["event"] == "transaction_cleanup")
                .count(),
            1,
            "native event names: {:?}",
            events
                .iter()
                .map(|row| (&row["event"], &row["phase"], &row["message_id"]))
                .collect::<Vec<_>>()
        );
        assert!(events.iter().any(|row| row["event"] == "connector_error"));
        assert!(events
            .iter()
            .all(|row| row["client_disconnected"] == false && row["eos_seen"] == false));
    }
}
