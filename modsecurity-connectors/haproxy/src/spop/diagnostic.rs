// SPDX-License-Identifier: Apache-2.0
//! Bounded request-only SPOP 2.0 diagnostic session.

use super::{decode, encode, push_varint, read_varint, Frame, FIN, MAX_FRAME_LEN, MIN_FRAME_LEN};
use std::collections::BTreeSet;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

const MIN_NEGOTIATED_FRAME: usize = 256;
const IO_TIMEOUT: Duration = Duration::from_secs(2);
const SESSION_TIMEOUT: Duration = Duration::from_secs(30);

/// An HTTP header from the complete SPOP request sample.
pub struct DiagnosticHeader<'a> {
    pub name: &'a str,
    pub value: &'a [u8],
}

/// The checked fields of a request-only SPOP notification.
pub struct DiagnosticRequest<'a> {
    pub method: &'a str,
    pub uri: &'a str,
    pub http_version: &'a str,
    pub headers: Vec<DiagnosticHeader<'a>>,
    pub client: SocketAddr,
    pub server: SocketAddr,
    pub request_id: Option<&'a str>,
    pub host: Option<&'a str>,
    pub body: &'a [u8],
}

/// Decision from the diagnostic request evaluator.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiagnosticDecision {
    Allow,
    Deny {
        status: u16,
        phase: u8,
        rule_id: u32,
    },
}

/// Runs one loopback-only connection until EOF or DISCONNECT.
/// A bad frame or evaluator error terminates the connection. The socket
/// owner must drop it on return, including after a partial read or write.
///
/// # Errors
/// Returns an error on I/O failure, a deadline, unsupported wire data, or
/// a callback failure.
pub fn serve_connection(
    stream: &mut TcpStream,
    mut decide: impl FnMut(DiagnosticRequest<'_>) -> io::Result<DiagnosticDecision>,
) -> io::Result<()> {
    if !stream.peer_addr()?.ip().is_loopback() || !stream.local_addr()?.ip().is_loopback() {
        return Err(invalid("SPOP diagnostics require loopback endpoints"));
    }
    let expires = Instant::now() + SESSION_TIMEOUT;
    let Some(wire) = receive(stream, MAX_FRAME_LEN, expires)? else {
        return Ok(());
    };
    let frame = parse_frame(&wire)?;
    if frame.kind != 1 || frame.flags != FIN || (frame.stream_id, frame.frame_id) != (0, 0) {
        return Err(invalid("expected SPOP HELLO"));
    }
    let (limit, healthcheck) = parse_hello(frame.payload)?;
    let mut hello = Vec::new();
    push_key(&mut hello, b"version");
    push_typed_string(&mut hello, b"2.0");
    push_key(&mut hello, b"max-frame-size");
    push_typed_uint(&mut hello, limit as u32);
    push_key(&mut hello, b"capabilities");
    push_typed_string(&mut hello, b"");
    send(stream, 101, 0, 0, &hello, limit, expires)?;
    if healthcheck {
        return Ok(());
    }

    while let Some(wire) = receive(stream, limit, expires)? {
        let frame = parse_frame(&wire)?;
        match (frame.kind, frame.flags, frame.stream_id, frame.frame_id) {
            (2, FIN, 0, 0) => {
                let mut payload = Vec::new();
                push_key(&mut payload, b"status-code");
                push_typed_uint(&mut payload, 0);
                push_key(&mut payload, b"message");
                push_typed_string(&mut payload, b"");
                return send(stream, 102, 0, 0, &payload, limit, expires);
            }
            (3, FIN, stream_id, frame_id) if stream_id != 0 && frame_id != 0 => {
                let request = parse_notify(frame.payload)?;
                let payload = ack_payload(decide(request)?)?;
                send(stream, 103, stream_id, frame_id, &payload, limit, expires)?;
            }
            _ => return Err(invalid("unsupported SPOP diagnostic frame")),
        }
    }
    Ok(())
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, message)
}

fn remaining(deadline: Instant) -> io::Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|time| !time.is_zero())
        .ok_or_else(|| io::Error::new(ErrorKind::TimedOut, "SPOP diagnostic deadline"))
}

fn read_until(
    stream: &mut TcpStream,
    mut out: &mut [u8],
    deadline: Instant,
    eof_at_start: bool,
) -> io::Result<bool> {
    let mut clean_eof = eof_at_start;
    while !out.is_empty() {
        stream.set_read_timeout(Some(remaining(deadline)?))?;
        match stream.read(out) {
            Ok(0) if clean_eof => return Ok(false),
            Ok(0) => {
                return Err(io::Error::new(
                    ErrorKind::UnexpectedEof,
                    "partial SPOP frame",
                ))
            }
            Ok(count) => {
                clean_eof = false;
                out = &mut out[count..];
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(true)
}

fn receive(stream: &mut TcpStream, limit: usize, expires: Instant) -> io::Result<Option<Vec<u8>>> {
    let deadline = expires.min(Instant::now() + IO_TIMEOUT);
    let mut prefix = [0; 4];
    if !read_until(stream, &mut prefix, deadline, true)? {
        return Ok(None);
    }
    let len = u32::from_be_bytes(prefix) as usize;
    if !(MIN_FRAME_LEN..=limit).contains(&len) {
        return Err(invalid("SPOP diagnostic frame length"));
    }
    let mut wire = vec![0; 4 + len];
    wire[..4].copy_from_slice(&prefix);
    read_until(stream, &mut wire[4..], deadline, false)?;
    Ok(Some(wire))
}

pub(super) fn parse_frame(wire: &[u8]) -> io::Result<Frame<'_>> {
    match decode(wire) {
        Ok(Some((frame, []))) => Ok(frame),
        _ => Err(invalid("invalid SPOP frame")),
    }
}

fn send(
    stream: &mut TcpStream,
    kind: u8,
    stream_id: u64,
    frame_id: u64,
    payload: &[u8],
    limit: usize,
    expires: Instant,
) -> io::Result<()> {
    let frame = Frame {
        kind,
        flags: FIN,
        stream_id,
        frame_id,
        payload,
    };
    let wire = encode(&frame).map_err(|_| invalid("cannot encode SPOP frame"))?;
    if wire.len() - 4 > limit {
        return Err(invalid("reply exceeds negotiated SPOP limit"));
    }
    let deadline = expires.min(Instant::now() + IO_TIMEOUT);
    let mut pending = wire.as_slice();
    while !pending.is_empty() {
        stream.set_write_timeout(Some(remaining(deadline)?))?;
        match stream.write(pending) {
            Ok(0) => return Err(io::Error::new(ErrorKind::WriteZero, "SPOP frame write")),
            Ok(count) => pending = &pending[count..],
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

pub(super) fn parse_hello(mut input: &[u8]) -> io::Result<(usize, bool)> {
    let mut version = false;
    let mut capacity = None;
    let mut capabilities = false;
    let mut healthcheck = false;
    let mut seen = BTreeSet::new();
    while !input.is_empty() {
        let key = take_blob(&mut input)?;
        if !seen.insert(key) {
            return Err(invalid("duplicate SPOP HELLO attribute"));
        }
        let value = take_value(&mut input)?;
        match (key, value) {
            (b"supported-versions", Value::String(value)) => {
                version = value
                    .split(|byte| *byte == b',')
                    .any(|value| value == b"2.0");
            }
            (b"max-frame-size", Value::UInt(value)) => {
                capacity = usize::try_from(value)
                    .ok()
                    .filter(|value| *value >= MIN_NEGOTIATED_FRAME)
                    .map(|value| value.min(MAX_FRAME_LEN));
            }
            (b"capabilities", Value::String(_)) => capabilities = true,
            (b"healthcheck", Value::Bool(value)) => healthcheck = value,
            (b"engine-id", Value::String(_)) => {}
            _ => return Err(invalid("unsupported SPOP HELLO attribute")),
        }
    }
    if !version || !capabilities {
        return Err(invalid("SPOP 2.0 HELLO is required"));
    }
    Ok((
        capacity.ok_or_else(|| invalid("invalid SPOP frame limit"))?,
        healthcheck,
    ))
}

enum Value<'a> {
    Null,
    Bool(bool),
    UInt(u64),
    Ip(IpAddr),
    String(&'a [u8]),
    Binary(&'a [u8]),
}

fn take<'a>(input: &mut &'a [u8], len: usize) -> io::Result<&'a [u8]> {
    let (value, rest) = input
        .split_at_checked(len)
        .ok_or_else(|| invalid("truncated SPOP field"))?;
    *input = rest;
    Ok(value)
}

fn take_number(input: &mut &[u8]) -> io::Result<u64> {
    read_varint(input).ok_or_else(|| invalid("invalid SPOP integer"))
}

fn take_blob<'a>(input: &mut &'a [u8]) -> io::Result<&'a [u8]> {
    let len = usize::try_from(take_number(input)?).map_err(|_| invalid("SPOP field length"))?;
    take(input, len)
}

fn take_value<'a>(input: &mut &'a [u8]) -> io::Result<Value<'a>> {
    match take(input, 1)?[0] {
        0 => Ok(Value::Null),
        1 => Ok(Value::Bool(false)),
        0x11 => Ok(Value::Bool(true)),
        kind @ 2..=5 => {
            let value = take_number(input)?;
            let maximum = match kind {
                2 => i32::MAX as u64,
                3 => u64::from(u32::MAX),
                4 => i64::MAX as u64,
                _ => u64::MAX,
            };
            if value > maximum {
                return Err(invalid("nonrepresentable SPOP integer"));
            }
            Ok(Value::UInt(value))
        }
        6 => Ok(Value::Ip(
            Ipv4Addr::from(
                <[u8; 4]>::try_from(take(input, 4)?).map_err(|_| invalid("invalid SPOP IPv4"))?,
            )
            .into(),
        )),
        7 => Ok(Value::Ip(
            Ipv6Addr::from(
                <[u8; 16]>::try_from(take(input, 16)?).map_err(|_| invalid("invalid SPOP IPv6"))?,
            )
            .into(),
        )),
        8 => Ok(Value::String(take_blob(input)?)),
        9 => Ok(Value::Binary(take_blob(input)?)),
        _ => Err(invalid("unsupported SPOP field type")),
    }
}

fn text(value: &[u8], max: usize) -> io::Result<&str> {
    if value.is_empty()
        || value.len() > max
        || !value.iter().all(|byte| (0x20..=0x7e).contains(byte))
    {
        return Err(invalid("invalid SPOP request text"));
    }
    std::str::from_utf8(value).map_err(|_| invalid("invalid SPOP request text"))
}

fn endpoint(value: Value<'_>) -> io::Result<IpAddr> {
    match value {
        Value::Ip(address) => Ok(address),
        Value::String(value) => text(value, 63)?
            .parse()
            .map_err(|_| invalid("SPOP endpoint address")),
        _ => Err(invalid("SPOP endpoint type")),
    }
}

fn token(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte)
}

fn add_header<'a>(
    headers: &mut Vec<DiagnosticHeader<'a>>,
    name: &'a [u8],
    value: &'a [u8],
) -> io::Result<()> {
    if headers.len() == 128
        || !name.iter().copied().all(token)
        || value.len() > 8192
        || value
            .iter()
            .any(|&byte| (byte < 0x20 && byte != b'\t') || byte == 0x7f)
    {
        return Err(invalid("invalid SPOP header"));
    }
    headers.push(DiagnosticHeader {
        name: text(name, 256)?,
        value,
    });
    Ok(())
}

fn parse_binary_headers(mut input: &[u8]) -> io::Result<Vec<DiagnosticHeader<'_>>> {
    let mut headers = Vec::new();
    loop {
        let name = take_blob(&mut input)?;
        let value = take_blob(&mut input)?;
        if name.is_empty() && value.is_empty() && input.is_empty() {
            return Ok(headers);
        }
        add_header(&mut headers, name, value)?;
    }
}

fn parse_text_headers(mut input: &[u8]) -> io::Result<Vec<DiagnosticHeader<'_>>> {
    let mut headers = Vec::new();
    while !input.is_empty() {
        let newline = input
            .iter()
            .position(|byte| *byte == b'\n')
            .ok_or_else(|| invalid("unterminated SPOP text headers"))?;
        let line = take(&mut input, newline + 1)?;
        let line = &line[..newline];
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.is_empty() && input.is_empty() {
            return Ok(headers);
        }
        let colon = line
            .iter()
            .position(|byte| *byte == b':')
            .ok_or_else(|| invalid("invalid SPOP text header"))?;
        let mut value = &line[colon + 1..];
        while matches!(value.first(), Some(b' ' | b'\t')) {
            value = &value[1..];
        }
        add_header(&mut headers, &line[..colon], value)?;
    }
    Err(invalid("unterminated SPOP text headers"))
}

fn parse_notify(input: &[u8]) -> io::Result<DiagnosticRequest<'_>> {
    parse_sample(input, false)
}

// The canonical sample route shares the checked diagnostic wire decoder.
// Its unique-ID and complete HTTP/2/3 framing requirements are stricter.
#[cfg(any(feature = "native-engine", test))]
pub(super) fn parse_production_sample(input: &[u8]) -> io::Result<DiagnosticRequest<'_>> {
    parse_sample(input, true)
}

fn parse_sample(mut input: &[u8], production: bool) -> io::Result<DiagnosticRequest<'_>> {
    if take_blob(&mut input)? != b"check-request" {
        return Err(invalid("expected request-only check-request notification"));
    }
    let count = take(&mut input, 1)?[0];
    let mut seen = BTreeSet::new();
    let (mut client, mut server, mut client_port, mut server_port) = (None, None, None, None);
    let (mut method, mut uri, mut version, mut request_id, mut host) =
        (None, None, None, None, None);
    let (mut binary_headers, mut text_headers, mut body_len) = (None, None, None);
    let mut body: &[u8] = &[];
    for _ in 0..count {
        let name = take_blob(&mut input)?;
        if !seen.insert(name) {
            return Err(invalid("duplicate SPOP request argument"));
        }
        let value = take_value(&mut input)?;
        match (name, value) {
            (b"request_id", Value::String(value)) => {
                request_id = Some(text(value, if production { 63 } else { 127 })?);
            }
            (b"client_ip", value) => client = Some(endpoint(value)?),
            (b"server_ip", value) => server = Some(endpoint(value)?),
            (b"client_port", Value::UInt(value)) => client_port = u16::try_from(value).ok(),
            (b"server_port", Value::UInt(value)) => server_port = u16::try_from(value).ok(),
            (b"method", Value::String(value)) if value.iter().copied().all(token) => {
                method = Some(text(value, 31)?);
            }
            (b"path", Value::String(value)) if value.starts_with(b"/") => {
                text(value, if production { 4095 } else { 4096 })?;
            }
            (b"uri", Value::String(value)) => {
                uri = Some(text(value, if production { 4095 } else { 4096 })?);
            }
            (b"http_version", Value::String(value @ (b"1.0" | b"1.1" | b"2.0" | b"3.0"))) => {
                version = Some(text(value, 3)?);
            }
            (b"host", Value::String(value)) => host = Some(text(value, 255)?),
            (b"host", Value::Null) => {}
            (b"headers_bin", Value::Binary(value)) => {
                binary_headers = Some(parse_binary_headers(value)?)
            }
            (b"headers", Value::String(value)) => text_headers = Some(parse_text_headers(value)?),
            (b"body", Value::Binary(value)) => body = value,
            (b"body", Value::Null) => {}
            (b"body_len", Value::UInt(value)) => body_len = usize::try_from(value).ok(),
            (b"http_version", _) => return Err(invalid("unsupported SPOP HTTP version")),
            (b"path" | b"uri", _) => return Err(invalid("invalid SPOP request target")),
            _ => return Err(invalid("unsupported SPOP diagnostic request argument")),
        }
    }
    if !input.is_empty()
        || body_len != Some(body.len())
        || (production
            && (request_id.is_none()
                || !seen.contains(b"body".as_slice())
                || !matches!(version, Some("1.0" | "1.1" | "2.0"))))
    {
        return Err(invalid("incomplete SPOP request sample"));
    }
    let (headers, text_headers) = match (binary_headers, text_headers) {
        (Some(headers), text_headers) => (headers, text_headers),
        (None, Some(headers)) if production => (headers, None),
        _ => return Err(invalid("missing binary SPOP headers")),
    };
    let mut length = None;
    for header in &headers {
        if header.name.eq_ignore_ascii_case("transfer-encoding") {
            return Err(invalid(
                "SPOP request profile requires a complete fixed-length body",
            ));
        }
        if header.name.eq_ignore_ascii_case("content-length") {
            if length.is_some() {
                return Err(invalid("duplicate SPOP content length"));
            }
            if production && !header.value.iter().all(u8::is_ascii_digit) {
                return Err(invalid("invalid SPOP content length"));
            }
            length = Some(
                text(header.value, 20)?
                    .parse::<usize>()
                    .map_err(|_| invalid("invalid SPOP content length"))?,
            );
        }
    }
    if length.unwrap_or_default() != body.len()
        || (production && length.is_none() && !matches!(version, Some("1.0" | "1.1")))
    {
        return Err(invalid("incomplete SPOP body"));
    }
    if let Some(text_headers) = text_headers {
        if headers.len() != text_headers.len()
            || !headers.iter().zip(text_headers).all(|(bin, text)| {
                bin.name.eq_ignore_ascii_case(text.name) && bin.value == text.value
            })
        {
            return Err(invalid("contradictory SPOP header samples"));
        }
    }
    match (
        method,
        uri,
        version,
        client,
        client_port,
        server,
        server_port,
    ) {
        (
            Some(method),
            Some(uri),
            Some(http_version),
            Some(client),
            Some(client_port),
            Some(server),
            Some(server_port),
        ) => Ok(DiagnosticRequest {
            method,
            uri: origin_target(uri, host)?,
            http_version,
            headers,
            client: SocketAddr::new(client, client_port),
            server: SocketAddr::new(server, server_port),
            request_id,
            host,
            body,
        }),
        _ => Err(invalid("missing SPOP diagnostic request metadata")),
    }
}

fn origin_target<'a>(target: &'a str, host: Option<&str>) -> io::Result<&'a str> {
    if target.starts_with('/') {
        return Ok(target);
    }
    // HTX can expose an absolute URI for H2/H3. Match its authority to
    // the same host's normalized header sample, then retain the raw path
    // and query for the engine.
    let absolute = target
        .strip_prefix("https://")
        .or_else(|| target.strip_prefix("http://"))
        .ok_or_else(|| invalid("invalid SPOP request target scheme"))?;
    let offset = absolute
        .find('/')
        .ok_or_else(|| invalid("missing SPOP origin request path"))?;
    let (authority, path) = absolute.split_at(offset);
    if authority.contains(['@', '?', '#'])
        || !host.is_some_and(|host| authority.eq_ignore_ascii_case(host))
    {
        return Err(invalid("inconsistent SPOP request authority"));
    }
    Ok(path)
}

pub(super) fn push_key(out: &mut Vec<u8>, value: &[u8]) {
    push_varint(out, value.len() as u64);
    out.extend_from_slice(value);
}

pub(super) fn push_typed_string(out: &mut Vec<u8>, value: &[u8]) {
    out.push(8);
    push_key(out, value);
}

pub(super) fn push_typed_uint(out: &mut Vec<u8>, value: u32) {
    out.push(3);
    push_varint(out, u64::from(value));
}

pub(super) fn push_set_txn(out: &mut Vec<u8>, key: &[u8]) {
    out.extend_from_slice(&[1, 3, 2]);
    push_key(out, key);
}

fn ack_payload(decision: DiagnosticDecision) -> io::Result<Vec<u8>> {
    let (blocked, action, status, phase, rule_id): (bool, &[u8], u32, u32, u32) = match decision {
        DiagnosticDecision::Allow => (false, b"pass", 0, 0, 0),
        DiagnosticDecision::Deny {
            status,
            phase: phase @ (1 | 2),
            rule_id,
        } if (400..=599).contains(&status) => {
            (true, b"deny", u32::from(status), u32::from(phase), rule_id)
        }
        _ => return Err(invalid("invalid request-only diagnostic decision")),
    };
    let mut out = Vec::new();
    push_set_txn(&mut out, b"blocked");
    out.push(if blocked { 0x11 } else { 1 });
    push_set_txn(&mut out, b"action");
    push_typed_string(&mut out, action);
    for (name, value) in [
        (b"status".as_slice(), status),
        (b"phase", phase),
        (b"rule_id", rule_id),
    ] {
        push_set_txn(&mut out, name);
        push_typed_uint(&mut out, value);
    }
    for name in [b"redirect_url".as_slice(), b"error"] {
        push_set_txn(&mut out, name);
        push_typed_string(&mut out, b"");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(
        id: &str,
        uri: &str,
        version: &str,
        length: Option<&str>,
        body: bool,
        text_headers: bool,
    ) -> Vec<u8> {
        let mut out = Vec::new();
        push_key(&mut out, b"check-request");
        out.push(11 + u8::from(body));
        for (key, value) in [
            ("request_id", id),
            ("method", "GET"),
            ("uri", uri),
            ("http_version", version),
            ("host", "sample.test"),
            ("client_ip", "192.0.2.1"),
            ("server_ip", "192.0.2.2"),
        ] {
            push_key(&mut out, key.as_bytes());
            push_typed_string(&mut out, value.as_bytes());
        }
        for (key, value) in [("client_port", 54321), ("server_port", 80), ("body_len", 0)] {
            push_key(&mut out, key.as_bytes());
            push_typed_uint(&mut out, value);
        }
        if text_headers {
            push_key(&mut out, b"headers");
            let mut headers = String::from("Host: sample.test\r\n");
            if let Some(length) = length {
                headers.push_str(&format!("Content-Length: {length}\r\n"));
            }
            headers.push_str("\r\n");
            push_typed_string(&mut out, headers.as_bytes());
        } else {
            push_key(&mut out, b"headers_bin");
            out.push(9);
            let mut headers = Vec::new();
            push_key(&mut headers, b"Host");
            push_key(&mut headers, b"sample.test");
            if let Some(length) = length {
                push_key(&mut headers, b"Content-Length");
                push_key(&mut headers, length.as_bytes());
            }
            push_key(&mut headers, b"");
            push_key(&mut headers, b"");
            push_key(&mut out, &headers);
        }
        if body {
            push_key(&mut out, b"body");
            out.push(9);
            push_key(&mut out, b"");
        }
        out
    }

    #[test]
    fn production_sample_bounds_and_eom_do_not_upgrade_a_prefix_to_native_input() {
        for (version, length, text) in [
            ("1.1", None, false),
            ("2.0", Some("0"), false),
            ("1.0", Some("0"), true),
        ] {
            assert!(
                parse_production_sample(&sample("id", "/", version, length, true, text)).is_ok()
            );
        }
        for (version, length, body) in [
            ("2.0", None, true),
            ("3.0", Some("0"), true),
            ("1.1", Some("+0"), true),
            ("1.1", Some("0"), false),
            ("1.1", Some("1"), true),
        ] {
            assert!(
                parse_production_sample(&sample("id", "/", version, length, body, false)).is_err()
            );
        }
        assert!(parse_production_sample(&sample(
            &"x".repeat(63),
            &format!("/{}", "x".repeat(4094)),
            "1.1",
            None,
            true,
            false
        ))
        .is_ok());
        assert!(
            parse_production_sample(&sample(&"x".repeat(64), "/", "1.1", None, true, false))
                .is_err()
        );
        assert!(parse_production_sample(&sample(
            "id",
            &format!("/{}", "x".repeat(4095)),
            "1.1",
            None,
            true,
            false
        ))
        .is_err());
        // Keep the diagnostic's established binary-header-only route distinct.
        assert!(parse_notify(&sample("id", "/", "1.1", None, true, true)).is_err());
    }

    #[test]
    fn maps_ha_proxy_absolute_target_only_for_the_sampled_host() {
        assert_eq!(
            origin_target("https://proxy.test/probe?q=1", Some("PROXY.TEST")).unwrap(),
            "/probe?q=1"
        );
        assert_eq!(origin_target("/probe?q=1", None).unwrap(), "/probe?q=1");
        assert!(origin_target("https://proxy.test/probe", Some("different.test")).is_err());
    }
}
