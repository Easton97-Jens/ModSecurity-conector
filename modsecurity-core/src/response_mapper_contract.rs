// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/response_mapper_contract.c` and its header.
//!
//! A response mapper declares which response fields it fills
//! ([`MapperRequirement`] per field, the enum of
//! [`crate::request_mapper_contract`], as the C header includes it from
//! `request_mapper_contract.h`); [`validate_output`] then checks a mapped
//! [`Response`] against that declaration. `status` and `headers` must
//! always be [`MapperRequirement::Required`], and a required status must be
//! `100..=599`.
//!
//! Errors, `None` for C `NULL` pointers and the `_raw` functions follow
//! [`crate::request_mapper_contract`].
//!
//! C behaviour kept as is:
//! - Unlike the request validator, [`validate_output`] does NOT reject a
//!   body with `size > 0` and no data ([`crate::request::Bytes::Null`]);
//!   only [`crate::response_helpers::validate`] does.
//! - [`DEFAULT_MAX_HEADER_COUNT`] is `1024`, four times the Common ceiling
//!   [`crate::limits::MAX_HEADER_COUNT`] (`256`), and `max_header_count ==
//!   0` disables the header-count check.
//! - Only `response_body` enforces [`MapperRequirement::Unsupported`]; an
//!   unsupported `http_version` that the mapper fills anyway is accepted.
//! - The status range is C's local `valid_status` (`100..=599`), equal to
//!   [`crate::http_status::is_valid`] but not shared with it in C; status
//!   `0`, which [`crate::response_helpers::validate`] accepts as unset, is
//!   `"invalid status"` here.
//!
//! The C `"missing headers"` error (`headers == NULL` with `header_count >
//! 0`) cannot occur: the headers are a slice (see [`crate::request`]).

use crate::request::missing_bytes;
use crate::request_mapper_contract::MapperRequirement;
use crate::response::Response;

const MISSING_CONTRACT: &str = "missing contract";
const INVALID_REQUIREMENT: &str = "invalid requirement";
const STATUS_MUST_BE_REQUIRED: &str = "status must be required";
const HEADERS_MUST_BE_REQUIRED: &str = "headers must be required";
const MISSING_RESPONSE: &str = "missing response";
const INVALID_STATUS: &str = "invalid status";
const MISSING_HTTP_VERSION: &str = "missing http_version";
const TOO_MANY_HEADERS: &str = "too many headers";
const BODY_UNSUPPORTED: &str = "body unsupported";

/// C literal `1024U` from `msconnector_response_mapper_contract_init`. It
/// differs from [`crate::limits::MAX_HEADER_COUNT`] (`256`); kept as in C.
pub const DEFAULT_MAX_HEADER_COUNT: usize = 1024;

/// `msconnector_response_mapper_contract`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResponseMapperContract {
    /// Requirement for `status`.
    pub status: MapperRequirement,
    /// Requirement for `http_version`.
    pub http_version: MapperRequirement,
    /// Requirement for `headers`.
    pub headers: MapperRequirement,
    /// Requirement for the response body.
    pub response_body: MapperRequirement,
    /// Maximum header count; `0` disables the check, as in C.
    pub max_header_count: usize,
}

impl ResponseMapperContract {
    /// `msconnector_response_mapper_contract_init`: status and headers
    /// required, version and body optional, [`DEFAULT_MAX_HEADER_COUNT`]
    /// headers. The C no-op for a `NULL` contract pointer has no
    /// counterpart.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            status: MapperRequirement::Required,
            http_version: MapperRequirement::Optional,
            headers: MapperRequirement::Required,
            response_body: MapperRequirement::Optional,
            max_header_count: DEFAULT_MAX_HEADER_COUNT,
        }
    }

    /// The same contract with the raw C value of each requirement. No C
    /// counterpart.
    #[must_use]
    pub const fn to_raw(&self) -> RawResponseMapperContract {
        RawResponseMapperContract {
            status: self.status as i32,
            http_version: self.http_version as i32,
            headers: self.headers as i32,
            response_body: self.response_body as i32,
            max_header_count: self.max_header_count,
        }
    }
}

impl Default for ResponseMapperContract {
    /// Same as [`ResponseMapperContract::new`].
    fn default() -> Self {
        Self::new()
    }
}

/// `msconnector_response_mapper_contract` as C stores it: every
/// requirement field is the raw C enum value, which may lie outside
/// [`MapperRequirement`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawResponseMapperContract {
    /// Raw requirement for `status`.
    pub status: i32,
    /// Raw requirement for `http_version`.
    pub http_version: i32,
    /// Raw requirement for `headers`.
    pub headers: i32,
    /// Raw requirement for the response body.
    pub response_body: i32,
    /// Maximum header count; `0` disables the check, as in C.
    pub max_header_count: usize,
}

/// C `static int valid_status(int status)`: `100..=599`.
const fn valid_status(status: i32) -> bool {
    status >= 100 && status <= 599
}

/// The C contract check, returning the typed contract on success.
fn checked(
    contract: Option<&RawResponseMapperContract>,
) -> Result<ResponseMapperContract, &'static str> {
    let raw = contract.ok_or(MISSING_CONTRACT)?;
    let requirement = |value: i32| MapperRequirement::from_raw(value).ok_or(INVALID_REQUIREMENT);
    let contract = ResponseMapperContract {
        status: requirement(raw.status)?,
        http_version: requirement(raw.http_version)?,
        headers: requirement(raw.headers)?,
        response_body: requirement(raw.response_body)?,
        max_header_count: raw.max_header_count,
    };
    if contract.status != MapperRequirement::Required {
        return Err(STATUS_MUST_BE_REQUIRED);
    }
    if contract.headers != MapperRequirement::Required {
        return Err(HEADERS_MUST_BE_REQUIRED);
    }
    Ok(contract)
}

/// `msconnector_response_mapper_contract_validate`. Errors, in C order:
/// `"missing contract"`, `"status must be required"`, `"headers must be
/// required"`.
pub fn validate(contract: Option<&ResponseMapperContract>) -> Result<(), &'static str> {
    validate_raw(contract.map(ResponseMapperContract::to_raw).as_ref())
}

/// `msconnector_response_mapper_contract_validate` over the raw C values:
/// as [`validate`], with `"invalid requirement"` after `"missing contract"`
/// when any requirement lies outside [`MapperRequirement`].
pub fn validate_raw(contract: Option<&RawResponseMapperContract>) -> Result<(), &'static str> {
    checked(contract).map(|_| ())
}

/// `msconnector_response_mapper_validate_output`. After [`validate`],
/// errors in C order: `"missing response"`, `"invalid status"` (status
/// outside `100..=599`), `"missing http_version"` (when required; `None` or
/// a first byte NUL, as C reads it), `"too many headers"` (only when
/// `max_header_count > 0`) and `"body unsupported"` (unsupported body with
/// `size > 0`). A body with `size > 0` and no data passes (see the module
/// docs).
pub fn validate_output(
    contract: Option<&ResponseMapperContract>,
    response: Option<&Response>,
) -> Result<(), &'static str> {
    validate_output_raw(
        contract.map(ResponseMapperContract::to_raw).as_ref(),
        response,
    )
}

/// `msconnector_response_mapper_validate_output` over the raw C values: as
/// [`validate_output`], with the contract checked by [`validate_raw`].
pub fn validate_output_raw(
    contract: Option<&RawResponseMapperContract>,
    response: Option<&Response>,
) -> Result<(), &'static str> {
    let contract = checked(contract)?;
    let response = response.ok_or(MISSING_RESPONSE)?;
    let required = |requirement: MapperRequirement| requirement == MapperRequirement::Required;
    if required(contract.status) && !valid_status(response.status) {
        return Err(INVALID_STATUS);
    }
    if required(contract.http_version) && missing_bytes(response.http_version) {
        return Err(MISSING_HTTP_VERSION);
    }
    // C "missing headers" (headers == NULL, header_count > 0) cannot occur.
    if contract.max_header_count > 0 && response.headers.len() > contract.max_header_count {
        return Err(TOO_MANY_HEADERS);
    }
    if contract.response_body == MapperRequirement::Unsupported && response.body.size() > 0 {
        return Err(BODY_UNSUPPORTED);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headers::Header;
    use crate::request::Bytes;
    use crate::response_helpers;

    const ALL: [MapperRequirement; 3] = [
        MapperRequirement::Required,
        MapperRequirement::Optional,
        MapperRequirement::Unsupported,
    ];

    fn response<'a>(status: i32, headers: &'a [Header<'a>]) -> Response<'a> {
        Response {
            status,
            http_version: Some(b"1.1"),
            headers,
            body: Bytes::Present(b"body"),
        }
    }

    #[test]
    fn defaults_match_c_init() {
        let contract = ResponseMapperContract::new();
        assert_eq!(contract.status, MapperRequirement::Required);
        assert_eq!(contract.http_version, MapperRequirement::Optional);
        assert_eq!(contract.headers, MapperRequirement::Required);
        assert_eq!(contract.response_body, MapperRequirement::Optional);
        assert_eq!(contract.max_header_count, 1024);
        assert_eq!(ResponseMapperContract::default(), contract);
        assert_eq!(validate(Some(&contract)), Ok(()));
    }

    #[test]
    fn validate_every_requirement_combination() {
        assert_eq!(validate(None), Err("missing contract"));
        assert_eq!(validate_raw(None), Err("missing contract"));
        for index in 0..3usize.pow(4) {
            let pick = |slot: u32| ALL[index / 3usize.pow(slot) % 3];
            let contract = ResponseMapperContract {
                status: pick(0),
                http_version: pick(1),
                headers: pick(2),
                response_body: pick(3),
                max_header_count: 0,
            };
            let expected = if contract.status != MapperRequirement::Required {
                Err("status must be required")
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
        let setters: [fn(&mut RawResponseMapperContract, i32); 4] = [
            |c, v| c.status = v,
            |c, v| c.http_version = v,
            |c, v| c.headers = v,
            |c, v| c.response_body = v,
        ];
        for set in setters {
            for bad in [-1, 3, i32::MIN, i32::MAX] {
                let mut raw = ResponseMapperContract::new().to_raw();
                raw.headers = MapperRequirement::Unsupported as i32;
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
    fn status_range_matches_c() {
        let contract = ResponseMapperContract::new();
        for status in -1..=700 {
            let expected = if (100..=599).contains(&status) {
                Ok(())
            } else {
                Err("invalid status")
            };
            assert_eq!(
                validate_output(Some(&contract), Some(&response(status, &[]))),
                expected,
                "status {status}"
            );
        }
        for status in [i32::MIN, i32::MAX] {
            assert_eq!(
                validate_output(Some(&contract), Some(&response(status, &[]))),
                Err("invalid status")
            );
        }
        // Status 0 is "unset" for the helper validator, invalid here.
        assert!(response_helpers::validate(Some(&response(0, &[]))));
    }

    #[test]
    fn output_checks_follow_c_order() {
        let contract = ResponseMapperContract::new();
        assert_eq!(
            validate_output(Some(&contract), Some(&response(200, &[]))),
            Ok(())
        );
        assert_eq!(
            validate_output(None, Some(&response(200, &[]))),
            Err("missing contract")
        );
        assert_eq!(
            validate_output(Some(&contract), None),
            Err("missing response")
        );
        assert_eq!(
            validate_output(Some(&contract), Some(&Response::new())),
            Err("invalid status")
        );
        let version_required = ResponseMapperContract {
            http_version: MapperRequirement::Required,
            ..contract
        };
        for missing in [None, Some(""), Some("\0"), Some("\0x")] {
            let resp = Response {
                http_version: missing.map(str::as_bytes),
                ..response(200, &[])
            };
            assert_eq!(
                validate_output(Some(&version_required), Some(&resp)),
                Err("missing http_version")
            );
            // Optional and unsupported versions are not checked.
            assert_eq!(validate_output(Some(&contract), Some(&resp)), Ok(()));
            // The status check comes first.
            let both = Response { status: 99, ..resp };
            assert_eq!(
                validate_output(Some(&version_required), Some(&both)),
                Err("invalid status")
            );
        }
        let resp = Response {
            http_version: Some(b"2\0x"),
            ..response(200, &[])
        };
        assert_eq!(
            validate_output(Some(&version_required), Some(&resp)),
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
        let contract = ResponseMapperContract::new();
        assert_eq!(
            validate_output(
                Some(&contract),
                Some(&response(200, &headers[..DEFAULT_MAX_HEADER_COUNT]))
            ),
            Ok(())
        );
        assert_eq!(
            validate_output(Some(&contract), Some(&response(200, &headers))),
            Err("too many headers")
        );
        let unlimited = ResponseMapperContract {
            max_header_count: 0,
            ..contract
        };
        assert_eq!(
            validate_output(Some(&unlimited), Some(&response(200, &headers))),
            Ok(())
        );
        let tight = ResponseMapperContract {
            max_header_count: 1,
            ..contract
        };
        assert_eq!(
            validate_output(Some(&tight), Some(&response(200, &headers[..1]))),
            Ok(())
        );
        assert_eq!(
            validate_output(Some(&tight), Some(&response(200, &headers[..2]))),
            Err("too many headers")
        );
    }

    #[test]
    fn body_checks_do_not_reject_missing_data() {
        for requirement in ALL {
            let contract = ResponseMapperContract {
                response_body: requirement,
                ..ResponseMapperContract::new()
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
                // C asymmetry kept: no "missing body data" error here.
                (
                    Bytes::Null(1),
                    if unsupported {
                        Err("body unsupported")
                    } else {
                        Ok(())
                    },
                ),
            ] {
                let resp = Response {
                    body,
                    ..response(200, &[])
                };
                assert_eq!(
                    validate_output(Some(&contract), Some(&resp)),
                    expected,
                    "{requirement:?} {body:?}"
                );
            }
        }
        // The helper validator does reject it.
        let resp = Response {
            body: Bytes::Null(1),
            ..response(200, &[])
        };
        assert!(!response_helpers::validate(Some(&resp)));
    }
}
