// SPDX-License-Identifier: Apache-2.0
//! Port of `common/include/msconnector/response.h`.
//!
//! Borrowed, allocation-free view of the connector-neutral response. It
//! reuses [`crate::headers::Header`] and [`crate::request::Bytes`], as the C
//! header reuses `msconnector_header` and `msconnector_bytes` from
//! `request.h`; the mapping decisions of [`crate::request`] apply unchanged.

use crate::headers::Header;
use crate::request::Bytes;

/// `msconnector_response` as a borrowed view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Response<'a> {
    /// C `status`; `0` means "not set yet" to the response validator.
    pub status: i32,
    /// C `http_version`; raw bytes without a terminating NUL. None is C NULL.
    pub http_version: Option<&'a [u8]>,
    /// C `headers`/`header_count`.
    pub headers: &'a [Header<'a>],
    /// C `body`.
    pub body: Bytes<'a>,
}

impl Response<'_> {
    /// `msconnector_response_init` (from `response_helpers.c`): the zeroed
    /// response, status `0`, no version, no headers and [`Bytes::EMPTY`].
    /// The C no-op for a `NULL` response pointer has no counterpart.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            status: 0,
            http_version: None,
            headers: &[],
            body: Bytes::EMPTY,
        }
    }
}

impl Default for Response<'_> {
    /// Same as [`Response::new`].
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_response_is_the_zeroed_c_struct() {
        let response = Response::new();
        assert_eq!(response.status, 0);
        assert_eq!(response.http_version, None);
        assert!(response.headers.is_empty());
        assert_eq!(response.body, Bytes::Null(0));
        assert_eq!(Response::default(), response);
    }
}
