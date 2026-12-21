// SPDX-License-Identifier: Apache-2.0
//! # modsecurity-connector-apache
//!
//! Apache httpd adapter for the Rust migration — **native in-host module**.
//!
//! This crate builds as a `cdylib` that Apache loads via `LoadModule`. It
//! exports the `security3_module` symbol and all Apache hook callbacks
//! through a thin, audited FFI layer (`ffi` module). The engine integration
//! goes through [`modsecurity_connector_native_engine`]
//! (`LoadedEngine` / `NativeOps`), which in turn calls libModSecurity via
//! `modsecurity-rs` (the only crate owning `unsafe` at the FFI boundary).
//!
//! Mapping decision: Apache request/response heads are mapped through the
//! ported Common contracts (`modsecurity_core::generic_mapper`,
//! `request_mapper_contract`, `response_mapper_contract`). APR-specific
//! header synthesis, hook registration and object lifetimes live here.
//!
//! The APR types (`request_rec`, `conn_rec`, `apr_pool_t`, `apr_table_t`)
//! are treated as opaque pointers (`*mut c_void`) in this crate; the FFI
//! layer only passes them through. No C shim is required.

mod config;
mod ctx;
mod ffi;
mod headers;
mod mapping;

pub use config::{ApacheLocConf, ApacheMainConf};
pub use ctx::ApacheRequestCtx;
pub use mapping::{map_request_head, map_response_head};

/// Integration mode of the template connector (`capabilities.json`).
pub const INTEGRATION_MODE: &str = "native-httpd-module";

/// Transaction-contract profiles of the template connector
/// (`capabilities.json`).
pub const CONTRACT_PROFILES: &[&str] = &["apache"];

/// Opaque handle to an Apache `request_rec`. Apache owns the lifetime.
pub type ApacheRequest = *mut std::ffi::c_void;

/// Opaque handle to an Apache `conn_rec`.
pub type ApacheConn = *mut std::ffi::c_void;

/// Opaque handle to an Apache `apr_pool_t`.
pub type ApachePool = *mut std::ffi::c_void;

/// The single exported symbol Apache resolves via `LoadModule`.
///
/// # Safety
/// Callers must treat the returned pointer as an `*const module` and must
/// not mutate it. The module is registered once at Apache start.
#[no_mangle]
pub extern "C" fn security3_module() -> *mut std::ffi::c_void {
    unsafe { ffi::module_ptr() }
}
