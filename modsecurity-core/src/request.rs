// SPDX-License-Identifier: Apache-2.0
//! Port of `common/include/msconnector/request.h`.
//!
//! Borrowed, allocation-free views of the connector-neutral request types.
//! The header type `msconnector_header` is [`crate::headers::Header`]; it is
//! reused here, not duplicated.
//!
//! Mapping decisions:
//! - Nullable method/endpoint strings map to `Option<&str>`. URI, HTTP
//!   version and hostname map to `Option<&[u8]>`: the C API accepts raw
//!   non-UTF-8 metadata and an adapter must not normalize or replace it.
//!   `None` represents C `NULL` in both cases.
//! - C's `headers` pointer plus `header_count` maps to a slice. A slice is
//!   never NULL, so the C state "`header_count > 0` with `headers == NULL`"
//!   has no counterpart; an adapter that converts a C request in that state
//!   must reject it, as every C validator does.
//! - `msconnector_bytes` keeps the C NULL-data state with its size (see
//!   [`Bytes`]), because the C validators tell "`size > 0` with
//!   `data == NULL`" apart from a present body.

use crate::headers::Header;

/// `msconnector_bytes` as a borrowed view.
///
/// C carries a data pointer and a size that need not agree; the validators
/// only look at `size` and at whether `data` is NULL. [`Bytes::Present`]
/// is a non-NULL pointer whose size is the slice length; [`Bytes::Null`]
/// is a NULL pointer with the C `size` field, so the inconsistent C state
/// `{NULL, size > 0}` stays representable and testable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bytes<'a> {
    /// C `data != NULL`; `size` is the slice length.
    Present(&'a [u8]),
    /// C `data == NULL` with the given C `size`. `Null(0)` is the zeroed
    /// state that `msconnector_request_init` leaves behind.
    Null(usize),
}

impl<'a> Bytes<'a> {
    /// The zeroed C value `{NULL, 0}`. No C counterpart (C uses `memset`).
    pub const EMPTY: Self = Self::Null(0);

    /// C `size` field.
    #[must_use]
    pub const fn size(&self) -> usize {
        match *self {
            Self::Present(data) => data.len(),
            Self::Null(size) => size,
        }
    }

    /// C `data` field: `None` is C `NULL`.
    #[must_use]
    pub const fn data(&self) -> Option<&'a [u8]> {
        match *self {
            Self::Present(data) => Some(data),
            Self::Null(_) => None,
        }
    }

    /// The C check `size > 0U && data == 0` shared by the request and
    /// response validators. No C function of its own.
    #[must_use]
    pub const fn is_missing_data(&self) -> bool {
        matches!(self, Self::Null(size) if *size > 0)
    }
}

impl Default for Bytes<'_> {
    /// Same as [`Bytes::EMPTY`].
    fn default() -> Self {
        Self::EMPTY
    }
}

/// `msconnector_endpoint` as a borrowed view.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Endpoint<'a> {
    /// C `address`; `None` is C `NULL`.
    pub address: Option<&'a str>,
    /// C `port` (C `int`, not range-checked by any Common validator).
    pub port: i32,
}

/// `msconnector_request` as a borrowed view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request<'a> {
    /// C `method`.
    pub method: Option<&'a str>,
    /// C `uri`, without a UTF-8 restriction or a terminating NUL.
    pub uri: Option<&'a [u8]>,
    /// C `http_version`, without a UTF-8 restriction or a terminating NUL.
    pub http_version: Option<&'a [u8]>,
    /// C `hostname`, without a UTF-8 restriction or a terminating NUL.
    pub hostname: Option<&'a [u8]>,
    /// C `client`.
    pub client: Endpoint<'a>,
    /// C `server`.
    pub server: Endpoint<'a>,
    /// C `headers`/`header_count`.
    pub headers: &'a [Header<'a>],
    /// C `body`.
    pub body: Bytes<'a>,
}

impl Request<'_> {
    /// `msconnector_request_init` (from `request_helpers.c`): the zeroed
    /// request, every string `None`, both ports `0`, no headers and
    /// [`Bytes::EMPTY`]. The C no-op for a `NULL` request pointer has no
    /// counterpart.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            method: None,
            uri: None,
            http_version: None,
            hostname: None,
            client: Endpoint {
                address: None,
                port: 0,
            },
            server: Endpoint {
                address: None,
                port: 0,
            },
            headers: &[],
            body: Bytes::EMPTY,
        }
    }
}

impl Default for Request<'_> {
    /// Same as [`Request::new`].
    fn default() -> Self {
        Self::new()
    }
}

/// C `static int missing_string(const char *value)` (also `!nonempty` in
/// `request_helpers.c`): `None`, `""`, or a string whose first byte is NUL,
/// which C reads as `""`. A NUL after the first byte changes nothing, as in
/// C, which only inspects `value[0]`.
pub(crate) fn missing_string(value: Option<&str>) -> bool {
    missing_bytes(value.map(str::as_bytes))
}

/// Byte-valued equivalent of `missing_string`, without interpreting UTF-8.
pub(crate) fn missing_bytes(value: Option<&[u8]>) -> bool {
    value.is_none_or(|value| value.first().is_none_or(|&byte| byte == 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_request_is_the_zeroed_c_struct() {
        let request = Request::new();
        assert_eq!(request.method, None);
        assert_eq!(request.uri, None);
        assert_eq!(request.http_version, None);
        assert_eq!(request.hostname, None);
        assert_eq!(request.client, Endpoint::default());
        assert_eq!(request.server.port, 0);
        assert!(request.headers.is_empty());
        assert_eq!(request.body, Bytes::Null(0));
        assert_eq!(Request::default(), request);
    }

    #[test]
    fn bytes_mirror_the_c_fields() {
        let data = b"abc";
        let present = Bytes::Present(data);
        assert_eq!(present.size(), 3);
        assert_eq!(present.data(), Some(&data[..]));
        assert!(!present.is_missing_data());

        let empty_present = Bytes::Present(&[]);
        assert_eq!(empty_present.size(), 0);
        assert!(empty_present.data().is_some());
        assert!(!empty_present.is_missing_data());

        assert_eq!(Bytes::EMPTY.size(), 0);
        assert_eq!(Bytes::EMPTY.data(), None);
        assert!(!Bytes::EMPTY.is_missing_data());
        assert_eq!(Bytes::default(), Bytes::EMPTY);

        let inconsistent = Bytes::Null(1);
        assert_eq!(inconsistent.size(), 1);
        assert_eq!(inconsistent.data(), None);
        assert!(inconsistent.is_missing_data());
        assert!(Bytes::Null(usize::MAX).is_missing_data());
    }

    #[test]
    fn missing_string_reads_only_the_first_byte() {
        assert!(missing_string(None));
        assert!(missing_string(Some("")));
        assert!(missing_string(Some("\0")));
        assert!(missing_string(Some("\0GET")));
        assert!(!missing_string(Some("G")));
        assert!(!missing_string(Some("GET\0x")));
        assert!(!missing_string(Some(" ")));
    }
}
