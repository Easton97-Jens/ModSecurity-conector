// SPDX-License-Identifier: Apache-2.0
//! Apache header helpers for the native module.
//!
//! Converts Apache header lists into Common `Header` views and applies the
//! Common header budget.

use modsecurity_core::{
    headers::Header,
    resource_limits::{headers_ok, ResourceLimits},
};

/// Converts a slice of Apache-style `(name, value)` byte pairs into Common
/// `Header` views.
pub fn to_core_headers<'a>(pairs: &'a [(&'a [u8], Option<&'a [u8]>)]) -> Vec<Header<'a>> {
    pairs
        .iter()
        .copied()
        .map(|(name, value)| Header { name, value })
        .collect()
}

/// Validates that the headers fit within the Common resource limits.
pub fn check_header_budget(headers: &[Header<'_>]) -> bool {
    headers_ok(headers, Some(&ResourceLimits::new()))
}
