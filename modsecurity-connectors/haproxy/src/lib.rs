// SPDX-License-Identifier: Apache-2.0
//! # modsecurity-connector-haproxy
//!
//! HAProxy HTX and SPOE/SPOP adapters for the Rust migration.
//!
//! HTX head mapping, the shared-Runtime SPOP/MRC1 service, and an optional
//! `native-htx` response-companion filter are implemented. The host feature
//! requires the selected HAProxy SDK/build and separate host qualification;
//! default library artifacts do not register a native filter. Complete profile
//! acceptance remains required; see the paired crate guide.
//!
//! The SPOP backend uses `modsecurity_connector_native_engine`
//! (`LoadedEngine` / `NativeOps`), which calls libModSecurity via `modsecurity-rs`.
//! The native response observer calls that backend through Core MRC1.

pub mod htx;
#[cfg(all(feature = "native-htx", not(target_os = "linux")))]
compile_error!("the selected native HAProxy HTX ABI requires Linux");
#[cfg(all(feature = "native-htx", target_os = "linux"))]
mod native_htx;
#[cfg(feature = "mock")]
pub mod poc;
pub mod spop;

/// Integration mode of the template connector (`capabilities.json`).
pub const INTEGRATION_MODE: &str = "spoe-spop-agent";

/// Transaction-contract profiles of the template connector
/// (`capabilities.json`).
pub const CONTRACT_PROFILES: &[&str] = &["haproxy-htx", "haproxy-spoe-spop"];
