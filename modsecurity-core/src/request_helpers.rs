// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/request_helpers.c`, its header, and the `static
//! inline` header check of `common/src/header_validation_internal.h`.
//!
//! Request validation and header lookups on a borrowed [`Request`]. The C
//! `msconnector_request_init` is [`Request::new`].
//!
//! Mapping decisions: a C `NULL` request maps to `None` and gives the C
//! result (`false`, no value, content length `-1`). The headers slice and
//! the [`crate::headers::Header`] view cannot hold the C states "`headers ==
//! NULL` with `header_count > 0`", "`name == NULL`" or "`value == NULL` with
//! `value_size > 0`", all of which [`validate`] rejects in C; an adapter
//! that converts a C request in such a state must reject it instead of
//! dropping or rewriting the header. Converting a `NULL` name to an empty
//! slice is also faithful for validation (the empty name is invalid too).
//!
//! Intended deviation from C, inherited from [`crate::headers`]: a lookup
//! name in [`has_header`] is compared in full, NUL bytes included. C stops
//! at the NUL, so `"host\0x"` finds a `host` header there but not here. Here
//! it can only match a header named exactly `host\0x`, which
//! [`header_is_valid`] rejects.

use crate::headers::{self, Header, ParsedContentLength};
use crate::request::{missing_bytes, missing_string, Request};
use crate::resource_limits::{self, ResourceLimits};

/// `msconnector_header_is_valid` (`header_validation_internal.h`): the name
/// is at least one byte and has no byte `<= 0x20`, no `0x7F` and no `:`.
/// Bytes `>= 0x80` and other non-token bytes are accepted, as in C.
///
/// The C value check (`value != NULL || value_size == 0`) always holds for
/// a [`Header`]; see the module docs for the adapter contract.
#[must_use]
pub fn header_is_valid(header: &Header) -> bool {
    !header.name.is_empty()
        && header
            .name
            .iter()
            .all(|&byte| byte > 32 && byte != 127 && byte != b':')
}

/// `msconnector_request_validate`: the request is present, `method` and
/// `uri` are non-empty (C reads only the first byte, so `"\0x"` is empty and
/// `"GET\0x"` is not), every header passes [`header_is_valid`], and a body
/// with `size > 0` has data.
#[must_use]
pub fn validate(request: Option<&Request>) -> bool {
    let Some(request) = request else {
        return false;
    };
    if missing_string(request.method) || missing_bytes(request.uri) {
        return false;
    }
    if !request.headers.iter().all(header_is_valid) {
        return false;
    }
    !request.body.is_missing_data()
}

/// `msconnector_request_validate_with_limits`: [`validate`] and
/// [`resource_limits::headers_ok`] on the request headers.
#[must_use]
pub fn validate_with_limits(request: Option<&Request>, limits: Option<&ResourceLimits>) -> bool {
    validate(request)
        && request.is_some_and(|request| resource_limits::headers_ok(request.headers, limits))
}

/// `msconnector_request_has_header`: the request is present and has a
/// header with that name (ASCII case-insensitive, see
/// [`headers::find_first`]).
#[must_use]
pub fn has_header(request: Option<&Request>, name: &str) -> bool {
    request.is_some_and(|request| headers::find_first(request.headers, name).is_some())
}

/// `msconnector_request_content_type_slice`: value bytes of the first
/// `content-type` header. `None` (C `0` with the out-parameters cleared)
/// for a missing request, a missing header, or a header without a value.
#[must_use]
pub fn content_type_slice<'a>(request: Option<&Request<'a>>) -> Option<&'a [u8]> {
    let headers: &'a [Header<'a>] = request?.headers;
    headers::find_value_slice(headers, "content-type")
}

/// `msconnector_request_content_length`: [`headers::parse_content_length`]
/// on the request headers. The C status `1`/`0`/`-1` is
/// [`ParsedContentLength::Found`]/[`ParsedContentLength::Absent`]/
/// [`ParsedContentLength::Invalid`]; C returns `0` as the length unless the
/// status is `1`. A missing request is [`ParsedContentLength::Invalid`]
/// (C status `-1`).
#[must_use]
pub fn content_length(request: Option<&Request>) -> ParsedContentLength {
    request.map_or(ParsedContentLength::Invalid, |request| {
        headers::parse_content_length(request.headers)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::{Bytes, Endpoint};

    fn header<'a>(name: &'a [u8], value: Option<&'a [u8]>) -> Header<'a> {
        Header { name, value }
    }

    fn request<'a>(headers: &'a [Header<'a>]) -> Request<'a> {
        Request {
            method: Some("GET"),
            uri: Some(b"/"),
            http_version: Some(b"1.1"),
            hostname: Some(b"example.test"),
            client: Endpoint {
                address: Some("192.0.2.1"),
                port: 50000,
            },
            server: Endpoint {
                address: Some("192.0.2.2"),
                port: 80,
            },
            headers,
            body: Bytes::EMPTY,
        }
    }

    #[test]
    fn header_name_bytes_match_c() {
        for byte in 0u8..=255 {
            let name = [b'a', byte, b'b'];
            let expected = byte > 32 && byte != 127 && byte != b':';
            assert_eq!(
                header_is_valid(&header(&name, None)),
                expected,
                "byte {byte:#04x}"
            );
            let single = [byte];
            assert_eq!(
                header_is_valid(&header(&single, Some(b"v"))),
                expected,
                "byte {byte:#04x}"
            );
        }
        assert!(!header_is_valid(&header(b"", Some(b"v"))));
        assert!(!header_is_valid(&header(b"", None)));
        assert!(header_is_valid(&header(b"x-\xff", Some(b""))));
        assert!(header_is_valid(&header(b"(\"weird\")", Some(b"\0\r\n"))));
    }

    #[test]
    fn validate_matches_c() {
        assert!(!validate(None));
        assert!(validate(Some(&request(&[]))));
        assert!(validate(Some(&Request {
            http_version: None,
            hostname: None,
            client: Endpoint::default(),
            server: Endpoint::default(),
            ..request(&[])
        })));
        assert!(!validate(Some(&Request::new())));

        for method in [None, Some(""), Some("\0"), Some("\0GET")] {
            assert!(!validate(Some(&Request {
                method,
                ..request(&[])
            })));
            assert!(!validate(Some(&Request {
                uri: method.map(str::as_bytes),
                ..request(&[])
            })));
        }
        // C reads only the first byte: a later NUL keeps the value present.
        assert!(validate(Some(&Request {
            method: Some("GET\0x"),
            uri: Some(b"/\0x"),
            ..request(&[])
        })));

        let good = [header(b"Host", Some(b"a")), header(b"x", None)];
        assert!(validate(Some(&request(&good))));
        let bad = [header(b"Host", Some(b"a")), header(b"bad name", Some(b"v"))];
        assert!(!validate(Some(&request(&bad))));
        let colon = [header(b"a:b", Some(b"v"))];
        assert!(!validate(Some(&request(&colon))));

        assert!(validate(Some(&Request {
            body: Bytes::Present(b"abc"),
            ..request(&[])
        })));
        assert!(validate(Some(&Request {
            body: Bytes::Present(b""),
            ..request(&[])
        })));
        assert!(!validate(Some(&Request {
            body: Bytes::Null(1),
            ..request(&[])
        })));
    }

    #[test]
    fn validate_with_limits_matches_c() {
        let limits = ResourceLimits::new();
        let headers = [header(b"a", Some(b"b"))];
        assert!(validate_with_limits(
            Some(&request(&headers)),
            Some(&limits)
        ));
        assert!(!validate_with_limits(None, Some(&limits)));
        assert!(!validate_with_limits(Some(&request(&headers)), None));
        assert!(!validate_with_limits(Some(&Request::new()), Some(&limits)));
        let mut tight = ResourceLimits::new();
        tight.max_header_count = 1;
        let two = [header(b"a", Some(b"b")), header(b"c", Some(b"d"))];
        assert!(validate(Some(&request(&two))));
        assert!(!validate_with_limits(Some(&request(&two)), Some(&tight)));
        let mut broken = ResourceLimits::new();
        broken.max_header_name_size = 0;
        assert!(!validate_with_limits(Some(&request(&[])), Some(&broken)));
    }

    #[test]
    fn lookups_match_c() {
        let headers = [
            header(b"Content-Type", Some(b"text/plain")),
            header(b"content-type", Some(b"text/html")),
            header(b"Content-Length", Some(b" 42 ")),
            header(b"x-null", None),
        ];
        let req = request(&headers);
        assert!(has_header(Some(&req), "content-type"));
        assert!(has_header(Some(&req), "X-NULL"));
        assert!(!has_header(Some(&req), "accept"));
        assert!(!has_header(None, "content-type"));
        assert_eq!(content_type_slice(Some(&req)), Some(&b"text/plain"[..]));
        assert_eq!(content_type_slice(None), None);
        assert_eq!(content_type_slice(Some(&request(&[]))), None);
        let null_type = [header(b"content-type", None)];
        assert_eq!(content_type_slice(Some(&request(&null_type))), None);

        assert_eq!(content_length(Some(&req)), ParsedContentLength::Found(42));
        assert_eq!(content_length(None), ParsedContentLength::Invalid);
        assert_eq!(
            content_length(Some(&request(&[]))),
            ParsedContentLength::Absent
        );
        let duplicate = [
            header(b"content-length", Some(b"1")),
            header(b"Content-Length", Some(b"1")),
        ];
        assert_eq!(
            content_length(Some(&request(&duplicate))),
            ParsedContentLength::Invalid
        );
    }

    #[test]
    fn lookup_name_with_nul_is_compared_in_full() {
        // Intended deviation (from headers): C stops at the NUL and matches.
        let headers = [header(b"host", Some(b"example.test"))];
        assert!(has_header(Some(&request(&headers)), "host"));
        assert!(!has_header(Some(&request(&headers)), "host\0x"));
        // Only a header with the same NUL byte matches, and it is invalid.
        let nul_named = [header(b"host\0x", Some(b"example.test"))];
        assert!(has_header(Some(&request(&nul_named)), "host\0x"));
        assert!(!has_header(Some(&request(&nul_named)), "host"));
        assert!(!header_is_valid(&nul_named[0]));
        assert!(!validate(Some(&request(&nul_named))));
    }
}
