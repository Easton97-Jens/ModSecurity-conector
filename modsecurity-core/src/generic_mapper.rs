// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/generic_mapper.c` and
//! `common/include/msconnector/generic_mapper.h`.
//!
//! The generic mapper copies a host-neutral request or response source into
//! the Common request or response and validates the result against the
//! mapper contract ([`request_mapper_contract::validate_output`],
//! [`response_mapper_contract::validate_output`]). A missing hostname is
//! kept missing: a server endpoint is not a client-supplied authority.
//!
//! Mapping decisions:
//! - `msconnector_generic_request_source` and
//!   `msconnector_generic_response_source` have exactly the fields of
//!   `msconnector_request` and `msconnector_response`, so they are aliases of
//!   [`Request`] and [`Response`].
//! - C fills a caller `out` struct and writes the error with `snprintf`
//!   into a caller buffer. Here the mapped value is the `Ok` value and the C
//!   message is the `Err` value (truncating it is the adapter's job). C
//!   overwrites `out` before the contract check, so a failed check leaves a
//!   filled `out` in C; here a failure returns no value.
//! - C's NULL `src` maps to `None`; a NULL `out` has no counterpart. The C
//!   check "header count > 0 with NULL headers" has no counterpart either,
//!   because a slice is never NULL (see [`crate::request`]).
//! - The `_raw` functions take the raw C contract values, as in the
//!   contract modules.

use crate::config::Config;
use crate::request::Request;
use crate::request_mapper_contract::{self, RawRequestMapperContract, RequestMapperContract};
use crate::response::Response;
use crate::response_mapper_contract::{self, RawResponseMapperContract, ResponseMapperContract};

/// `msconnector_generic_request_source`.
pub type RequestSource<'a> = Request<'a>;

/// `msconnector_generic_response_source`.
pub type ResponseSource<'a> = Response<'a>;

const MISSING_REQUEST_INPUT: &str = "missing request mapper input";
const MISSING_REQUEST_BODY_DATA: &str = "request body data is required when body size is nonzero";
const MISSING_RESPONSE_INPUT: &str = "missing response mapper input";
const MISSING_RESPONSE_BODY_DATA: &str = "response body data is required when body size is nonzero";

/// `msconnector_generic_config_init`: the C-initialized configuration
/// ([`Config::default`]).
#[must_use]
pub fn config_init() -> Config<'static> {
    Config::default()
}

/// `msconnector_generic_map_request`: see [`map_request_raw`].
///
/// # Errors
/// The C messages of [`map_request_raw`].
pub fn map_request<'a>(
    source: Option<&RequestSource<'a>>,
    contract: Option<&RequestMapperContract>,
) -> Result<Request<'a>, &'static str> {
    map_request_raw(source, contract.map(RequestMapperContract::to_raw).as_ref())
}

/// `msconnector_generic_map_request` over the raw C contract: the source
/// must be present and must not declare body bytes without data; the copy
/// must then pass [`request_mapper_contract::validate_output_raw`].
///
/// # Errors
/// In this order: "missing request mapper input", "request body data is
/// required when body size is nonzero", then the contract messages.
pub fn map_request_raw<'a>(
    source: Option<&RequestSource<'a>>,
    contract: Option<&RawRequestMapperContract>,
) -> Result<Request<'a>, &'static str> {
    let source = source.ok_or(MISSING_REQUEST_INPUT)?;
    if source.body.is_missing_data() {
        return Err(MISSING_REQUEST_BODY_DATA);
    }
    let request = *source;
    request_mapper_contract::validate_output_raw(contract, Some(&request))?;
    Ok(request)
}

/// `msconnector_generic_map_response`: see [`map_response_raw`].
///
/// # Errors
/// The C messages of [`map_response_raw`].
pub fn map_response<'a>(
    source: Option<&ResponseSource<'a>>,
    contract: Option<&ResponseMapperContract>,
) -> Result<Response<'a>, &'static str> {
    map_response_raw(
        source,
        contract.map(ResponseMapperContract::to_raw).as_ref(),
    )
}

/// `msconnector_generic_map_response` over the raw C contract: the source
/// must be present and must not declare body bytes without data; the copy
/// must then pass [`response_mapper_contract::validate_output_raw`].
///
/// # Errors
/// In this order: "missing response mapper input", "response body data is
/// required when body size is nonzero", then the contract messages.
pub fn map_response_raw<'a>(
    source: Option<&ResponseSource<'a>>,
    contract: Option<&RawResponseMapperContract>,
) -> Result<Response<'a>, &'static str> {
    let source = source.ok_or(MISSING_RESPONSE_INPUT)?;
    if source.body.is_missing_data() {
        return Err(MISSING_RESPONSE_BODY_DATA);
    }
    let response = *source;
    response_mapper_contract::validate_output_raw(contract, Some(&response))?;
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headers::Header;
    use crate::request::{Bytes, Endpoint};
    use crate::request_mapper_contract::MapperRequirement;

    const HEADERS: [Header<'static>; 1] = [Header {
        name: b"host",
        value: Some(b"example.test"),
    }];

    fn source() -> RequestSource<'static> {
        RequestSource {
            method: Some("GET"),
            uri: Some(b"/"),
            http_version: Some(b"HTTP/1.1"),
            hostname: None,
            client: Endpoint {
                address: Some("192.0.2.1"),
                port: 40000,
            },
            server: Endpoint {
                address: Some("192.0.2.2"),
                port: 443,
            },
            headers: &HEADERS,
            body: Bytes::Present(b"a=1"),
        }
    }

    #[test]
    fn config_init_is_the_c_initialized_config() {
        assert_eq!(config_init(), Config::default());
    }

    #[test]
    fn request_is_copied_unchanged_and_hostname_stays_missing() {
        let source = source();
        let mapped = map_request(Some(&source), Some(&RequestMapperContract::new()));
        assert_eq!(mapped, Ok(source));
        assert_eq!(mapped.map(|request| request.hostname), Ok(None));
    }

    #[test]
    fn request_input_checks_come_before_the_contract() {
        assert_eq!(map_request(None, None), Err("missing request mapper input"));
        let source = RequestSource {
            body: Bytes::Null(3),
            ..source()
        };
        assert_eq!(
            map_request(Some(&source), None),
            Err("request body data is required when body size is nonzero")
        );
        // A NULL body of size 0 is the C init state and passes.
        let source = RequestSource {
            body: Bytes::Null(0),
            ..self::source()
        };
        assert!(map_request(Some(&source), Some(&RequestMapperContract::new())).is_ok());
    }

    #[test]
    fn request_contract_errors_are_returned() {
        assert_eq!(map_request(Some(&source()), None), Err("missing contract"));
        let contract = RequestMapperContract {
            hostname: MapperRequirement::Required,
            ..RequestMapperContract::new()
        };
        assert_eq!(
            map_request(Some(&source()), Some(&contract)),
            Err("missing hostname")
        );
        let raw = RawRequestMapperContract {
            method: 7,
            ..RequestMapperContract::new().to_raw()
        };
        assert_eq!(
            map_request_raw(Some(&source()), Some(&raw)),
            Err("invalid requirement")
        );
    }

    #[test]
    fn response_mapping() {
        let source = ResponseSource {
            status: 200,
            http_version: Some(b"HTTP/1.1"),
            headers: &HEADERS,
            body: Bytes::Present(b"ok"),
        };
        let contract = ResponseMapperContract::new();
        assert_eq!(map_response(Some(&source), Some(&contract)), Ok(source));
        assert_eq!(
            map_response(None, Some(&contract)),
            Err("missing response mapper input")
        );
        let missing_body = ResponseSource {
            body: Bytes::Null(1),
            ..source
        };
        assert_eq!(
            map_response(Some(&missing_body), None),
            Err("response body data is required when body size is nonzero")
        );
        assert_eq!(map_response(Some(&source), None), Err("missing contract"));
    }
}
