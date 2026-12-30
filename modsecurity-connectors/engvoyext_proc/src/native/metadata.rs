// SPDX-License-Identifier: Apache-2.0
//! Mapping of Envoy's processing attributes and HTTP header views.

use std::net::SocketAddr;

use envoy_types::pb::{
    envoy::{config::core::v3::HeaderMap, service::ext_proc::v3::ProcessingRequest},
    google::protobuf::{value::Kind, Value},
};
use modsecurity_core::{
    headers::{self, Header},
    http_status,
    request::Endpoint,
    resource_limits::{headers_ok, ResourceLimits},
};
use tonic::Status;

use crate::{header_value_bytes, to_core_headers};

const NAMESPACE: &str = "envoy.filters.http.ext_proc";

pub(super) struct Transport<'a> {
    pub(super) protocol: &'a str,
    pub(super) client: Endpoint<'a>,
    pub(super) server: Endpoint<'a>,
}

fn attribute<'a>(message: &'a ProcessingRequest, name: &str) -> Option<&'a Value> {
    message
        .attributes
        .get(NAMESPACE)
        .and_then(|set| set.fields.get(name))
        .or_else(|| {
            message
                .attributes
                .get(name)
                .and_then(|field| field.fields.get("value"))
        })
}

fn required_text<'a>(
    message: &'a ProcessingRequest,
    name: &'static str,
) -> Result<&'a str, Status> {
    match attribute(message, name).and_then(|value| value.kind.as_ref()) {
        Some(Kind::StringValue(value))
            if !value.trim().is_empty()
                && value.len() <= 4096
                && !value.contains(['\0', '\r', '\n']) =>
        {
            Ok(value)
        }
        _ => Err(Status::invalid_argument(format!(
            "missing or invalid Envoy {name} attribute"
        ))),
    }
}

fn port(message: &ProcessingRequest, name: &str) -> Result<i32, Status> {
    let Some(value) = attribute(message, name) else {
        return Ok(0);
    };
    let port = match value.kind.as_ref() {
        Some(Kind::StringValue(text)) => text.parse::<u16>().ok(),
        Some(Kind::NumberValue(value))
            if (0.0..=65535.0).contains(value) && value.fract() == 0.0 =>
        {
            Some(*value as u16)
        }
        _ => None,
    };
    port.map(i32::from)
        .ok_or_else(|| Status::invalid_argument(format!("invalid Envoy {name} attribute")))
}

fn address(value: &str) -> &str {
    // The independently supplied source.port/destination.port is authoritative.
    if value.parse::<SocketAddr>().is_ok() {
        if let Some((host, _)) = value.rsplit_once(':') {
            return host
                .strip_prefix('[')
                .and_then(|host| host.strip_suffix(']'))
                .unwrap_or(host);
        }
    }
    value
}

pub(super) fn transport(message: &ProcessingRequest) -> Result<Transport<'_>, Status> {
    Ok(Transport {
        protocol: required_text(message, "request.protocol")?,
        client: Endpoint {
            address: Some(address(required_text(message, "source.address")?)),
            port: port(message, "source.port")?,
        },
        server: Endpoint {
            address: Some(address(required_text(message, "destination.address")?)),
            port: port(message, "destination.port")?,
        },
    })
}

pub(super) fn ordinary_headers<'a>(
    map: &'a HeaderMap,
    hostname: Option<&'a str>,
) -> Result<Vec<Header<'a>>, Status> {
    let limits = ResourceLimits::new();
    if map.headers.len() > limits.max_header_count {
        return Err(Status::resource_exhausted(
            "Envoy header count exceeds Core limits",
        ));
    }
    let mut headers = to_core_headers(map);
    if !headers_ok(&headers, Some(&limits)) {
        return Err(Status::resource_exhausted(
            "Envoy headers exceed Core limits",
        ));
    }
    headers.retain(|header| !header.name.starts_with(b":"));
    if let Some(hostname) = hostname.filter(|_| headers::find_first(&headers, "Host").is_none()) {
        headers.push(Header {
            name: b"Host",
            value: Some(hostname.as_bytes()),
        });
        if !headers_ok(&headers, Some(&limits)) {
            return Err(Status::resource_exhausted(
                "Envoy headers with Host exceed Core limits",
            ));
        }
    }
    Ok(headers)
}

pub(super) fn ordinary_headers_with_limits<'a>(
    map: &'a HeaderMap,
    hostname: Option<&'a str>,
    limits: &ResourceLimits,
) -> Result<Vec<Header<'a>>, Status> {
    let headers = ordinary_headers(map, hostname)?;
    if !headers_ok(&headers, Some(limits)) {
        return Err(Status::resource_exhausted(
            "Envoy headers exceed configured Runtime limits",
        ));
    }
    Ok(headers)
}

pub(super) fn response_status(map: &HeaderMap) -> Result<i32, Status> {
    let mut fields = map.headers.iter().filter(|header| header.key == ":status");
    let value = fields
        .next()
        .map(header_value_bytes)
        .ok_or_else(|| Status::invalid_argument("missing Envoy :status"))?;
    if fields.next().is_some() {
        return Err(Status::invalid_argument("duplicate Envoy :status"));
    }
    std::str::from_utf8(value)
        .ok()
        .and_then(|value| value.parse::<i32>().ok())
        .filter(|status| http_status::is_valid(*status) && *status >= 200)
        .ok_or_else(|| Status::invalid_argument("invalid final Envoy :status"))
}
