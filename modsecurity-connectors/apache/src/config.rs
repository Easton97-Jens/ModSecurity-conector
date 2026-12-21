// SPDX-License-Identifier: Apache-2.0
//! Apache main and location configuration structures.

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
