// SPDX-License-Identifier: Apache-2.0
//! Apache main and location configuration structures.
#![forbid(unsafe_code)]

/// A failed or unknown host query cannot silently select a runtime model.
pub(crate) fn mpm_query_allows_native_owner(query_status: i32, threaded: i32) -> bool {
    query_status == 0 && matches!(threaded, 0 | 1)
}

/// Apache main configuration (one per process).
#[derive(Debug, Default, Clone)]
pub struct ApacheMainConf {
    /// Whether the ModSecurity engine is enabled globally.
    pub enable: bool,
    /// Path to the rules file (from `ModSecurityRulesFile` directive).
    pub rules_file: Option<String>,
    /// Whether to use the Apache error log for ModSecurity messages.
    pub use_error_log: bool,
}

/// Apache location/directory configuration (one per directory block).
#[derive(Debug, Default, Clone)]
pub struct ApacheLocConf {
    /// Whether the ModSecurity engine is enabled for this location.
    pub enable: bool,
    /// Path to the rules file for this location (overrides main config).
    pub rules_file: Option<String>,
    /// Phase-4 mode: 0 = off, 1 = on, 2 = detection_only.
    pub phase4_mode: u32,
    /// Engine call budget in milliseconds (0 = disabled).
    pub engine_call_budget_ms: u32,
    /// Path to the phase-4 audit log file.
    pub phase4_log_path: Option<String>,
}

/// Native scalar/rule policy for server/vhost and merged Directory/Location
/// scopes. The retained public mapping helpers remain separate from this path.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ServerPolicy {
    pub enable: Option<bool>,
    pub use_error_log: Option<bool>,
    pub rules: Vec<RuleSource>,
    pub transaction_id: Option<String>,
    pub transaction_expr: Option<usize>,
    pub phase4_mode: Option<modsecurity_core::options::Phase4Mode>,
    pub phase4_log_path: Option<String>,
    pub event_run_id: Option<String>,
    pub engine_call_budget_ms: Option<u32>,
    pub response_body_mode: Option<crate::buffered::ResponseMode>,
    pub response_capture_limit: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RuleSource {
    Inline(String),
    File(String),
}

impl ServerPolicy {
    pub(crate) fn inherit(&mut self, parent: &Self) {
        self.enable = self.enable.or(parent.enable);
        self.use_error_log = self.use_error_log.or(parent.use_error_log);
        self.phase4_mode = self.phase4_mode.or(parent.phase4_mode);
        self.response_body_mode = self.response_body_mode.or(parent.response_body_mode);
        self.response_capture_limit = self
            .response_capture_limit
            .or(parent.response_capture_limit);
        self.engine_call_budget_ms = self.engine_call_budget_ms.or(parent.engine_call_budget_ms);
        if self.transaction_id.is_none() && self.transaction_expr.is_none() {
            self.transaction_id.clone_from(&parent.transaction_id);
            self.transaction_expr = parent.transaction_expr;
        }
        if self.phase4_log_path.is_none() {
            self.phase4_log_path.clone_from(&parent.phase4_log_path);
        }
        if self.event_run_id.is_none() {
            self.event_run_id.clone_from(&parent.event_run_id);
        }
        let mut rules = parent.rules.clone();
        rules.append(&mut self.rules);
        self.rules = rules;
    }

    /// The connector spool bound is independent of native SecResponseBodyLimit.
    /// Buffered mode requires an explicit bound; streaming remains the default.
    pub(crate) fn capture_limit(&self) -> Result<Option<usize>, String> {
        if self.response_body_mode.unwrap_or_default() == crate::buffered::ResponseMode::Streaming {
            return Ok(None);
        }
        self.response_capture_limit
            .filter(|value| *value != 0 && *value <= crate::buffered::CHILD_BYTES)
            .map(Some)
            .ok_or_else(|| {
                "buffered Apache response requires a capture limit in 1..=67108864".into()
            })
    }

    pub(crate) fn runtime_configuration(
        &self,
    ) -> Result<modsecurity_core::runtime::connector_runtime::RuntimeConfig, String> {
        use modsecurity_core::{options::Phase4Mode, runtime::connector_runtime::RuntimeConfig};
        let response_mode = if self.capture_limit()?.is_some() {
            "buffered"
        } else {
            "streaming"
        };
        let mode = match self.phase4_mode.unwrap_or(Phase4Mode::Off) {
            Phase4Mode::Safe => "safe",
            Phase4Mode::Strict => "strict",
            Phase4Mode::Off | Phase4Mode::Unset => "off",
        };
        let mut pairs = vec![
            (
                "enabled",
                if self.enable == Some(true) {
                    "on"
                } else {
                    "off"
                },
            ),
            (
                "use_error_log",
                if self.use_error_log == Some(false) {
                    "off"
                } else {
                    "on"
                },
            ),
            ("request_body_mode", "streaming"),
            ("response_body_mode", response_mode),
            ("phase4_mode", mode),
        ];
        if let Some(first) = self.rules.first() {
            pairs.push(match first {
                RuleSource::Inline(value) => ("rules_inline", value),
                RuleSource::File(value) => ("rules_file", value),
            });
        }
        if let Some(value) = self.phase4_log_path.as_deref() {
            pairs.push(("event_path", value));
        }
        if let Some(value) = self.transaction_id.as_deref() {
            pairs.push(("transaction_id", value));
        }
        RuntimeConfig::from_pairs("apache", &pairs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_mpm_admission_requires_a_successful_known_threading_query() {
        assert!(mpm_query_allows_native_owner(0, 0), "Prefork is admitted");
        assert!(
            mpm_query_allows_native_owner(0, 1),
            "Worker/Event use the prepared child owner"
        );
        for (status, threaded) in [(1, 0), (1, 1), (-1, 0), (0, -1), (0, 2)] {
            assert!(!mpm_query_allows_native_owner(status, threaded));
        }
    }

    #[test]
    fn virtual_host_off_and_expression_override_parent_static_id() {
        let parent = ServerPolicy {
            enable: Some(true),
            transaction_id: Some("parent".into()),
            rules: vec![RuleSource::File("parent.conf".into())],
            ..Default::default()
        };
        let mut child = ServerPolicy {
            enable: Some(false),
            transaction_expr: Some(1),
            rules: vec![RuleSource::Inline("SecRuleEngine On".into())],
            ..Default::default()
        };
        child.inherit(&parent);
        assert_eq!(child.enable, Some(false));
        assert_eq!(child.transaction_id, None);
        assert_eq!(child.transaction_expr, Some(1));
        assert_eq!(child.rules[0], parent.rules[0]);
        assert_eq!(child.rules.len(), 2);
    }

    #[test]
    fn native_policy_uses_core_validation_and_off_keeps_body_inspection() {
        let mut policy = ServerPolicy {
            enable: Some(true),
            ..Default::default()
        };
        assert!(policy.runtime_configuration().is_err());
        policy
            .rules
            .push(RuleSource::Inline("SecRuleEngine On".into()));
        let configuration = policy.runtime_configuration().unwrap();
        assert_eq!(
            configuration.snapshot().phase4_mode,
            modsecurity_core::options::Phase4Mode::Off
        );
        assert_eq!(
            configuration.response_body_mode(),
            modsecurity_core::body_policy::BodyMode::Streaming
        );
    }
    #[test]
    fn buffered_capture_is_explicit_bounded_and_inherited_with_mode() {
        let parent = ServerPolicy {
            response_body_mode: Some(crate::buffered::ResponseMode::Buffered),
            response_capture_limit: Some(26),
            ..Default::default()
        };
        let mut child = ServerPolicy::default();
        child.inherit(&parent);
        assert_eq!(child.capture_limit().unwrap(), Some(26));
        child.response_body_mode = Some(crate::buffered::ResponseMode::Streaming);
        assert_eq!(child.capture_limit().unwrap(), None);
        let missing = ServerPolicy {
            response_capture_limit: None,
            ..parent.clone()
        };
        assert!(missing.capture_limit().is_err());
        let excessive = ServerPolicy {
            response_capture_limit: Some(crate::buffered::CHILD_BYTES + 1),
            ..parent
        };
        assert!(excessive.capture_limit().is_err());
        assert_eq!(ServerPolicy::default().capture_limit().unwrap(), None);
    }

    #[test]
    fn core_and_host_choose_the_same_buffered_mode_without_rewriting_native_limits() {
        let policy = ServerPolicy {
            enable: Some(true),
            rules: vec![RuleSource::Inline("SecRuleEngine On".into())],
            response_body_mode: Some(crate::buffered::ResponseMode::Buffered),
            response_capture_limit: Some(26),
            ..Default::default()
        };
        assert_eq!(policy.capture_limit().unwrap(), Some(26));
        assert_eq!(
            policy.runtime_configuration().unwrap().response_body_mode(),
            modsecurity_core::body_policy::BodyMode::Buffered
        );
        let missing = ServerPolicy {
            response_capture_limit: None,
            ..policy
        };
        assert!(missing.runtime_configuration().is_err());
    }
}
