// SPDX-License-Identifier: Apache-2.0
//! # modsecurity-connector-lighttpd
//!
//! lighttpd adapters for the Rust migration — **native in-host module** (patched)
//! and **external sidecar** (stock).
//!
//! The patched profile builds as a `cdylib` that lighttpd loads as a plugin.
//! The stock sidecar is a separate Rust binary.
//!
//! Engine integration goes through [`modsecurity_connector_native_engine`]
//! (`LoadedEngine` / `NativeOps`), which calls libModSecurity via `modsecurity-rs`.

pub mod patched;
pub mod stock;

/// Integration mode of the template connector (`capabilities.json`).
pub const INTEGRATION_MODE: &str = "native-lighttpd-plugin";

/// Transaction-contract profiles of the template connector
/// (`capabilities.json`).
pub const CONTRACT_PROFILES: &[&str] = &["lighttpd-stock", "lighttpd-patched"];

/// Opaque handle to a lighttpd `server` or `connection`. lighttpd owns the lifetime.
pub type LighttpdHandle = *mut std::ffi::c_void;

/// The single exported symbol lighttpd resolves via plugin loading.
///
/// # Safety
/// Callers must treat the returned pointer as an opaque plugin handle.
#[no_mangle]
pub extern "C" fn lighttpd_modsecurity_plugin() -> LighttpdHandle {
    std::ptr::null_mut()
}
