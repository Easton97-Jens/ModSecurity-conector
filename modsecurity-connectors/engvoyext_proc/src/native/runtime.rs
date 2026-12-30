// SPDX-License-Identifier: Apache-2.0
//! Operator-selected shared Runtime, constructed only on the native owner.

use modsecurity_connector_native_engine::NativeOps;
use modsecurity_core::{
    body_policy::BodyMode,
    profile_registry,
    runtime::connector_runtime::{Runtime, RuntimeConfig},
};
use zeroize::Zeroizing;

pub(super) enum Selection {
    Rules(String),
    Configuration(String),
    WorkerConfiguration(String, usize),
}

pub(super) struct Backend {
    pub(super) runtime: Runtime<NativeOps>,
    pub(super) run_id: Option<Zeroizing<String>>,
}

impl Backend {
    pub(super) fn load(selection: Selection, profile_name: &str) -> Result<Self, String> {
        let profile = *profile_registry::find(profile_name)
            .filter(|profile| {
                profile.connector_id == Some("envoy")
                    && matches!(
                        profile.profile_name,
                        Some("envoy-ext-proc" | "envoy-ext-authz")
                    )
            })
            .ok_or("unsupported canonical Envoy native profile")?;
        let run_id = match std::env::var("MSCONNECTOR_ENVOY_NATIVE_RUN_ID") {
            Ok(value) if value.is_empty() => None,
            Ok(value) if valid_run_id(&value) => Some(Zeroizing::new(value)),
            Err(std::env::VarError::NotPresent) => None,
            _ => return Err("invalid operator Envoy native run identifier".to_owned()),
        };
        let native = match selection {
            Selection::Rules(rules) => RuntimeConfig::from_pairs(
                "envoy",
                &[
                    ("enabled", "on"),
                    ("rules_file", &rules),
                    ("transaction_id_header", "x-request-id"),
                    ("request_body_mode", "streaming"),
                    ("response_body_mode", "streaming"),
                    // Retain the preexisting rules-only entry's late policy.
                    ("phase4_mode", "off"),
                ],
            )
            .and_then(|configuration| {
                Runtime::from_configuration(configuration, |_| NativeOps::new("envoy"))
            }),
            Selection::Configuration(path) => {
                Runtime::create("envoy", &path, |_| NativeOps::new("envoy"))
            }
            Selection::WorkerConfiguration(path, index) => RuntimeConfig::load("envoy", &path)
                .and_then(|configuration| {
                    configuration.with_event_partition(&format!("{index}-{}", std::process::id()))
                })
                .and_then(|configuration| {
                    Runtime::from_configuration(configuration, |_| NativeOps::new("envoy"))
                }),
        };
        let mut runtime =
            native.map_err(|_| "native Runtime configuration/rules startup failed".to_owned())?;
        if !matches!(
            runtime.configuration().request_body_mode(),
            BodyMode::Streaming | BodyMode::Buffered
        ) || runtime.configuration().response_body_mode() != BodyMode::Streaming
        {
            return Err("Envoy ext_proc requires streaming or buffered request bodies and streaming response bodies".to_owned());
        }
        if !runtime.set_event_integration_mode(
            profile
                .host_adapter_id
                .ok_or("missing canonical Envoy adapter identity")?,
        ) || !runtime.set_transaction_profile(profile)
        {
            return Err("canonical Envoy native profile setup failed".to_owned());
        }
        Ok(Self { runtime, run_id })
    }
}

fn valid_run_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 80
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operator_run_identity_keeps_the_native_bridge_boundary() {
        assert!(valid_run_id("operator_run-1.0"));
        assert!(valid_run_id(&"x".repeat(80)));
        for value in ["", "run:other", "run\nother", "\"run\"", &"x".repeat(81)] {
            assert!(!valid_run_id(value));
        }
    }
}
