// SPDX-License-Identifier: Apache-2.0
//! Bounded copies of callback-owned request/response heads.
use super::*;
use modsecurity_core::{
    headers::Header,
    request::Endpoint,
    resource_limits::{self, ResourceLimits},
    response::Response,
};
use zeroize::Zeroizing;

type OwnedHeaders = Vec<(Zeroizing<Vec<u8>>, Option<Zeroizing<Vec<u8>>>)>;

fn copy_headers(headers: &[Header<'_>]) -> Result<OwnedHeaders, Error> {
    if !resource_limits::headers_ok(headers, Some(&ResourceLimits::new())) {
        return Err(unavailable());
    }
    Ok(headers
        .iter()
        .map(|h| {
            (
                Zeroizing::new(h.name.to_vec()),
                h.value.map(|v| Zeroizing::new(v.to_vec())),
            )
        })
        .collect())
}

fn headers(raw: &OwnedHeaders) -> Vec<Header<'_>> {
    raw.iter()
        .map(|(name, value)| Header {
            name,
            value: value.as_ref().map(|v| v.as_slice()),
        })
        .collect()
}

fn copy(value: Option<&[u8]>, maximum: usize) -> Result<Option<Zeroizing<Vec<u8>>>, Error> {
    if value.is_some_and(|v| v.len() > maximum) {
        return Err(unavailable());
    }
    Ok(value.map(|v| Zeroizing::new(v.to_vec())))
}

pub(super) struct RequestHead {
    method: Option<Zeroizing<String>>,
    uri: Option<Zeroizing<Vec<u8>>>,
    version: Option<Zeroizing<Vec<u8>>>,
    hostname: Option<Zeroizing<Vec<u8>>>,
    client: Option<Zeroizing<String>>,
    client_port: i32,
    server: Option<Zeroizing<String>>,
    server_port: i32,
    headers: OwnedHeaders,
}

impl RequestHead {
    pub fn copy(request: &Request<'_>) -> Result<Self, Error> {
        if request.method.is_some_and(|v| v.len() > 255)
            || request.client.address.is_some_and(|v| v.len() > 1023)
            || request.server.address.is_some_and(|v| v.len() > 1023)
        {
            return Err(unavailable());
        }
        Ok(Self {
            method: request.method.map(|s| Zeroizing::new(s.to_owned())),
            uri: copy(request.uri, 16383)?,
            version: copy(request.http_version, 63)?,
            hostname: copy(
                request.hostname,
                ResourceLimits::new().max_header_value_size,
            )?,
            client: request.client.address.map(|s| Zeroizing::new(s.to_owned())),
            client_port: request.client.port,
            server: request.server.address.map(|s| Zeroizing::new(s.to_owned())),
            server_port: request.server.port,
            headers: copy_headers(request.headers)?,
        })
    }

    pub fn with<T>(&self, call: impl FnOnce(&Request<'_>) -> T) -> T {
        let headers = headers(&self.headers);
        call(&Request {
            method: self.method.as_deref().map(String::as_str),
            uri: self.uri.as_deref().map(Vec::as_slice),
            http_version: self.version.as_deref().map(Vec::as_slice),
            hostname: self.hostname.as_deref().map(Vec::as_slice),
            headers: &headers,
            client: Endpoint {
                address: self.client.as_deref().map(String::as_str),
                port: self.client_port,
            },
            server: Endpoint {
                address: self.server.as_deref().map(String::as_str),
                port: self.server_port,
            },
            ..Request::new()
        })
    }
}

pub(super) struct ResponseHead {
    status: i32,
    version: Option<Zeroizing<Vec<u8>>>,
    headers: OwnedHeaders,
}

impl ResponseHead {
    pub fn copy(response: &Response<'_>) -> Result<Self, Error> {
        Ok(Self {
            status: response.status,
            version: copy(response.http_version, 63)?,
            headers: copy_headers(response.headers)?,
        })
    }
    pub fn with<T>(&self, call: impl FnOnce(&Response<'_>) -> T) -> T {
        let headers = headers(&self.headers);
        call(&Response {
            status: self.status,
            http_version: self.version.as_deref().map(Vec::as_slice),
            headers: &headers,
            body: modsecurity_core::request::Bytes::EMPTY,
        })
    }
}
