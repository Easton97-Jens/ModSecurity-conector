// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/artifact_layout.c` and `common/src/artifacts.c` with
//! their headers.
//!
//! Relative artifact file-name defaults only; no absolute paths or file I/O.
//! Both C public surfaces are kept:
//!
//! - the artifact layout (`artifact_layout.h`): [`ArtifactLayout`] and the
//!   eight `name_*` functions;
//! - the legacy artifact paths (`artifacts.h`): [`ArtifactPaths`],
//!   [`default_result_json`] and [`default_decision_jsonl`]. They are a
//!   six-name subset of the layout with identical literals.
//!
//! The C structs hold `const char *` fields that the init functions set to
//! static literals. The Rust structs hold `&'static str` and are built
//! initialized; the C no-op for a `NULL` struct pointer has no counterpart.

const RESULT_JSON: &str = "result.json";
const DECISION_JSONL: &str = "decision.jsonl";
const AUDIT_LOG: &str = "audit.log";
const ERROR_LOG: &str = "error.log";
const RUNTIME_STDOUT_LOG: &str = "runtime.stdout.log";
const RUNTIME_STDERR_LOG: &str = "runtime.stderr.log";
const SERVER_CONFIG: &str = "server-config.conf";
const CONNECTOR_CONFIG: &str = "connector-config.conf";

/// `msconnector_artifact_name_result_json`.
#[must_use]
pub const fn name_result_json() -> &'static str {
    RESULT_JSON
}

/// `msconnector_artifact_name_decision_jsonl`.
#[must_use]
pub const fn name_decision_jsonl() -> &'static str {
    DECISION_JSONL
}

/// `msconnector_artifact_name_audit_log`.
#[must_use]
pub const fn name_audit_log() -> &'static str {
    AUDIT_LOG
}

/// `msconnector_artifact_name_error_log`.
#[must_use]
pub const fn name_error_log() -> &'static str {
    ERROR_LOG
}

/// `msconnector_artifact_name_runtime_stdout_log`.
#[must_use]
pub const fn name_runtime_stdout_log() -> &'static str {
    RUNTIME_STDOUT_LOG
}

/// `msconnector_artifact_name_runtime_stderr_log`.
#[must_use]
pub const fn name_runtime_stderr_log() -> &'static str {
    RUNTIME_STDERR_LOG
}

/// `msconnector_artifact_name_server_config`.
#[must_use]
pub const fn name_server_config() -> &'static str {
    SERVER_CONFIG
}

/// `msconnector_artifact_name_connector_config`.
#[must_use]
pub const fn name_connector_config() -> &'static str {
    CONNECTOR_CONFIG
}

/// `msconnector_artifact_layout`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArtifactLayout {
    /// Decision result file name (`result.json`).
    pub result_json: &'static str,
    /// Decision event stream file name (`decision.jsonl`).
    pub decision_jsonl: &'static str,
    /// Audit log file name (`audit.log`).
    pub audit_log: &'static str,
    /// Error log file name (`error.log`).
    pub error_log: &'static str,
    /// Runtime stdout capture file name (`runtime.stdout.log`).
    pub runtime_stdout_log: &'static str,
    /// Runtime stderr capture file name (`runtime.stderr.log`).
    pub runtime_stderr_log: &'static str,
    /// Server configuration file name (`server-config.conf`).
    pub server_config: &'static str,
    /// Connector configuration file name (`connector-config.conf`).
    pub connector_config: &'static str,
}

impl ArtifactLayout {
    /// `msconnector_artifact_layout_init`: every field holds the matching
    /// `msconnector_artifact_name_*` value.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            result_json: name_result_json(),
            decision_jsonl: name_decision_jsonl(),
            audit_log: name_audit_log(),
            error_log: name_error_log(),
            runtime_stdout_log: name_runtime_stdout_log(),
            runtime_stderr_log: name_runtime_stderr_log(),
            server_config: name_server_config(),
            connector_config: name_connector_config(),
        }
    }
}

impl Default for ArtifactLayout {
    /// Same as [`ArtifactLayout::new`].
    fn default() -> Self {
        Self::new()
    }
}

/// `msconnector_artifact_paths` (legacy surface from `artifacts.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArtifactPaths {
    /// Decision result file name (`result.json`).
    pub result_json: &'static str,
    /// Decision event stream file name (`decision.jsonl`).
    pub decision_jsonl: &'static str,
    /// Audit log file name (`audit.log`).
    pub audit_log: &'static str,
    /// Error log file name (`error.log`).
    pub error_log: &'static str,
    /// Runtime stdout capture file name (`runtime.stdout.log`).
    pub runtime_stdout_log: &'static str,
    /// Runtime stderr capture file name (`runtime.stderr.log`).
    pub runtime_stderr_log: &'static str,
}

impl ArtifactPaths {
    /// `msconnector_artifact_paths_init` (legacy): the six relative file
    /// names, identical to the matching [`ArtifactLayout`] fields.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            result_json: RESULT_JSON,
            decision_jsonl: DECISION_JSONL,
            audit_log: AUDIT_LOG,
            error_log: ERROR_LOG,
            runtime_stdout_log: RUNTIME_STDOUT_LOG,
            runtime_stderr_log: RUNTIME_STDERR_LOG,
        }
    }
}

impl Default for ArtifactPaths {
    /// Same as [`ArtifactPaths::new`].
    fn default() -> Self {
        Self::new()
    }
}

/// `msconnector_artifact_default_result_json` (legacy).
#[must_use]
pub const fn default_result_json() -> &'static str {
    RESULT_JSON
}

/// `msconnector_artifact_default_decision_jsonl` (legacy).
#[must_use]
pub const fn default_decision_jsonl() -> &'static str {
    DECISION_JSONL
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_match_c_literals() {
        assert_eq!(name_result_json(), "result.json");
        assert_eq!(name_decision_jsonl(), "decision.jsonl");
        assert_eq!(name_audit_log(), "audit.log");
        assert_eq!(name_error_log(), "error.log");
        assert_eq!(name_runtime_stdout_log(), "runtime.stdout.log");
        assert_eq!(name_runtime_stderr_log(), "runtime.stderr.log");
        assert_eq!(name_server_config(), "server-config.conf");
        assert_eq!(name_connector_config(), "connector-config.conf");
    }

    #[test]
    fn layout_init_matches_c() {
        let layout = ArtifactLayout::new();
        assert_eq!(layout.result_json, "result.json");
        assert_eq!(layout.decision_jsonl, "decision.jsonl");
        assert_eq!(layout.audit_log, "audit.log");
        assert_eq!(layout.error_log, "error.log");
        assert_eq!(layout.runtime_stdout_log, "runtime.stdout.log");
        assert_eq!(layout.runtime_stderr_log, "runtime.stderr.log");
        assert_eq!(layout.server_config, "server-config.conf");
        assert_eq!(layout.connector_config, "connector-config.conf");
        assert_eq!(ArtifactLayout::default(), layout);
    }

    #[test]
    fn legacy_paths_match_c_literals() {
        let paths = ArtifactPaths::new();
        assert_eq!(paths.result_json, "result.json");
        assert_eq!(paths.decision_jsonl, "decision.jsonl");
        assert_eq!(paths.audit_log, "audit.log");
        assert_eq!(paths.error_log, "error.log");
        assert_eq!(paths.runtime_stdout_log, "runtime.stdout.log");
        assert_eq!(paths.runtime_stderr_log, "runtime.stderr.log");
        assert_eq!(ArtifactPaths::default(), paths);
        assert_eq!(default_result_json(), "result.json");
        assert_eq!(default_decision_jsonl(), "decision.jsonl");
    }

    #[test]
    fn legacy_paths_are_a_subset_of_the_layout() {
        let layout = ArtifactLayout::new();
        let paths = ArtifactPaths::new();
        assert_eq!(paths.result_json, layout.result_json);
        assert_eq!(paths.decision_jsonl, layout.decision_jsonl);
        assert_eq!(paths.audit_log, layout.audit_log);
        assert_eq!(paths.error_log, layout.error_log);
        assert_eq!(paths.runtime_stdout_log, layout.runtime_stdout_log);
        assert_eq!(paths.runtime_stderr_log, layout.runtime_stderr_log);
    }
}
