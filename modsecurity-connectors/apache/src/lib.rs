// SPDX-License-Identifier: Apache-2.0
//! # modsecurity-connector-apache
//!
//! Safe mapping/configuration helpers and the retained native Apache scaffold.
//! The current exported function returns a null sentinel; it is not an Apache
//! module data descriptor and cannot establish successful `LoadModule` support.
//! Hook/filter/APR-pool and MPM integration remain unfinished. The native engine
//! bridge accesses the external engine exclusively through `modsecurity-rs`.

mod config;
mod ctx;
mod ffi;
/// Borrowed header conversion and Common resource-budget helpers for adapters.
pub mod headers;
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
