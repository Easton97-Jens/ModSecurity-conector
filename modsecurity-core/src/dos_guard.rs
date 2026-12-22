// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/dos_guard.c` and `common/include/msconnector/dos_guard.h`.
//!
//! Size guards that run before a request, a response or an event JSON
//! document reaches the engine or a sink: the resource limits must be valid,
//! the request hostname must fit the log-message limit and every header set
//! must pass [`resource_limits::headers_ok`].
//!
//! Mapping decisions:
//! - The C functions return `1`/`0` and fill an optional `msconnector_error`.
//!   Here success is `Ok(())` (C leaves the error at `NONE`) and a refusal is
//!   `Err` with the C code, message and source ([`SOURCE`]).
//! - A C NULL request, response or limits pointer maps to `None`.
//!
//! Intended deviation from C (crate NUL policy, fail closed): the hostname
//! length is the whole Rust string. C counts only up to the first NUL
//! (`strlen`), so a hostname with an interior NUL can be refused here where C
//! accepts it, never the other way round.

use crate::error::{Error, ErrorCode};
use crate::request::Request;
use crate::resource_limits::{self, ResourceLimits};
use crate::response::Response;

/// The C error source of every refusal in this module.
pub const SOURCE: &str = "common/dos_guard";

/// C `set_error`: the refusal with [`SOURCE`].
fn refusal(code: ErrorCode, message: &str) -> Error {
    Error::with(code, message, SOURCE)
}

/// `msconnector_dos_guard_check_request`: the request and valid limits are
/// present, the hostname (if any) is at most `max_log_message_length` bytes
/// and the request headers pass [`resource_limits::headers_ok`]. The checks
/// run in this order.
///
/// # Errors
/// - [`ErrorCode::InvalidConfig`] "invalid request or resource limits";
/// - [`ErrorCode::LogMessageTooLarge`] "request metadata exceeds limit";
/// - [`ErrorCode::HeaderTooLarge`] "request headers exceed resource limits".
pub fn check_request(
    request: Option<&Request>,
    limits: Option<&ResourceLimits>,
) -> Result<(), Error> {
    let (Some(request), Some(limits)) = (
        request,
        limits.filter(|l| resource_limits::validate(Some(l))),
    ) else {
        return Err(refusal(
            ErrorCode::InvalidConfig,
            "invalid request or resource limits",
        ));
    };
    if request
        .hostname
        .is_some_and(|hostname| hostname.len() > limits.max_log_message_length)
    {
        return Err(refusal(
            ErrorCode::LogMessageTooLarge,
            "request metadata exceeds limit",
        ));
    }
    if !resource_limits::headers_ok(request.headers, Some(limits)) {
        return Err(refusal(
            ErrorCode::HeaderTooLarge,
            "request headers exceed resource limits",
        ));
    }
    Ok(())
}

/// `msconnector_dos_guard_check_response`: the response and valid limits are
/// present and the response headers pass [`resource_limits::headers_ok`].
///
/// # Errors
/// - [`ErrorCode::InvalidConfig`] "invalid response or resource limits";
/// - [`ErrorCode::HeaderTooLarge`] "response headers exceed resource limits".
pub fn check_response(
    response: Option<&Response>,
    limits: Option<&ResourceLimits>,
) -> Result<(), Error> {
    let (Some(response), Some(limits)) = (
        response,
        limits.filter(|l| resource_limits::validate(Some(l))),
    ) else {
        return Err(refusal(
            ErrorCode::InvalidConfig,
            "invalid response or resource limits",
        ));
    };
    if !resource_limits::headers_ok(response.headers, Some(limits)) {
        return Err(refusal(
            ErrorCode::HeaderTooLarge,
            "response headers exceed resource limits",
        ));
    }
    Ok(())
}

/// `msconnector_dos_guard_check_event_json_size`: valid limits are present
/// and `size` is at most `max_event_json_bytes`.
///
/// # Errors
/// - [`ErrorCode::InvalidConfig`] "invalid resource limits";
/// - [`ErrorCode::EventTooLarge`] "event JSON exceeds resource limit".
pub fn check_event_json_size(size: usize, limits: Option<&ResourceLimits>) -> Result<(), Error> {
    let Some(limits) = limits.filter(|l| resource_limits::validate(Some(l))) else {
        return Err(refusal(ErrorCode::InvalidConfig, "invalid resource limits"));
    };
    if size > limits.max_event_json_bytes {
        return Err(refusal(
            ErrorCode::EventTooLarge,
            "event JSON exceeds resource limit",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headers::Header;

    fn limits() -> ResourceLimits {
        ResourceLimits {
            max_header_count: 2,
            max_log_message_length: 8,
            max_event_json_bytes: 100,
            ..ResourceLimits::new()
        }
    }

    fn assert_refusal(result: Result<(), Error>, code: ErrorCode, message: &str) {
        assert_eq!(result, Err(Error::with(code, message, SOURCE)));
    }

    #[test]
    fn request_needs_request_and_valid_limits() {
        let request = Request::new();
        let invalid = ResourceLimits {
            max_header_count: 0,
            ..limits()
        };
        for (request, limits) in [
            (None, Some(&limits())),
            (Some(&request), None),
            (Some(&request), Some(&invalid)),
        ] {
            assert_refusal(
                check_request(request, limits),
                ErrorCode::InvalidConfig,
                "invalid request or resource limits",
            );
        }
        assert_eq!(check_request(Some(&request), Some(&limits())), Ok(()));
    }

    #[test]
    fn hostname_must_fit_the_log_message_limit() {
        let mut request = Request::new();
        request.hostname = Some(b"12345678");
        assert_eq!(check_request(Some(&request), Some(&limits())), Ok(()));
        request.hostname = Some(b"123456789");
        assert_refusal(
            check_request(Some(&request), Some(&limits())),
            ErrorCode::LogMessageTooLarge,
            "request metadata exceeds limit",
        );
        request.hostname = None;
        assert_eq!(check_request(Some(&request), Some(&limits())), Ok(()));
    }

    #[test]
    fn hostname_with_interior_nul_counts_every_byte() {
        // Intended deviation: C stops at the NUL and sees "a" (accepted).
        let mut request = Request::new();
        request.hostname = Some(b"a\0bcdefgh");
        assert_refusal(
            check_request(Some(&request), Some(&limits())),
            ErrorCode::LogMessageTooLarge,
            "request metadata exceeds limit",
        );
    }

    #[test]
    fn request_headers_are_checked_after_the_hostname() {
        let headers = [
            Header {
                name: b"a",
                value: None,
            },
            Header {
                name: b"b",
                value: None,
            },
            Header {
                name: b"c",
                value: None,
            },
        ];
        let mut request = Request::new();
        request.headers = &headers[..2];
        assert_eq!(check_request(Some(&request), Some(&limits())), Ok(()));
        request.headers = &headers;
        assert_refusal(
            check_request(Some(&request), Some(&limits())),
            ErrorCode::HeaderTooLarge,
            "request headers exceed resource limits",
        );
        request.hostname = Some(b"123456789");
        assert_refusal(
            check_request(Some(&request), Some(&limits())),
            ErrorCode::LogMessageTooLarge,
            "request metadata exceeds limit",
        );
    }

    #[test]
    fn response_checks() {
        let headers = [Header {
            name: b"",
            value: None,
        }];
        let mut response = Response::new();
        assert_eq!(check_response(Some(&response), Some(&limits())), Ok(()));
        assert_refusal(
            check_response(None, Some(&limits())),
            ErrorCode::InvalidConfig,
            "invalid response or resource limits",
        );
        assert_refusal(
            check_response(Some(&response), None),
            ErrorCode::InvalidConfig,
            "invalid response or resource limits",
        );
        response.headers = &headers;
        assert_refusal(
            check_response(Some(&response), Some(&limits())),
            ErrorCode::HeaderTooLarge,
            "response headers exceed resource limits",
        );
    }

    #[test]
    fn event_json_size_limit_is_inclusive() {
        assert_eq!(check_event_json_size(0, Some(&limits())), Ok(()));
        assert_eq!(check_event_json_size(100, Some(&limits())), Ok(()));
        assert_refusal(
            check_event_json_size(101, Some(&limits())),
            ErrorCode::EventTooLarge,
            "event JSON exceeds resource limit",
        );
        assert_refusal(
            check_event_json_size(0, None),
            ErrorCode::InvalidConfig,
            "invalid resource limits",
        );
    }
}
