// SPDX-License-Identifier: Apache-2.0
//! # modsecurity-connector-haproxy
//!
//! HAProxy HTX and SPOE/SPOP adapters for the Rust migration.
//!
//! HTX head mapping, the shared-Runtime SPOP/MRC1 service, and optional
//! `native-htx` response-companion/direct-engine filters are implemented. The host feature
//! requires the selected HAProxy SDK/build and separate host qualification;
//! default library artifacts do not register a native filter. Complete profile
//! acceptance remains required; see the paired crate guide.
//!
//! The SPOP backend uses `modsecurity_connector_native_engine`
//! (`LoadedEngine` / `NativeOps`), which calls libModSecurity via `modsecurity-rs`.
//! The native response observer calls that backend through Core MRC1.

// SDK component cases in this test process share its exclusive native engine.
// The futures-aware guard permits the SPOP I/O test to await production delivery
// while keeping independent libtest threads from starting another SDK owner.
#[cfg(all(test, feature = "native-engine"))]
pub(crate) static NATIVE_SDK_TEST_OWNER: futures_util::lock::Mutex<()> =
    futures_util::lock::Mutex::new(());

#[cfg(feature = "native-engine")]
pub mod direct_engine;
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
