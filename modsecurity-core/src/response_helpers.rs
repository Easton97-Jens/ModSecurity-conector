// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/response_helpers.c` and its header.
//!
//! Response validation and header lookups on a borrowed [`Response`]. The C
//! `msconnector_response_init` is [`Response::new`]. Header validity is
//! [`request_helpers::header_is_valid`], the same `static inline` check C
//! includes from `header_validation_internal.h`; the mapping decisions and
//! the adapter contract of [`crate::request_helpers`] apply unchanged,
//! including the intended deviation for lookup names with an interior NUL.

use crate::headers::{self, Header, ParsedContentLength};
use crate::http_status;
use crate::request_helpers;
use crate::resource_limits::{self, ResourceLimits};
use crate::response::Response;

/// `msconnector_response_validate`: the response is present, the status is
/// `0` (not set yet) or valid per [`http_status::is_valid`], every header
/// passes [`request_helpers::header_is_valid`], and a body with `size > 0`
/// has data.
#[must_use]
pub fn validate(response: Option<&Response>) -> bool {
    let Some(response) = response else {
        return false;
    };
    if response.status != 0 && !http_status::is_valid(response.status) {
        return false;
    }
    if !response
        .headers
        .iter()
        .all(request_helpers::header_is_valid)
    {
        return false;
    }
    !response.body.is_missing_data()
}

/// `msconnector_response_validate_with_limits`: [`validate`] and
/// [`resource_limits::headers_ok`] on the response headers.
#[must_use]
pub fn validate_with_limits(response: Option<&Response>, limits: Option<&ResourceLimits>) -> bool {
    validate(response)
        && response.is_some_and(|response| resource_limits::headers_ok(response.headers, limits))
}

/// `msconnector_response_has_header`: the response is present and has a
/// header with that name (ASCII case-insensitive, see
/// [`headers::find_first`]).
#[must_use]
pub fn has_header(response: Option<&Response>, name: &str) -> bool {
    response.is_some_and(|response| headers::find_first(response.headers, name).is_some())
}

/// `msconnector_response_content_type_slice`: value bytes of the first
/// `content-type` header. `None` (C `0` with the out-parameters cleared)
/// for a missing response, a missing header, or a header without a value.
#[must_use]
pub fn content_type_slice<'a>(response: Option<&Response<'a>>) -> Option<&'a [u8]> {
    let headers: &'a [Header<'a>] = response?.headers;
    headers::find_value_slice(headers, "content-type")
}

/// `msconnector_response_content_length`: [`headers::parse_content_length`]
/// on the response headers, mapped as in
/// [`request_helpers::content_length`]. A missing response is
/// [`ParsedContentLength::Invalid`] (C status `-1`).
#[must_use]
pub fn content_length(response: Option<&Response>) -> ParsedContentLength {
    response.map_or(ParsedContentLength::Invalid, |response| {
        headers::parse_content_length(response.headers)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::Bytes;

    fn header<'a>(name: &'a [u8], value: Option<&'a [u8]>) -> Header<'a> {
        Header { name, value }
    }

    fn response<'a>(status: i32, headers: &'a [Header<'a>]) -> Response<'a> {
        Response {
            status,
            http_version: Some(b"1.1"),
            headers,
            body: Bytes::EMPTY,
        }
    }

    #[test]
    fn status_zero_is_unset_otherwise_http_status_range() {
        for status in -1..=700 {
            let expected = status == 0 || (100..=599).contains(&status);
            assert_eq!(
                validate(Some(&response(status, &[]))),
                expected,
                "status {status}"
            );
        }
        for status in [i32::MIN, i32::MAX] {
            assert!(!validate(Some(&response(status, &[]))));
        }
        assert!(validate(Some(&Response::new())));
        assert!(!validate(None));
    }

    #[test]
    fn validate_checks_headers_and_body() {
        let good = [header(b"Set-Cookie", Some(b"a=b")), header(b"x", None)];
        assert!(validate(Some(&response(200, &good))));
        let bad = [header(b"x y", Some(b"v"))];
        assert!(!validate(Some(&response(200, &bad))));
        let empty_name = [header(b"", Some(b"v"))];
        assert!(!validate(Some(&response(200, &empty_name))));
        assert!(validate(Some(&Response {
            body: Bytes::Present(b"payload"),
            ..response(200, &[])
        })));
        assert!(!validate(Some(&Response {
            body: Bytes::Null(7),
            ..response(200, &[])
        })));
        // No version requirement in the helper validator.
        assert!(validate(Some(&Response {
            http_version: None,
            ..response(204, &[])
        })));
    }

    #[test]
    fn validate_with_limits_matches_c() {
        let limits = ResourceLimits::new();
        let headers = [header(b"a", Some(b"b"))];
        assert!(validate_with_limits(
            Some(&response(200, &headers)),
            Some(&limits)
        ));
        assert!(!validate_with_limits(None, Some(&limits)));
        assert!(!validate_with_limits(Some(&response(200, &headers)), None));
        assert!(!validate_with_limits(
            Some(&response(600, &headers)),
            Some(&limits)
        ));
        let mut tight = ResourceLimits::new();
        tight.max_header_value_size = 1;
        let long = [header(b"a", Some(b"bc"))];
        assert!(!validate_with_limits(
            Some(&response(200, &long)),
            Some(&tight)
        ));
    }

    #[test]
    fn lookups_match_c() {
        let headers = [
            header(b"CONTENT-TYPE", Some(b"application/json")),
            header(b"content-length", Some(b"7")),
        ];
        let resp = response(200, &headers);
        assert!(has_header(Some(&resp), "Content-Type"));
        assert!(!has_header(Some(&resp), "content-type\0"));
        assert!(!has_header(None, "content-type"));
        assert_eq!(
            content_type_slice(Some(&resp)),
            Some(&b"application/json"[..])
        );
        assert_eq!(content_type_slice(None), None);
        assert_eq!(content_length(Some(&resp)), ParsedContentLength::Found(7));
        assert_eq!(content_length(None), ParsedContentLength::Invalid);
        assert_eq!(
            content_length(Some(&response(200, &[]))),
            ParsedContentLength::Absent
        );
        let garbage = [header(b"content-length", Some(b"7x"))];
        assert_eq!(
            content_length(Some(&response(200, &garbage))),
            ParsedContentLength::Invalid
        );
    }
}
