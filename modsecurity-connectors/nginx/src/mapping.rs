// SPDX-License-Identifier: Apache-2.0
//! NGINX request/response head mapping through the Common contracts.
//!
//! These functions are the safe Rust core of the NGINX adapter. They are
//! called from the FFI layer (`ffi`) after NGINX request/response metadata
//! has been gathered.

use modsecurity_core::{
    generic_mapper,
    headers::{find_first, Header},
    request::Bytes,
    request::Request,
    request_mapper_contract::RequestMapperContract,
    resource_limits::{headers_ok, ResourceLimits},
    response::Response,
    response_mapper_contract::ResponseMapperContract,
};

/// Maps fields borrowed from an NGINX `ngx_http_request_t` into a Common
/// `Request`. The request target is NGINX's `unparsed_uri`; the first `Host`
/// header supplies the hostname. NGINX streams the body separately.
///
/// # Errors
/// Returns an error for an invalid Host header, excessive header size, or a
/// failed Common mapping contract.
pub fn map_request_head<'a>(
    source: Request<'a>,
    unparsed_uri: &'a str,
    contract: &RequestMapperContract,
) -> Result<Request<'a>, &'static str> {
    let hostname = find_first(source.headers, "Host")
        .and_then(|header| header.value)
        .filter(|value| !value.is_empty() && !value.contains(&0))
        .and_then(|value| std::str::from_utf8(value).ok())
        .ok_or("missing or invalid Host header")?;
    if !headers_ok(source.headers, Some(&ResourceLimits::new())) {
        return Err("NGINX request headers exceed resource limits");
    }
    let mapped = Request {
        uri: Some(unparsed_uri),
        hostname: Some(hostname),
        body: Bytes::EMPTY,
        ..source
    };
    generic_mapper::map_request(Some(&mapped), Some(contract))
}

/// Maps the prepared NGINX response head, including the host's status and
/// headers from the NGINX output tables.
///
/// `err_status` takes precedence over `headers_out.status`, then defaults to
/// 200.
///
/// # Errors
/// Returns an error if the headers exceed the Common budget or the response
/// head fails the mapping contract.
pub fn map_response_head<'a>(
    headers: &'a [Header<'a>],
    http_version: &'a str,
    error_status: i32,
    headers_out_status: i32,
    contract: &ResponseMapperContract,
) -> Result<Response<'a>, &'static str> {
    let status = match (error_status, headers_out_status) {
        (0, 0) => 200,
        (0, status) => status,
        (status, _) => status,
    };
    let source = Response {
        status,
        http_version: Some(http_version),
        headers,
        body: Bytes::EMPTY,
    };
    generic_mapper::map_response(Some(&source), Some(contract))
}
