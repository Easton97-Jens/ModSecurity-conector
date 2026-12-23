// SPDX-License-Identifier: Apache-2.0
//! # modsecurity-connector-haproxy
//!
//! HAProxy HTX and SPOE/SPOP adapters for the Rust migration.
//!
//! HTX head mapping and a bounded shared-Runtime SPOP/MRC1 service are
//! implemented. Library artifacts alone do not provide native HTX filter
//! registration/callbacks. Actual host and complete profile acceptance remain
//! required; see the paired crate guide.
//!
//! Engine integration goes through [`modsecurity_connector_native_engine`]
//! (`LoadedEngine` / `NativeOps`), which calls libModSecurity via `modsecurity-rs`.

pub mod htx;
#[cfg(feature = "mock")]
pub mod poc;
pub mod spop;

/// Integration mode of the template connector (`capabilities.json`).
pub const INTEGRATION_MODE: &str = "spoe-spop-agent";

/// Transaction-contract profiles of the template connector
/// (`capabilities.json`).
pub const CONTRACT_PROFILES: &[&str] = &["haproxy-htx", "haproxy-spoe-spop"];
