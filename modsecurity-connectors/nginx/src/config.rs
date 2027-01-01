// SPDX-License-Identifier: Apache-2.0
//! Owned NGINX scope configuration. No request or configuration-pool borrows.
#![forbid(unsafe_code)]

use modsecurity_core::{
    body_policy::{self, BodyMode},
    options::Phase4Mode,
    runtime::connector_runtime::RuntimeConfig,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleSource {
    Inline(String),
    File(String),
}

/// Effective policies are interned during configuration, before workers fork.
#[derive(Default)]
#[cfg(not(test))]
pub struct NgxMainConf {
    pub(crate) locations: Vec<NgxLocConf>,
    pub(crate) runtimes: Vec<
        std::rc::Rc<
            modsecurity_core::runtime::connector_runtime::Runtime<
                modsecurity_connector_native_engine::NativeOps,
            >,
        >,
    >,
}

/// Optional scalars distinguish explicit `off` from an inherited value.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct NgxLocConf {
    pub enable: Option<bool>,
    pub use_error_log: Option<bool>,
    pub rules: Vec<RuleSource>,
    pub transaction_id: Option<String>,
    /// Optional trusted orchestration identity, supplied by host configuration.
    pub event_run_id: Option<String>,
    pub phase4_mode: Option<Phase4Mode>,
    /// Both modes keep the existing streaming default unless explicitly set.
    pub request_body_mode: Option<BodyMode>,
    pub response_body_mode: Option<BodyMode>,
    /// Buffered responses require an explicit worker-owned private directory.
    pub response_spool_dir: Option<String>,
    pub response_capture_limit: Option<u64>,
    pub engine_call_budget_ms: Option<u32>,
    pub phase4_log_path: Option<String>,
    #[cfg(not(test))]
    pub(crate) runtime_id: Option<usize>,
}

impl NgxLocConf {
    pub(crate) fn inherit(&mut self, parent: &Self) {
        self.enable = self.enable.or(parent.enable);
        self.use_error_log = self.use_error_log.or(parent.use_error_log);
        self.phase4_mode = self.phase4_mode.or(parent.phase4_mode);
        self.request_body_mode = self.request_body_mode.or(parent.request_body_mode);
        self.response_body_mode = self.response_body_mode.or(parent.response_body_mode);
        self.response_capture_limit = self
            .response_capture_limit
            .or(parent.response_capture_limit);
        if self.response_spool_dir.is_none() {
            self.response_spool_dir
                .clone_from(&parent.response_spool_dir);
        }
        self.engine_call_budget_ms = self.engine_call_budget_ms.or(parent.engine_call_budget_ms);
        if self.transaction_id.is_none() {
            self.transaction_id.clone_from(&parent.transaction_id);
        }
        if self.event_run_id.is_none() {
            self.event_run_id.clone_from(&parent.event_run_id);
        }
        if self.phase4_log_path.is_none() {
            self.phase4_log_path.clone_from(&parent.phase4_log_path);
        }
        let mut sources = parent.rules.clone();
        sources.append(&mut self.rules);
        self.rules = sources;
    }

    pub(crate) fn buffered_response_configuration(&self) -> Result<Option<(&str, u64)>, String> {
        if self.response_body_mode != Some(BodyMode::Buffered) {
            return Ok(None);
        }
        let directory = self
            .response_spool_dir
            .as_deref()
            .filter(|value| !value.contains('\0') && std::path::Path::new(value).is_absolute())
            .ok_or("buffered responses require an absolute response spool directory")?;
        let limit = self
            .response_capture_limit
            .filter(|value| (1..=crate::buffered::MAX_CAPTURE_BYTES).contains(value))
            .ok_or("buffered responses require an explicit bounded capture limit")?;
        Ok(Some((directory, limit)))
    }

    pub(crate) fn runtime_configuration(&self) -> Result<RuntimeConfig, String> {
        self.buffered_response_configuration()?;
        if self.event_run_id.as_deref().is_some_and(|id| {
            !modsecurity_core::runtime::connector_runtime::valid_trusted_provenance_text(id)
        }) {
            return Err("invalid trusted event run identity".to_owned());
        }
        let enabled = self.enable == Some(true);
        let mode = match self.phase4_mode.unwrap_or(Phase4Mode::Off) {
            Phase4Mode::Safe => "safe",
            Phase4Mode::Strict => "strict",
            Phase4Mode::Off | Phase4Mode::Unset => "off",
        };
        let mut pairs = vec![
            ("enabled", if enabled { "on" } else { "off" }),
            (
                "use_error_log",
                if self.use_error_log == Some(false) {
                    "off"
                } else {
                    "on"
                },
            ),
            (
                "request_body_mode",
                body_policy::mode_name(self.request_body_mode.unwrap_or(BodyMode::Streaming)),
            ),
            // Phase-4 "off" selects legacy late handling; it does not disable
            // inspection configured by SecResponseBodyAccess/MimeType.
            (
                "response_body_mode",
                body_policy::mode_name(self.response_body_mode.unwrap_or(BodyMode::Streaming)),
            ),
            ("phase4_mode", mode),
        ];
        if let Some(source) = self.rules.first() {
            pairs.push(match source {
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
        RuntimeConfig::from_pairs("nginx", &pairs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_off_survives_parent_on_and_rules_keep_parent_first() {
        let parent = NgxLocConf {
            enable: Some(true),
            use_error_log: Some(true),
            phase4_mode: Some(Phase4Mode::Strict),
            rules: vec![RuleSource::File("parent.conf".into())],
            ..Default::default()
        };
        let mut child = NgxLocConf {
            enable: Some(false),
            use_error_log: Some(false),
            rules: vec![RuleSource::Inline("SecRuleEngine On".into())],
            ..Default::default()
        };
        child.inherit(&parent);
        assert_eq!(child.enable, Some(false));
        assert_eq!(child.use_error_log, Some(false));
        assert_eq!(child.phase4_mode, Some(Phase4Mode::Strict));
        assert_eq!(child.rules[0], parent.rules[0]);
        assert_eq!(child.rules.len(), 2);
    }

    #[test]
    fn default_phase4_off_keeps_engine_response_body_inspection_enabled() {
        let location = NgxLocConf {
            enable: Some(true),
            rules: vec![RuleSource::Inline("SecRuleEngine On".into())],
            ..Default::default()
        };
        let configuration = location.runtime_configuration().unwrap();
        assert_eq!(
            configuration.response_body_mode(),
            modsecurity_core::body_policy::BodyMode::Streaming
        );
        assert_eq!(configuration.snapshot().phase4_mode, Phase4Mode::Off);
    }

    #[test]
    fn enabled_scope_requires_rules_and_reuses_core_validation() {
        let mut location = NgxLocConf {
            enable: Some(true),
            ..Default::default()
        };
        assert!(location.runtime_configuration().is_err());
        location
            .rules
            .push(RuleSource::Inline("SecRuleEngine On".into()));
        assert!(location.runtime_configuration().unwrap().snapshot().enabled);
        location.transaction_id = Some("bad\0id".into());
        assert!(location.runtime_configuration().is_err());
    }

    #[test]
    fn explicit_buffered_modes_inherit_without_changing_streaming_defaults() {
        let parent = NgxLocConf {
            request_body_mode: Some(BodyMode::Buffered),
            response_body_mode: Some(BodyMode::Buffered),
            response_spool_dir: Some("/private/worker-spool".into()),
            response_capture_limit: Some(65_536),
            ..Default::default()
        };
        let mut child = NgxLocConf::default();
        child.inherit(&parent);
        let configuration = child.runtime_configuration().unwrap();
        assert_eq!(configuration.request_body_mode(), BodyMode::Buffered);
        assert_eq!(configuration.response_body_mode(), BodyMode::Buffered);
        assert_eq!(
            child.buffered_response_configuration().unwrap(),
            Some(("/private/worker-spool", 65_536))
        );
        child.response_body_mode = Some(BodyMode::Streaming);
        assert_eq!(
            child.runtime_configuration().unwrap().response_body_mode(),
            BodyMode::Streaming
        );
        assert_eq!(
            NgxLocConf::default()
                .runtime_configuration()
                .unwrap()
                .response_body_mode(),
            BodyMode::Streaming
        );
    }

    #[test]
    fn buffered_response_requires_explicit_directory_and_bounded_limit() {
        let mut scope = NgxLocConf {
            response_body_mode: Some(BodyMode::Buffered),
            ..Default::default()
        };
        assert!(scope.runtime_configuration().is_err());
        scope.response_spool_dir = Some("relative".into());
        scope.response_capture_limit = Some(65_536);
        assert!(scope.runtime_configuration().is_err());
        scope.response_spool_dir = Some("/private/worker-spool".into());
        for limit in [0, crate::buffered::MAX_CAPTURE_BYTES + 1] {
            scope.response_capture_limit = Some(limit);
            assert!(scope.runtime_configuration().is_err());
        }
        scope.response_capture_limit = Some(65_536);
        assert!(scope.runtime_configuration().is_ok());
    }
}
