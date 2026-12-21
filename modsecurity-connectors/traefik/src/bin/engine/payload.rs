// SPDX-License-Identifier: Apache-2.0
//! Bounded MSE1 command and RESULT payloads for the native Traefik adapter.

use std::{fmt, str};

use modsecurity_core::headers::Header;

const MAX_PAYLOAD: usize = 65_536;
const MAX_HEADERS: u16 = 128;
const MAX_HEADER_NAME: usize = 256;
const MAX_HEADER_VALUE: usize = 8192;
const MAX_METHOD: usize = 32;
const MAX_URI: usize = 4096;
const MAX_HTTP_VERSION: usize = 32;
const MAX_HOSTNAME: usize = 255;
const MAX_ADDRESS: usize = 255;
const MAX_HOST_REQUEST_ID: usize = 256;
const MAX_TRANSACTION_ID: usize = 256;
const MAX_RULE_ID: usize = 256;
const MAX_REDIRECT: usize = 2048;
const RESULT_PREFIX: usize = 14;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PayloadError {
    BadPayload,
    InvalidUtf8,
    InvalidResultText,
}

impl fmt::Display for PayloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::BadPayload => "invalid MSE1 command payload",
            Self::InvalidUtf8 => "MSE1 request metadata is not UTF-8",
            Self::InvalidResultText => "invalid MSE1 result text",
        })
    }
}

impl std::error::Error for PayloadError {}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Begin<'a> {
    pub(crate) method: &'a str,
    pub(crate) uri: &'a str,
    pub(crate) http_version: &'a str,
    pub(crate) hostname: &'a str,
    pub(crate) client_address: &'a str,
    pub(crate) client_port: u16,
    pub(crate) server_address: &'a str,
    pub(crate) server_port: u16,
    pub(crate) host_request_id: &'a str,
    pub(crate) headers: Vec<Header<'a>>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ResponseHeaders<'a> {
    pub(crate) status: u16,
    pub(crate) http_version: &'a str,
    pub(crate) headers: Vec<Header<'a>>,
}

struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    fn new(payload: &'a [u8]) -> Result<Self, PayloadError> {
        if payload.len() > MAX_PAYLOAD {
            return Err(PayloadError::BadPayload);
        }
        Ok(Self { rest: payload })
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], PayloadError> {
        let (bytes, rest) = self
            .rest
            .split_at_checked(length)
            .ok_or(PayloadError::BadPayload)?;
        self.rest = rest;
        Ok(bytes)
    }

    fn u16(&mut self) -> Result<u16, PayloadError> {
        let bytes = self.take(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn bytes(&mut self, max: usize, required: bool) -> Result<&'a [u8], PayloadError> {
        let length = usize::from(self.u16()?);
        if length > max || (required && length == 0) {
            return Err(PayloadError::BadPayload);
        }
        let bytes = self.take(length)?;
        if bytes.contains(&0) {
            return Err(PayloadError::BadPayload);
        }
        Ok(bytes)
    }

    fn text(&mut self, max: usize, required: bool) -> Result<&'a str, PayloadError> {
        str::from_utf8(self.bytes(max, required)?).map_err(|_| PayloadError::InvalidUtf8)
    }

    fn headers(&mut self) -> Result<Vec<Header<'a>>, PayloadError> {
        let count = self.u16()?;
        if count > MAX_HEADERS {
            return Err(PayloadError::BadPayload);
        }
        let mut headers = Vec::with_capacity(usize::from(count));
        for _ in 0..count {
            let name = self.bytes(MAX_HEADER_NAME, true)?;
            let value = self.bytes(MAX_HEADER_VALUE, false)?;
            if !name.iter().copied().all(is_header_name_byte)
                || value
                    .iter()
                    .any(|&byte| (byte < b' ' && byte != b'\t') || byte == 0x7f)
            {
                return Err(PayloadError::BadPayload);
            }
            headers.push(Header {
                name,
                value: Some(value),
            });
        }
        Ok(headers)
    }

    fn finish(self) -> Result<(), PayloadError> {
        self.rest
            .is_empty()
            .then_some(())
            .ok_or(PayloadError::BadPayload)
    }
}

fn is_header_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_\x60|~".contains(&byte)
}

pub(crate) fn parse_begin(payload: &[u8]) -> Result<Begin<'_>, PayloadError> {
    let mut reader = Reader::new(payload)?;
    let begin = Begin {
        method: reader.text(MAX_METHOD, true)?,
        uri: reader.text(MAX_URI, true)?,
        http_version: reader.text(MAX_HTTP_VERSION, true)?,
        hostname: reader.text(MAX_HOSTNAME, false)?,
        client_address: reader.text(MAX_ADDRESS, false)?,
        client_port: reader.u16()?,
        server_address: reader.text(MAX_ADDRESS, false)?,
        server_port: reader.u16()?,
        host_request_id: reader.text(MAX_HOST_REQUEST_ID, false)?,
        headers: reader.headers()?,
    };
    reader.finish()?;
    Ok(begin)
}

pub(crate) fn parse_response_headers(payload: &[u8]) -> Result<ResponseHeaders<'_>, PayloadError> {
    let mut reader = Reader::new(payload)?;
    let status = reader.u16()?;
    if !(100..=999).contains(&status) {
        return Err(PayloadError::BadPayload);
    }
    let response = ResponseHeaders {
        status,
        http_version: reader.text(MAX_HTTP_VERSION, true)?,
        headers: reader.headers()?,
    };
    reader.finish()?;
    Ok(response)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum ResultCode {
    Ok = 0,
    Protocol = 1,
    State = 2,
    Runtime = 3,
    Limit = 4,
    Internal = 5,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ResultFlags {
    pub(crate) disruptive: bool,
    pub(crate) late: bool,
    pub(crate) request_eos: bool,
    pub(crate) response_headers: bool,
    pub(crate) response_eos: bool,
    pub(crate) finished: bool,
    pub(crate) destroyed: bool,
}

impl ResultFlags {
    fn bits(self) -> u16 {
        let mut bits = 0;
        for (shift, set) in [
            self.disruptive,
            self.late,
            self.request_eos,
            self.response_headers,
            self.response_eos,
            self.finished,
            self.destroyed,
        ]
        .into_iter()
        .enumerate()
        {
            bits |= u16::from(set) << shift;
        }
        bits
    }
}

pub(crate) struct ResultPayload<'a> {
    pub(crate) command: u8,
    pub(crate) code: ResultCode,
    pub(crate) action: u8,
    pub(crate) phase: u8,
    pub(crate) status: i32,
    pub(crate) flags: ResultFlags,
    pub(crate) transaction_id: Option<&'a str>,
    pub(crate) rule_id: Option<&'a str>,
    pub(crate) redirect_url: Option<&'a str>,
}

fn bounded_id(value: Option<&str>, max: usize) -> Result<&str, PayloadError> {
    let value = value.unwrap_or_default();
    if value.contains('\0') {
        return Err(PayloadError::InvalidResultText);
    }
    let mut end = value.len().min(max);
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    Ok(&value[..end])
}

fn checked_redirect(value: Option<&str>) -> Result<&str, PayloadError> {
    let value = value.unwrap_or_default();
    if value.len() > MAX_REDIRECT || value.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(PayloadError::InvalidResultText);
    }
    Ok(value)
}

pub(crate) fn encode_result(result: ResultPayload<'_>) -> Result<Vec<u8>, PayloadError> {
    let transaction_id = bounded_id(result.transaction_id, MAX_TRANSACTION_ID)?;
    let rule_id = bounded_id(result.rule_id, MAX_RULE_ID)?;
    // Truncating a redirect can change its destination. Refuse it instead.
    let redirect = checked_redirect(result.redirect_url)?;
    let strings = [transaction_id, rule_id, redirect];
    let capacity = RESULT_PREFIX + strings.iter().map(|value| value.len()).sum::<usize>();
    let mut payload = Vec::with_capacity(capacity);
    payload.extend_from_slice(&[
        result.command,
        result.code as u8,
        result.action,
        result.phase,
    ]);
    payload.extend_from_slice(
        &u16::try_from(result.status)
            .unwrap_or_default()
            .to_be_bytes(),
    );
    payload.extend_from_slice(&result.flags.bits().to_be_bytes());
    for value in strings {
        let length = u16::try_from(value.len()).map_err(|_| PayloadError::InvalidResultText)?;
        payload.extend_from_slice(&length.to_be_bytes());
    }
    for value in strings {
        payload.extend_from_slice(value.as_bytes());
    }
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn begin_keeps_header_bytes_and_ports_in_wire_order() {
        let bytes = b"\0\x03GET\0\x02/x\0\x08HTTP/1.1\0\0\0\0\x12\x34\0\0\0\x50\0\x03abc\0\x01\0\x04X-ID\0\x03a\t\xff";
        let begin = parse_begin(bytes).unwrap();
        assert_eq!(
            (begin.method, begin.uri, begin.http_version),
            ("GET", "/x", "HTTP/1.1")
        );
        assert_eq!(
            (begin.hostname, begin.client_address, begin.server_address),
            ("", "", "")
        );
        assert_eq!(
            (begin.client_port, begin.server_port, begin.host_request_id),
            (0x1234, 80, "abc")
        );
        assert_eq!(
            begin.headers,
            [Header {
                name: b"X-ID",
                value: Some(b"a\t\xff")
            }]
        );
    }

    #[test]
    fn response_status_and_exact_consumption_match_the_legacy_codec() {
        let bytes = b"\x03\xe7\0\x08HTTP/1.1\0\0";
        let response = parse_response_headers(bytes).unwrap();
        assert_eq!((response.status, response.http_version), (999, "HTTP/1.1"));
        assert!(response.headers.is_empty());
        assert_eq!(
            parse_response_headers(&bytes[..bytes.len() - 1]),
            Err(PayloadError::BadPayload)
        );
        assert_eq!(
            parse_response_headers(&[bytes.as_slice(), b"x"].concat()),
            Err(PayloadError::BadPayload)
        );
    }

    #[test]
    fn result_matches_fixed_header_and_following_text_bytes() {
        let result = encode_result(ResultPayload {
            command: 4,
            code: ResultCode::Ok,
            action: 3,
            phase: 4,
            status: 302,
            flags: ResultFlags {
                disruptive: true,
                request_eos: true,
                response_headers: true,
                ..ResultFlags::default()
            },
            transaction_id: Some("abc"),
            rule_id: Some("42"),
            redirect_url: Some("/next"),
        })
        .unwrap();
        assert_eq!(
            result,
            b"\x04\x00\x03\x04\x01\x2e\x00\x0d\0\x03\0\x02\0\x05abc42/next"
        );
    }
}
