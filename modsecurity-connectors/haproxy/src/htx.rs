// SPDX-License-Identifier: Apache-2.0
//! Mapping of head fields extracted from HAProxy's native HTX start line.

use modsecurity_core::{
    generic_mapper,
    request::{Bytes, Request},
    request_mapper_contract::RequestMapperContract,
    response::Response,
    response_mapper_contract::ResponseMapperContract,
};

/// Maps the request head, translating the native HTX request version into
/// the bare version expected by the native mapper. The body arrives later.
///
/// # Errors
/// Returns an error for an unsupported request version or a Common contract
/// failure.
pub fn map_request_head<'a>(
    source: Request<'a>,
    htx_version: &[u8],
    contract: &RequestMapperContract,
) -> Result<Request<'a>, &'static str> {
    let version = match htx_version {
        b"HTTP/1.0" => "1.0",
        b"HTTP/1.1" => "1.1",
        b"HTTP/2.0" => "2.0",
        _ => return Err("unsupported HTX request version"),
    };
    let mapped = Request {
        http_version: Some(version.as_bytes()),
        body: Bytes::EMPTY,
        ..source
    };
    generic_mapper::map_request(Some(&mapped), Some(contract))
}

/// Maps the response head. HTX retains the response version as supplied and
/// uses the positive frontend transaction status, defaulting to 200.
///
/// # Errors
/// Returns the Common mapper error if the response head fails its contract.
pub fn map_response_head<'a>(
    source: Response<'a>,
    contract: &ResponseMapperContract,
) -> Result<Response<'a>, &'static str> {
    let mapped = Response {
        status: if source.status > 0 {
            source.status
        } else {
            200
        },
        body: Bytes::EMPTY,
        ..source
    };
    generic_mapper::map_response(Some(&mapped), Some(contract))
}

#[cfg(test)]
mod tests {
    use super::*;
    use modsecurity_core::request::Endpoint;

    #[test]
    fn request_uses_bare_version_and_response_preserves_the_host_value() {
        let request = Request {
            method: Some("GET"),
            uri: Some(b"/"),
            client: Endpoint {
                address: Some("192.0.2.1"),
                port: 40000,
            },
            server: Endpoint {
                address: Some("192.0.2.2"),
                port: 443,
            },
            ..Request::new()
        };
        for (htx, bare) in [
            ("HTTP/1.0", "1.0"),
            ("HTTP/1.1", "1.1"),
            ("HTTP/2.0", "2.0"),
        ] {
            let mapped =
                map_request_head(request, htx.as_bytes(), &RequestMapperContract::new()).unwrap();
            assert_eq!(mapped.http_version, Some(bare.as_bytes()));
        }
        let response = Response {
            status: 0,
            http_version: Some(b"HTTP/2.0"),
            headers: &[],
            body: Bytes::Present(b"streamed later"),
        };
        let mapped = map_response_head(response, &ResponseMapperContract::new()).unwrap();
        assert_eq!(mapped.status, 200);
        assert_eq!(mapped.http_version, Some(b"HTTP/2.0".as_slice()));
        assert_eq!(mapped.body, Bytes::EMPTY);
    }
}
