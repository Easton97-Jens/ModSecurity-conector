// SPDX-License-Identifier: Apache-2.0
//! # modsecurity-connector-haproxy
//!
//! HAProxy HTX and SPOE/SPOP adapters for the Rust migration.
//!
//! This crate builds as a `cdylib`/`staticlib` that HAProxy loads as a native
//! filter. HTX head mapping and SPOP frame encoding/decoding are implemented.
//! The native filter, SPOP session dispatcher and engine binding are pending.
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
