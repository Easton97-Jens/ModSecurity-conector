// SPDX-License-Identifier: Apache-2.0
//! # modsecurity-connector-nginx
//!
//! NGINX HTTP adapter for the Rust migration — **native in-host module**.
//!
//! This crate builds as a `cdylib` that NGINX loads via `load_module`. It
//! exports the `ngx_http_modsecurity_module` symbol and all NGINX hook
//! callbacks through a thin, audited FFI layer (`ffi` module). The engine
//! integration goes through [`modsecurity_connector_native_engine`]
//! (`LoadedEngine` / `NativeOps`), which in turn calls libModSecurity via
//! `modsecurity-rs` (the only crate owning `unsafe` at the FFI boundary).
//!
//! Mapping decision: NGINX request/response heads are mapped through the
//! ported Common contracts (`modsecurity_core::generic_mapper`,
//! `request_mapper_contract`, `response_mapper_contract`). NGINX-specific
//! header synthesis, hook registration and object lifetimes live here.

mod config;
mod ctx;
mod ffi;
mod headers;
mod mapping;

pub use config::{NgxLocConf, NgxMainConf};
pub use ctx::NgxRequestCtx;
pub use mapping::{map_request_head, map_response_head};

/// Integration mode of the template connector (`capabilities.json`).
pub const INTEGRATION_MODE: &str = "native-nginx-http-module";

/// Transaction-contract profiles of the template connector
/// (`capabilities.json`).
pub const CONTRACT_PROFILES: &[&str] = &["nginx"];

/// Opaque handle to an NGINX request. NGINX owns the lifetime; the connector
/// only borrows it during each hook callback.
pub type NgxRequest = *mut std::ffi::c_void;

/// Opaque handle to an NGINX configuration object.
pub type NgxConf = *mut std::ffi::c_void;

/// Opaque handle to the NGINX module structure.
pub type NgxModule = *mut std::ffi::c_void;

/// The single exported symbol NGINX looks up with `load_module`.
///
/// # Safety
/// Callers must treat the returned pointer as an `*const ngx_module_t` and
/// must not mutate it. The module is registered once at NGINX start.
#[no_mangle]
pub extern "C" fn ngx_http_modsecurity_module() -> NgxModule {
    unsafe { ffi::module_ptr() }
}
