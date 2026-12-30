// SPDX-License-Identifier: Apache-2.0
//! Request head mapping for the patched lighttpd host module.

use modsecurity_core::{
    generic_mapper,
    headers::Header,
    request::{Endpoint, Request},
    request_mapper_contract::RequestMapperContract,
};

/// Values borrowed from `request_st`. The host adapter supplies type-checked
/// header entries after enforcing its native byte budget.
#[derive(Debug, Clone, Copy)]
pub struct RequestHead<'a> {
    /// Value of `http_method_buf(request->http_method)`.
    pub method: &'a str,
    /// Request target as supplied by lighttpd.
    pub target: Option<&'a [u8]>,
    /// Value of `http_version_buf(request->http_version)`.
    pub http_version: &'a str,
    /// Request authority from `request_st.http_host`.
    pub http_host: Option<&'a [u8]>,
    /// Client address supplied by lighttpd.
    pub client_address: Option<&'a str>,
    /// Client port if the native address is available.
    pub client_port: Option<u16>,
    /// Server name from `request_st.server_name`, independent of `http_host`.
    pub server_name: Option<&'a str>,
    /// Port of the native listening socket, if available.
    pub listener_port: Option<u16>,
    /// The request header list in its original order.
    pub headers: &'a [Header<'a>],
}

/// Maps the patched host request head. The host streams the body separately.
///
/// # Errors
/// Returns the Common mapper error if the head fails its contract.
pub fn map_request_head<'a>(
    head: RequestHead<'a>,
    contract: &RequestMapperContract,
) -> Result<Request<'a>, &'static str> {
    let source = Request {
        method: Some(head.method),
        uri: head.target,
        http_version: Some(head.http_version.as_bytes()),
        hostname: head.http_host,
        client: Endpoint {
            address: head.client_address,
            port: i32::from(head.client_port.unwrap_or_default()),
        },
        server: Endpoint {
            address: head.server_name,
            port: i32::from(head.listener_port.unwrap_or_default()),
        },
        headers: head.headers,
        ..Request::new()
    };
    generic_mapper::map_request(Some(&source), Some(contract))
}

#[cfg(test)]
mod tests {
    use super::*;
    use modsecurity_core::request::Bytes;
    use modsecurity_core::request_mapper_contract::MapperRequirement;

    #[test]
    fn preserves_target_and_keeps_authority_distinct_from_listener() {
        let headers = [Header {
            name: b"Host",
            value: Some(b"example.test"),
        }];
        let head = RequestHead {
            method: "POST",
            target: Some(b"/a%2Fb?x=1"),
            http_version: "HTTP/1.1",
            http_host: Some(b"example.test"),
            client_address: Some("192.0.2.1"),
            client_port: None,
            server_name: Some("listener.test"),
            listener_port: Some(443),
            headers: &headers,
        };
        let contract = RequestMapperContract {
            hostname: MapperRequirement::Required,
            ..RequestMapperContract::new()
        };
        let mapped = map_request_head(head, &contract).unwrap();
        assert_eq!(mapped.uri, head.target);
        assert_eq!(mapped.hostname, Some(b"example.test".as_slice()));
        assert_eq!(mapped.server.address, Some("listener.test"));
        assert_eq!(mapped.server.port, 443);
        assert_eq!(mapped.client.port, 0);
        assert_eq!(mapped.headers, &headers);
        assert_eq!(mapped.body, Bytes::EMPTY);
        let missing_host = RequestHead {
            http_host: None,
            ..head
        };
        assert_eq!(
            map_request_head(missing_host, &contract),
            Err("missing hostname")
        );
    }
}
