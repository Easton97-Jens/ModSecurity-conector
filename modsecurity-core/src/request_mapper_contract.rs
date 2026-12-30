// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/request_mapper_contract.c` and its header.
//!
//! A request mapper declares which request fields it fills
//! ([`MapperRequirement`] per field); [`validate_output`] then checks a
//! mapped [`Request`] against that declaration. `method`, `uri` and
//! `headers` must always be [`MapperRequirement::Required`].
//!
//! The C validators write their message with `snprintf` into a caller
//! buffer and return `0`; here the message is the `Err` value, with the C
//! strings unchanged, and `Ok(())` is the C return `1`. C truncates the
//! message to the caller's buffer; that is the adapter's job here. C `NULL`
//! contract and request pointers are `None`.
//!
//! The C contract fields are enums that can hold any `int`. The `_raw`
//! functions take [`RawRequestMapperContract`], whose requirement fields are
//! those `int` values, and reproduce the C `"invalid requirement"` result
//! for values outside the enum.
//!
//! C behaviour kept as is:
//! - [`DEFAULT_MAX_HEADER_COUNT`] is `1024`, four times the Common ceiling
//!   [`crate::limits::MAX_HEADER_COUNT`] (`256`), and `max_header_count ==
//!   0` disables the header-count check.
//! - Only `request_body` enforces [`MapperRequirement::Unsupported`]; an
//!   unsupported `http_version`, `hostname` or endpoint that the mapper
//!   fills anyway is accepted.
//! - An endpoint is present when its address is non-empty; the port is not
//!   checked.
//! - For a body with `size > 0` and no data, `"body unsupported"` wins over
//!   `"missing body data"` when the body is unsupported.
//! - The headers themselves are not validated here (see
//!   [`crate::request_helpers::validate`]).
//!
//! The C `"missing headers"` error (`headers == NULL` with `header_count >
//! 0`) cannot occur: the headers are a slice (see [`crate::request`]).

use crate::request::{missing_bytes, missing_string, Request};

const MISSING_CONTRACT: &str = "missing contract";
const INVALID_REQUIREMENT: &str = "invalid requirement";
const METHOD_MUST_BE_REQUIRED: &str = "method must be required";
const URI_MUST_BE_REQUIRED: &str = "uri must be required";
const HEADERS_MUST_BE_REQUIRED: &str = "headers must be required";
const MISSING_REQUEST: &str = "missing request";
const MISSING_METHOD: &str = "missing method";
const MISSING_URI: &str = "missing uri";
const MISSING_HTTP_VERSION: &str = "missing http_version";
const MISSING_HOSTNAME: &str = "missing hostname";
const MISSING_CLIENT_ENDPOINT: &str = "missing client endpoint";
const MISSING_SERVER_ENDPOINT: &str = "missing server endpoint";
const TOO_MANY_HEADERS: &str = "too many headers";
const BODY_UNSUPPORTED: &str = "body unsupported";
const MISSING_BODY_DATA: &str = "missing body data";

/// C literal `1024U` from `msconnector_request_mapper_contract_init`. It
/// differs from [`crate::limits::MAX_HEADER_COUNT`] (`256`); kept as in C.
pub const DEFAULT_MAX_HEADER_COUNT: usize = 1024;

/// `msconnector_mapper_requirement`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum MapperRequirement {
    /// `MSCONNECTOR_MAPPER_REQUIRED`
    Required = 0,
    /// `MSCONNECTOR_MAPPER_OPTIONAL`
    Optional = 1,
    /// `MSCONNECTOR_MAPPER_UNSUPPORTED`
    Unsupported = 2,
}

impl MapperRequirement {
    /// Maps a raw C `msconnector_mapper_requirement` value to the enum;
    /// `None` for a value outside the C enum (C `valid_req` fails). No C
    /// counterpart.
    #[must_use]
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Required),
            1 => Some(Self::Optional),
            2 => Some(Self::Unsupported),
            _ => None,
        }
    }
}

/// `msconnector_request_mapper_contract`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequestMapperContract {
    /// Requirement for `method`.
    pub method: MapperRequirement,
    /// Requirement for `uri`.
    pub uri: MapperRequirement,
    /// Requirement for `http_version`.
    pub http_version: MapperRequirement,
    /// Requirement for `hostname`.
    pub hostname: MapperRequirement,
    /// Requirement for the client endpoint address.
    pub client_endpoint: MapperRequirement,
    /// Requirement for the server endpoint address.
    pub server_endpoint: MapperRequirement,
    /// Requirement for `headers`.
    pub headers: MapperRequirement,
    /// Requirement for the request body.
    pub request_body: MapperRequirement,
    /// Maximum header count; `0` disables the check, as in C.
    pub max_header_count: usize,
}

impl RequestMapperContract {
    /// `msconnector_request_mapper_contract_init`: method, uri, both
    /// endpoints and headers required; version, hostname and body optional;
    /// [`DEFAULT_MAX_HEADER_COUNT`] headers. The C no-op for a `NULL`
    /// contract pointer has no counterpart.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            method: MapperRequirement::Required,
            uri: MapperRequirement::Required,
            http_version: MapperRequirement::Optional,
            hostname: MapperRequirement::Optional,
            client_endpoint: MapperRequirement::Required,
            server_endpoint: MapperRequirement::Required,
            headers: MapperRequirement::Required,
            request_body: MapperRequirement::Optional,
            max_header_count: DEFAULT_MAX_HEADER_COUNT,
        }
    }

    /// The same contract with the raw C value of each requirement. No C
    /// counterpart.
    #[must_use]
    pub const fn to_raw(&self) -> RawRequestMapperContract {
        RawRequestMapperContract {
            method: self.method as i32,
            uri: self.uri as i32,
            http_version: self.http_version as i32,
            hostname: self.hostname as i32,
            client_endpoint: self.client_endpoint as i32,
            server_endpoint: self.server_endpoint as i32,
            headers: self.headers as i32,
            request_body: self.request_body as i32,
            max_header_count: self.max_header_count,
        }
    }
}

impl Default for RequestMapperContract {
    /// Same as [`RequestMapperContract::new`].
    fn default() -> Self {
        Self::new()
    }
}

/// `msconnector_request_mapper_contract` as C stores it: every requirement
/// field is the raw C enum value, which may lie outside
/// [`MapperRequirement`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawRequestMapperContract {
    /// Raw requirement for `method`.
    pub method: i32,
    /// Raw requirement for `uri`.
    pub uri: i32,
    /// Raw requirement for `http_version`.
    pub http_version: i32,
    /// Raw requirement for `hostname`.
    pub hostname: i32,
    /// Raw requirement for the client endpoint address.
    pub client_endpoint: i32,
    /// Raw requirement for the server endpoint address.
    pub server_endpoint: i32,
    /// Raw requirement for `headers`.
    pub headers: i32,
    /// Raw requirement for the request body.
    pub request_body: i32,
    /// Maximum header count; `0` disables the check, as in C.
    pub max_header_count: usize,
}

/// The C contract check, returning the typed contract on success.
fn checked(
    contract: Option<&RawRequestMapperContract>,
) -> Result<RequestMapperContract, &'static str> {
    let raw = contract.ok_or(MISSING_CONTRACT)?;
    let requirement = |value: i32| MapperRequirement::from_raw(value).ok_or(INVALID_REQUIREMENT);
    let contract = RequestMapperContract {
        method: requirement(raw.method)?,
        uri: requirement(raw.uri)?,
        http_version: requirement(raw.http_version)?,
        hostname: requirement(raw.hostname)?,
        client_endpoint: requirement(raw.client_endpoint)?,
        server_endpoint: requirement(raw.server_endpoint)?,
        headers: requirement(raw.headers)?,
        request_body: requirement(raw.request_body)?,
        max_header_count: raw.max_header_count,
    };
    if contract.method != MapperRequirement::Required {
        return Err(METHOD_MUST_BE_REQUIRED);
    }
    if contract.uri != MapperRequirement::Required {
        return Err(URI_MUST_BE_REQUIRED);
    }
    if contract.headers != MapperRequirement::Required {
        return Err(HEADERS_MUST_BE_REQUIRED);
    }
    Ok(contract)
}

/// `msconnector_request_mapper_contract_validate`. Errors, in C order:
/// `"missing contract"`, `"method must be required"`, `"uri must be
/// required"`, `"headers must be required"`.
pub fn validate(contract: Option<&RequestMapperContract>) -> Result<(), &'static str> {
    validate_raw(contract.map(RequestMapperContract::to_raw).as_ref())
}

/// `msconnector_request_mapper_contract_validate` over the raw C values:
/// as [`validate`], with `"invalid requirement"` after `"missing contract"`
/// when any requirement lies outside [`MapperRequirement`].
pub fn validate_raw(contract: Option<&RawRequestMapperContract>) -> Result<(), &'static str> {
    checked(contract).map(|_| ())
}

/// `msconnector_request_mapper_validate_output`. After [`validate`], errors
/// in C order: `"missing request"`, then for each required field `"missing
/// method"`, `"missing uri"`, `"missing http_version"`, `"missing
/// hostname"`, `"missing client endpoint"`, `"missing server endpoint"`
/// (a string is missing when `None` or its first byte is NUL, as C reads
/// it), then `"too many headers"` (only when `max_header_count > 0`),
/// `"body unsupported"` (unsupported body with `size > 0`) and `"missing
/// body data"` (`size > 0` with no data).
pub fn validate_output(
    contract: Option<&RequestMapperContract>,
    request: Option<&Request>,
) -> Result<(), &'static str> {
    validate_output_raw(
        contract.map(RequestMapperContract::to_raw).as_ref(),
        request,
    )
}

/// `msconnector_request_mapper_validate_output` over the raw C values: as
/// [`validate_output`], with the contract checked by [`validate_raw`].
pub fn validate_output_raw(
    contract: Option<&RawRequestMapperContract>,
    request: Option<&Request>,
) -> Result<(), &'static str> {
    let contract = checked(contract)?;
    let request = request.ok_or(MISSING_REQUEST)?;
    let required = |requirement: MapperRequirement| requirement == MapperRequirement::Required;
    if required(contract.method) && missing_string(request.method) {
        return Err(MISSING_METHOD);
    }
    if required(contract.uri) && missing_bytes(request.uri) {
        return Err(MISSING_URI);
    }
    if required(contract.http_version) && missing_bytes(request.http_version) {
        return Err(MISSING_HTTP_VERSION);
    }
    if required(contract.hostname) && missing_bytes(request.hostname) {
        return Err(MISSING_HOSTNAME);
    }
    if required(contract.client_endpoint) && missing_string(request.client.address) {
        return Err(MISSING_CLIENT_ENDPOINT);
    }
    if required(contract.server_endpoint) && missing_string(request.server.address) {
        return Err(MISSING_SERVER_ENDPOINT);
    }
    // C "missing headers" (headers == NULL, header_count > 0) cannot occur.
    if contract.max_header_count > 0 && request.headers.len() > contract.max_header_count {
        return Err(TOO_MANY_HEADERS);
    }
    if contract.request_body == MapperRequirement::Unsupported && request.body.size() > 0 {
        return Err(BODY_UNSUPPORTED);
    }
    if request.body.is_missing_data() {
        return Err(MISSING_BODY_DATA);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headers::Header;
    use crate::request::{Bytes, Endpoint};

    const ALL: [MapperRequirement; 3] = [
        MapperRequirement::Required,
        MapperRequirement::Optional,
        MapperRequirement::Unsupported,
    ];

    fn full_request<'a>(headers: &'a [Header<'a>]) -> Request<'a> {
        Request {
            method: Some("POST"),
            uri: Some(b"/submit"),
            http_version: Some(b"1.1"),
            hostname: Some(b"example.test"),
            client: Endpoint {
                address: Some("192.0.2.1"),
                port: 40000,
            },
            server: Endpoint {
                address: Some("192.0.2.2"),
                port: 443,
            },
            headers,
            body: Bytes::Present(b"body"),
        }
    }

    #[test]
    fn requirement_discriminants_match_c() {
        assert_eq!(MapperRequirement::Required as i32, 0);
        assert_eq!(MapperRequirement::Optional as i32, 1);
        assert_eq!(MapperRequirement::Unsupported as i32, 2);
        for raw in -1..=3 {
            assert_eq!(
                MapperRequirement::from_raw(raw).map(|r| r as i32),
                (0..=2).contains(&raw).then_some(raw)
            );
        }
    }

    #[test]
    fn defaults_match_c_init() {
        let contract = RequestMapperContract::new();
        assert_eq!(contract.method, MapperRequirement::Required);
        assert_eq!(contract.uri, MapperRequirement::Required);
        assert_eq!(contract.http_version, MapperRequirement::Optional);
        assert_eq!(contract.hostname, MapperRequirement::Optional);
        assert_eq!(contract.client_endpoint, MapperRequirement::Required);
        assert_eq!(contract.server_endpoint, MapperRequirement::Required);
        assert_eq!(contract.headers, MapperRequirement::Required);
        assert_eq!(contract.request_body, MapperRequirement::Optional);
        assert_eq!(contract.max_header_count, 1024);
        assert_eq!(RequestMapperContract::default(), contract);
        assert_eq!(validate(Some(&contract)), Ok(()));
    }

    #[test]
    fn validate_every_requirement_combination() {
        assert_eq!(validate(None), Err("missing contract"));
        assert_eq!(validate_raw(None), Err("missing contract"));
        for index in 0..3usize.pow(8) {
            let pick = |slot: u32| ALL[index / 3usize.pow(slot) % 3];
            let contract = RequestMapperContract {
                method: pick(0),
                uri: pick(1),
                http_version: pick(2),
                hostname: pick(3),
                client_endpoint: pick(4),
                server_endpoint: pick(5),
                headers: pick(6),
                request_body: pick(7),
                max_header_count: 0,
            };
            let expected = if contract.method != MapperRequirement::Required {
                Err("method must be required")
            } else if contract.uri != MapperRequirement::Required {
                Err("uri must be required")
            } else if contract.headers != MapperRequirement::Required {
                Err("headers must be required")
            } else {
                Ok(())
            };
            assert_eq!(validate(Some(&contract)), expected, "{contract:?}");
            assert_eq!(validate_raw(Some(&contract.to_raw())), expected);
        }
    }

    #[test]
    fn invalid_raw_requirement_wins_over_must_be_required() {
        let setters: [fn(&mut RawRequestMapperContract, i32); 8] = [
            |c, v| c.method = v,
            |c, v| c.uri = v,
            |c, v| c.http_version = v,
            |c, v| c.hostname = v,
            |c, v| c.client_endpoint = v,
            |c, v| c.server_endpoint = v,
            |c, v| c.headers = v,
            |c, v| c.request_body = v,
        ];
        for set in setters {
            for bad in [-1, 3, i32::MIN, i32::MAX] {
                let mut raw = RequestMapperContract::new().to_raw();
                raw.method = MapperRequirement::Optional as i32;
                set(&mut raw, bad);
                assert_eq!(validate_raw(Some(&raw)), Err("invalid requirement"));
                assert_eq!(
                    validate_output_raw(Some(&raw), None),
                    Err("invalid requirement")
                );
            }
        }
    }

    #[test]
    fn output_checks_follow_c_order() {
        let contract = RequestMapperContract::new();
        let request = full_request(&[]);
        assert_eq!(validate_output(Some(&contract), Some(&request)), Ok(()));
        assert_eq!(
            validate_output(None, Some(&request)),
            Err("missing contract")
        );
        assert_eq!(
            validate_output(Some(&contract), None),
            Err("missing request")
        );
        assert_eq!(
            validate_output(Some(&contract), Some(&Request::new())),
            Err("missing method")
        );

        let all_required = RequestMapperContract {
            http_version: MapperRequirement::Required,
            hostname: MapperRequirement::Required,
            ..contract
        };
        type Setter = fn(&mut Request<'static>, Option<&'static str>);
        let cases: [(Setter, &str); 6] = [
            (|r, v| r.method = v, "missing method"),
            (|r, v| r.uri = v.map(str::as_bytes), "missing uri"),
            (
                |r, v| r.http_version = v.map(str::as_bytes),
                "missing http_version",
            ),
            (|r, v| r.hostname = v.map(str::as_bytes), "missing hostname"),
            (|r, v| r.client.address = v, "missing client endpoint"),
            (|r, v| r.server.address = v, "missing server endpoint"),
        ];
        for (set, message) in cases {
            for missing in [None, Some(""), Some("\0"), Some("\0x")] {
                let mut request = full_request(&[]);
                set(&mut request, missing);
                assert_eq!(
                    validate_output(Some(&all_required), Some(&request)),
                    Err(message)
                );
            }
            // C reads only the first byte.
            let mut request = full_request(&[]);
            set(&mut request, Some("x\0"));
            assert_eq!(validate_output(Some(&all_required), Some(&request)), Ok(()));
        }
    }

    #[test]
    fn optional_and_unsupported_fields_are_not_checked() {
        let lenient = RequestMapperContract {
            http_version: MapperRequirement::Unsupported,
            hostname: MapperRequirement::Unsupported,
            client_endpoint: MapperRequirement::Optional,
            server_endpoint: MapperRequirement::Unsupported,
            ..RequestMapperContract::new()
        };
        // Questionable C behaviour kept: unsupported fields may be filled.
        assert_eq!(
            validate_output(Some(&lenient), Some(&full_request(&[]))),
            Ok(())
        );
        let bare = Request {
            method: Some("GET"),
            uri: Some(b"/"),
            ..Request::new()
        };
        assert_eq!(validate_output(Some(&lenient), Some(&bare)), Ok(()));
        // The default contract requires both endpoint addresses, not ports.
        let no_port = Request {
            client: Endpoint {
                address: Some("a"),
                port: -1,
            },
            server: Endpoint {
                address: Some("b"),
                port: 70000,
            },
            ..bare
        };
        assert_eq!(
            validate_output(Some(&RequestMapperContract::new()), Some(&no_port)),
            Ok(())
        );
    }

    #[test]
    fn header_count_boundary() {
        let one = Header {
            name: b"a",
            value: Some(b"b"),
        };
        let headers = [one; DEFAULT_MAX_HEADER_COUNT + 1];
        let contract = RequestMapperContract::new();
        let at = full_request(&headers[..DEFAULT_MAX_HEADER_COUNT]);
        let over = full_request(&headers);
        assert_eq!(validate_output(Some(&contract), Some(&at)), Ok(()));
        assert_eq!(
            validate_output(Some(&contract), Some(&over)),
            Err("too many headers")
        );
        let tight = RequestMapperContract {
            max_header_count: 2,
            ..contract
        };
        assert_eq!(
            validate_output(Some(&tight), Some(&full_request(&headers[..2]))),
            Ok(())
        );
        assert_eq!(
            validate_output(Some(&tight), Some(&full_request(&headers[..3]))),
            Err("too many headers")
        );
        let unlimited = RequestMapperContract {
            max_header_count: 0,
            ..contract
        };
        assert_eq!(validate_output(Some(&unlimited), Some(&over)), Ok(()));
        // The header-count check comes before the body checks.
        let over_without_body_data = Request {
            body: Bytes::Null(1),
            ..over
        };
        assert_eq!(
            validate_output(Some(&contract), Some(&over_without_body_data)),
            Err("too many headers")
        );
    }

    #[test]
    fn body_checks() {
        for requirement in ALL {
            let contract = RequestMapperContract {
                request_body: requirement,
                ..RequestMapperContract::new()
            };
            let unsupported = requirement == MapperRequirement::Unsupported;
            for (body, expected) in [
                (Bytes::EMPTY, Ok(())),
                (Bytes::Present(b""), Ok(())),
                (
                    Bytes::Present(b"x"),
                    if unsupported {
                        Err("body unsupported")
                    } else {
                        Ok(())
                    },
                ),
                (
                    Bytes::Null(1),
                    if unsupported {
                        Err("body unsupported")
                    } else {
                        Err("missing body data")
                    },
                ),
            ] {
                let request = Request {
                    body,
                    ..full_request(&[])
                };
                assert_eq!(
                    validate_output(Some(&contract), Some(&request)),
                    expected,
                    "{requirement:?} {body:?}"
                );
            }
        }
    }
}
