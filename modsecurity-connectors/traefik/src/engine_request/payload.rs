// SPDX-License-Identifier: Apache-2.0
//! Exact bounded metadata encoding and MSE1 RESULT envelope validation.

use super::{ClientError, Header, RemoteError, RequestDecision, RequestHead};
use crate::engine_wire::Frame;
use std::{net::IpAddr, str};
use zeroize::Zeroizing;

const MAX_PAYLOAD: usize = 65536;

pub(super) fn encode_begin(head: &RequestHead<'_>) -> Result<Zeroizing<Vec<u8>>, ClientError> {
    let server_hostname = !head.server_address.is_empty()
        && head
            .server_address
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_'));
    if head.headers.len() > 128
        || head.client_address.parse::<IpAddr>().is_err()
        || (!server_hostname && head.server_address.parse::<IpAddr>().is_err())
    {
        return Err(ClientError::InvalidInput);
    }
    let mut out = Zeroizing::new(Vec::new());
    for (value, max, required) in [
        (head.method, 32, true),
        (head.uri, 4096, true),
        (head.http_version, 32, true),
        (head.hostname, 255, false),
        (head.client_address, 255, false),
    ] {
        field(&mut out, value.as_bytes(), max, required)?;
    }
    out.extend_from_slice(&head.client_port.to_be_bytes());
    field(&mut out, head.server_address.as_bytes(), 255, false)?;
    out.extend_from_slice(&head.server_port.to_be_bytes());
    field(&mut out, head.host_request_id.as_bytes(), 256, false)?;
    encode_headers(&mut out, head.headers)?;
    Ok(out)
}

pub(crate) fn encode_headers(out: &mut Vec<u8>, headers: &[Header<'_>]) -> Result<(), ClientError> {
    if headers.len() > 128 || out.len() + 2 > MAX_PAYLOAD {
        return Err(ClientError::InvalidInput);
    }
    out.extend_from_slice(&(headers.len() as u16).to_be_bytes());
    for header in headers {
        if !header.name.iter().copied().all(is_header_name_byte)
            || header
                .value
                .iter()
                .any(|&byte| (byte < b' ' && byte != b'\t') || byte == 0x7f)
        {
            return Err(ClientError::InvalidInput);
        }
        field(out, header.name, 256, true)?;
        field(out, header.value, 8192, false)?;
    }
    Ok(())
}

pub(crate) fn field(
    out: &mut Vec<u8>,
    value: &[u8],
    max: usize,
    required: bool,
) -> Result<(), ClientError> {
    if value.len() > max
        || (required && value.is_empty())
        || value.contains(&0)
        || out.len() + 2 + value.len() > MAX_PAYLOAD
    {
        return Err(ClientError::InvalidInput);
    }
    out.extend_from_slice(&(value.len() as u16).to_be_bytes());
    out.extend_from_slice(value);
    Ok(())
}
fn is_header_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte)
}

pub(crate) struct ResultEnvelope<'a> {
    pub(crate) transaction_id: &'a str,
    pub(crate) redirect: &'a str,
    pub(crate) action: u8,
    pub(crate) phase: u8,
    pub(crate) status: u16,
    pub(crate) flags: u16,
}

pub(crate) fn decode_result(frame: &Frame, command: u8) -> Result<ResultEnvelope<'_>, ClientError> {
    let data = &frame.payload;
    if frame.opcode != 128 || data.len() < 14 || data[0] != command {
        return Err(ClientError::Protocol);
    }
    let flags = u16::from_be_bytes([data[6], data[7]]);
    if flags & !0x7f != 0 {
        return Err(ClientError::Protocol);
    }
    let [id, _rule_id, redirect] = strings(data)?;
    // Error results can legitimately omit ID and successful phase metadata.
    match data[1] {
        0 => (),
        1 => return Err(ClientError::Remote(RemoteError::Protocol)),
        2 => return Err(ClientError::Remote(RemoteError::State)),
        3 => return Err(ClientError::Remote(RemoteError::Runtime)),
        4 => return Err(ClientError::Remote(RemoteError::Limit)),
        5 => return Err(ClientError::Remote(RemoteError::Internal)),
        _ => return Err(ClientError::Protocol),
    }
    Ok(ResultEnvelope {
        transaction_id: id,
        redirect,
        action: data[2],
        phase: data[3],
        status: u16::from_be_bytes([data[4], data[5]]),
        flags,
    })
}

pub(super) struct ParsedResult<'a> {
    pub(super) transaction_id: &'a str,
    pub(super) decision: RequestDecision,
    pub(super) no_body_begin: bool,
    pub(super) phase: u8,
}

pub(super) fn parse_result(frame: &Frame, command: u8) -> Result<ParsedResult<'_>, ClientError> {
    let result = decode_result(frame, command)?;
    let connection_eos = command == 3 && result.phase == 0 && result.action == 0;
    if result.transaction_id.is_empty()
        || (command == 1 && result.phase > 3)
        || (command != 1 && result.phase != 3 && !connection_eos)
    {
        return Err(ClientError::Protocol);
    }
    let eos = if command == 3 { 4 } else { 0 };
    let decision = match result.action {
        0 | 1 if result.flags == eos && result.status == 0 && result.redirect.is_empty() => {
            if result.action == 0 {
                RequestDecision::Allow
            } else {
                RequestDecision::LogOnly
            }
        }
        2 if command != 2
            && result.flags == eos | 1
            && (400..=599).contains(&result.status)
            && result.redirect.is_empty() =>
        {
            RequestDecision::Deny {
                status: result.status,
            }
        }
        3 if command != 2 && result.flags == eos | 1 && (300..=399).contains(&result.status) => {
            RequestDecision::Redirect {
                status: result.status,
                location: Zeroizing::new(result.redirect.to_owned()),
            }
        }
        _ => return Err(ClientError::Protocol),
    };
    Ok(ParsedResult {
        transaction_id: result.transaction_id,
        decision,
        no_body_begin: command == 1 && result.phase == 3,
        phase: result.phase,
    })
}

fn strings(data: &[u8]) -> Result<[&str; 3], ClientError> {
    let mut rest = &data[14..];
    let mut result = [""; 3];
    for (index, max) in [256, 256, 2048].into_iter().enumerate() {
        let offset = 8 + 2 * index;
        let length = usize::from(u16::from_be_bytes([data[offset], data[offset + 1]]));
        if length > max {
            return Err(ClientError::Protocol);
        }
        let (text, tail) = rest.split_at_checked(length).ok_or(ClientError::Protocol)?;
        if text.contains(&0) {
            return Err(ClientError::Protocol);
        }
        result[index] = str::from_utf8(text).map_err(|_| ClientError::Protocol)?;
        rest = tail;
    }
    if !rest.is_empty()
        || result[2]
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return Err(ClientError::Protocol);
    }
    Ok(result)
}
