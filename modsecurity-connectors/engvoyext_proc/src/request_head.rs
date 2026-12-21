// SPDX-License-Identifier: Apache-2.0
//! Translation of Envoy's request pseudo-headers and Host field.

use envoy_types::pb::envoy::config::core::v3::HeaderMap;

use crate::header_value_bytes;

const MAX_METADATA_BYTES: usize = 4096;

/// Header-derived request metadata. Transport attributes such as peer
/// endpoints are supplied separately by Envoy's request attributes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequestHead<'a> {
    /// Method from `:method`.
    pub method: &'a str,
    /// Original path and query carried by `:path`.
    pub target: &'a str,
    /// Authority from `:authority` or `Host`.
    pub hostname: &'a str,
    /// Scheme from `:scheme`, if present.
    pub scheme: Option<&'a str>,
}

/// Extracts header-derived metadata for a request entering the native engine.
/// Metadata uses `raw_value` when available. The URI is borrowed verbatim.
///
/// # Errors
/// Returns an error for missing required metadata, invalid text, repeated or
/// unsupported pseudo-headers, or disagreeing authority fields.
pub fn decode(headers: &HeaderMap) -> Result<RequestHead<'_>, &'static str> {
    let mut method = None;
    let mut target = None;
    let mut scheme = None;
    let mut authority = None;
    let mut host = None;
    for header in &headers.headers {
        let (slot, duplicate) = match header.key.as_str() {
            ":method" => (&mut method, "duplicate Envoy :method"),
            ":path" => (&mut target, "duplicate Envoy :path"),
            ":scheme" => (&mut scheme, "duplicate Envoy :scheme"),
            ":authority" => (&mut authority, "duplicate Envoy :authority"),
            name if name.eq_ignore_ascii_case("host") => (&mut host, "duplicate Envoy Host"),
            name if name.starts_with(':') => return Err("unsupported Envoy request pseudo-header"),
            _ => continue,
        };
        if slot.is_some() {
            return Err(duplicate);
        }
        *slot = Some(metadata_text(header_value_bytes(header))?);
    }
    if let (Some(authority), Some(host)) = (authority, host) {
        if !authority.eq_ignore_ascii_case(host) {
            return Err("Envoy :authority and Host disagree");
        }
    }
    Ok(RequestHead {
        method: required(method, "missing Envoy :method")?,
        target: required(target, "missing Envoy :path")?,
        hostname: required(authority.or(host), "missing Envoy :authority or Host")?,
        scheme,
    })
}

fn metadata_text(bytes: &[u8]) -> Result<&str, &'static str> {
    if bytes.len() > MAX_METADATA_BYTES
        || bytes.iter().any(|byte| matches!(byte, 0 | b'\r' | b'\n'))
    {
        return Err("invalid Envoy request metadata");
    }
    std::str::from_utf8(bytes).map_err(|_| "non-UTF-8 Envoy request metadata")
}

fn required<'a>(value: Option<&'a str>, error: &'static str) -> Result<&'a str, &'static str> {
    value.filter(|text| !text.trim().is_empty()).ok_or(error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use envoy_types::pb::envoy::config::core::v3::HeaderValue;

    fn headers(values: &[(&str, &[u8])]) -> HeaderMap {
        let mut map = HeaderMap::default();
        for &(name, value) in values {
            let mut field = HeaderValue::default();
            field.key = name.to_string();
            field.raw_value = value.to_vec();
            map.headers.push(field);
        }
        map
    }

    #[test]
    fn preserves_the_original_target_and_authority() {
        let headers = headers(&[
            (":method", b"GET"),
            (":path", b"/a%2Fb?x=1"),
            (":scheme", b"https"),
            (":authority", b"example.test:8443"),
            ("Host", b"EXAMPLE.TEST:8443"),
        ]);
        assert_eq!(
            decode(&headers).unwrap(),
            RequestHead {
                method: "GET",
                target: "/a%2Fb?x=1",
                hostname: "example.test:8443",
                scheme: Some("https"),
            }
        );
    }

    #[test]
    fn missing_authority_falls_back_to_host() {
        let headers = headers(&[
            (":method", b"GET"),
            (":path", b"/"),
            ("Host", b"example.test"),
        ]);
        assert_eq!(decode(&headers).unwrap().hostname, "example.test");
    }
}
