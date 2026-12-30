// SPDX-License-Identifier: Apache-2.0
//! HAProxy selection of the shared thread-owned native Core runtime.
#![forbid(unsafe_code)]

use modsecurity_connector_native_engine::host_runtime::HostRuntime;
pub use modsecurity_connector_native_engine::host_runtime::HostSession as DirectSession;
use modsecurity_core::{
    decision::OwnedDecision, error::Error, options::Phase4Mode, profile_registry, request::Request,
    runtime::connector_runtime::RuntimeConfig,
};

/// An owner for the exact canonical direct HAProxy profile.
#[derive(Clone)]
pub struct DirectEngine {
    runtime: HostRuntime,
}

impl DirectEngine {
    /// Load the direct profile on the current native-engine owner thread.
    ///
    /// # Errors
    /// Core configuration, unsupported profile/policy or native startup failed.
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
        Ok(Self {
            runtime: HostRuntime::prepare(configuration, "haproxy-htx")?,
        })
    }

    /// The validated configuration used by this owner.
    #[must_use]
    pub fn configuration(&self) -> &RuntimeConfig {
        self.runtime.configuration()
    }

    /// Begin P1 on the original Core transaction with a host-supplied identity.
    ///
    /// # Errors
    /// Core admission, native transaction setup or P1 processing failed.
    pub fn begin(
        &self,
        request: &Request<'_>,
        identity: &str,
        trusted_run_id: Option<&str>,
        decision: &mut OwnedDecision,
    ) -> Result<DirectSession, Error> {
        self.runtime
            .begin(request, identity, trusted_run_id, decision)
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
