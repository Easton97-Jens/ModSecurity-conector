// SPDX-License-Identifier: Apache-2.0
//! # modsecurity-connector-apache
//!
//! Native Apache module and safe Common mapping helpers. The native boundary
//! uses declarations generated from the selected APXS SDK. Host/profile
//! qualification is separate from compilation and configuration acceptance.
//! The external engine is accessed exclusively through `modsecurity-rs`.

mod buffered;
mod config;
mod ctx;
mod engine;
#[cfg(test)]
mod engine_tests;
#[cfg(not(test))]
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
