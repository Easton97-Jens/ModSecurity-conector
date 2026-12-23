// SPDX-License-Identifier: Apache-2.0
//! # modsecurity-connector-lighttpd
//!
//! lighttpd adapters for the Rust migration — **native in-host module** (patched)
//! and **external sidecar** (stock).
//!
//! The `native-patched` feature builds the selected patched host's actual
//! `mod_msconnector_plugin_init` loader entry. It requires that host's generated
//! configuration and ABI-2 SDK headers. The stock sidecar is a separate binary.
//!
//! Engine integration goes through [`modsecurity_connector_native_engine`]
//! (`LoadedEngine` / `NativeOps`), which calls libModSecurity via `modsecurity-rs`.

pub mod patched;
pub mod stock;

#[cfg(feature = "native-patched")]
mod native_patched;

/// Integration mode of the template connector (`capabilities.json`).
pub const INTEGRATION_MODE: &str = "native-lighttpd-plugin";

/// Transaction-contract profiles of the template connector
/// (`capabilities.json`).
pub const CONTRACT_PROFILES: &[&str] = &["lighttpd-stock", "lighttpd-patched"];

/// Opaque handle to a lighttpd `server` or `connection`. lighttpd owns the lifetime.
pub type LighttpdHandle = *mut std::ffi::c_void;

/// Legacy placeholder ABI, retained pending compatibility-symbol retirement.
/// It is not a lighttpd loader entry. Selected native-patched artifacts export
/// the actual `mod_msconnector_plugin_init` descriptor instead.
#[cfg(not(feature = "native-patched"))]
#[no_mangle]
pub extern "C" fn lighttpd_modsecurity_plugin() -> LighttpdHandle {
    std::ptr::null_mut()
}
