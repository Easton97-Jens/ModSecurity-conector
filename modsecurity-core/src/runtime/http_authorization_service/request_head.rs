// SPDX-License-Identifier: Apache-2.0
//! Bounded HTTP authorization request framing from the C service.
//!
//! The transport supplies a bounded buffer. Header grammar is delegated to
//! httparse after checking strict CRLF framing. Request metadata stays borrowed
//! bytes: parsing must not normalize, percent-encode or replace non-UTF-8 data.
//! Body bytes beyond the declared length belong to no subsequent request;
//! authorization connections close after one reply, as in the C service.

use super::error;
use crate::error::{Error, ErrorCode};
use crate::headers::{self, Header, ParsedContentLength};
use crate::limits::{MAX_HEADER_COUNT, MAX_HEADER_VALUE_LENGTH, MAX_TOTAL_HEADER_BYTES};
use crate::request::{Bytes, Endpoint, Request};
use crate::request_mapper_contract::RequestMapperContract;
use crate::runtime::connector_runtime::RuntimeConfig;

/// Extra bounded space for the request line, matching the C service.
pub const REQUEST_LINE_OVERHEAD: usize = 16384;
const HOSTNAME_SIZE: usize = 1024;

/// Immutable parser bounds, validated before allocating a transport buffer.
#[derive(Clone, Copy)]
pub struct Limits {
    capacity: usize,
    header_count: usize,
}
impl Limits {
    /// Use the same limits that the existing Runtime enforces on mapped input.
    ///
    /// # Errors
    /// Zero or above-ceiling limits, including an overflowing buffer size.
    pub fn from_configuration(config: &RuntimeConfig) -> Result<Self, Error> {
        Self::new(config.total_header_limit(), config.header_count_limit())
    }

    /// Build bounds within the connector-neutral ceilings. The wire buffer is
    /// total_header_bytes + REQUEST_LINE_OVERHEAD; mapped header-size checks
    /// remain the Runtime's responsibility, just as in the C implementation.
    ///
    /// # Errors
    /// Invalid limits.
    pub fn new(total_header_bytes: usize, header_count: usize) -> Result<Self, Error> {
        if !(1..=MAX_TOTAL_HEADER_BYTES).contains(&total_header_bytes)
            || !(1..=MAX_HEADER_COUNT).contains(&header_count)
        {
            return Err(error(
                ErrorCode::InvalidConfig,
                "invalid HTTP parser limits",
            ));
        }
        let capacity = total_header_bytes
            .checked_add(REQUEST_LINE_OVERHEAD)
            .ok_or_else(|| error(ErrorCode::InvalidConfig, "HTTP header capacity overflow"))?;
        Ok(Self {
            capacity,
            header_count,
        })
    }

    /// Maximum receive-buffer length, including any body prefix read with it.
    #[must_use]
    pub const fn capacity(self) -> usize {
        self.capacity
    }
}

/// Complete borrowed request head and the already received body prefix.
/// No Debug implementation: fields may contain private request data.
pub struct RequestHead<'a> {
    method: &'a [u8],
    target: &'a [u8],
    version: &'a [u8],
    headers: Vec<Header<'a>>,
    content_length: usize,
    body_prefix: &'a [u8],
    consumed: usize,
}

/// Selected, unmodified metadata for the connector mapper. Endpoint identity
/// must be obtained separately from the accepted socket, never forwarding fields.
pub struct Metadata<'a> {
    /// Valid ASCII token from the request line.
    pub method: &'a [u8],
    /// First present authoritative URI field, or the request-line target.
    pub uri: &'a [u8],
    /// Complete HTTP/... field from the request line.
    pub http_version: &'a [u8],
    /// Exactly one nonempty Host value, with surrounding OWS removed.
    pub hostname: &'a [u8],
}

impl<'a> RequestHead<'a> {
    /// Map the byte-preserving head through the existing Common mapper. The
    /// caller supplies the real accepted socket endpoints. The body is streamed
    /// separately, starting with [`Self::body_prefix`].
    ///
    /// # Errors
    /// Invalid authoritative metadata or mapper contract/output.
    pub fn map_request<'h>(
        &'h self,
        original_uri_headers: &[&str],
        client: Endpoint<'h>,
        server: Endpoint<'h>,
        contract: &RequestMapperContract,
    ) -> Result<Request<'h>, Error> {
        let metadata = self.metadata(original_uri_headers)?;
        // The request-line parser accepts only ASCII token bytes for method.
        let method = std::str::from_utf8(metadata.method)
            .map_err(|_| invalid("invalid HTTP method encoding"))?;
        let source = Request {
            method: Some(method),
            uri: Some(metadata.uri),
            http_version: Some(metadata.http_version),
            hostname: Some(metadata.hostname),
            client,
            server,
            headers: &self.headers,
            body: Bytes::EMPTY,
        };
        crate::generic_mapper::map_request(Some(&source), Some(contract))
            .map_err(|_| invalid("HTTP request does not satisfy its mapper contract"))
    }

    /// Header views in original order and casing; values have surrounding OWS
    /// removed. Binary obs-text is retained exactly.
    #[must_use]
    pub fn headers(&self) -> &[Header<'a>] {
        &self.headers
    }

    /// Declared entity size, zero when Content-Length is absent.
    #[must_use]
    pub const fn content_length(&self) -> usize {
        self.content_length
    }

    /// Body bytes already received, capped at Content-Length.
    #[must_use]
    pub const fn body_prefix(&self) -> &'a [u8] {
        self.body_prefix
    }

    /// Wire bytes up to and including the terminating CRLFCRLF.
    #[must_use]
    pub const fn consumed(&self) -> usize {
        self.consumed
    }

    /// Select metadata using a fixed adapter-owned list, never a request-selected
    /// profile. All named security fields reject duplicates, even if an earlier
    /// field wins. An invalid present field never falls back to another source.
    ///
    /// # Errors
    /// Duplicate, missing or invalid authoritative metadata. Bounds and syntax
    /// for the final Runtime Request are additionally checked by that Runtime.
    pub fn metadata(&self, original_uri_headers: &[&str]) -> Result<Metadata<'a>, Error> {
        if original_uri_headers.len() > MAX_HEADER_COUNT
            || original_uri_headers
                .iter()
                .any(|name| !super::valid_name(name))
        {
            return Err(error(
                ErrorCode::InvalidConfig,
                "invalid original URI profile",
            ));
        }
        if headers::count_name(&self.headers, "host") > 1
            || original_uri_headers
                .iter()
                .any(|name| headers::count_name(&self.headers, name) > 1)
        {
            return Err(invalid("duplicate security-sensitive header"));
        }
        let hostname = self
            .headers
            .iter()
            .find(|header| headers::name_equals(header, "host"))
            .and_then(|header| header.value)
            .filter(|value| !value.is_empty() && value.len() < HOSTNAME_SIZE)
            .ok_or_else(|| invalid("missing or invalid Host header"))?;
        let mut uri = self.target;
        for name in original_uri_headers {
            if let Some(header) = self
                .headers
                .iter()
                .find(|header| headers::name_equals(header, name))
            {
                uri = header
                    .value
                    .filter(|value| {
                        value.first() == Some(&b'/') && value.len() <= MAX_HEADER_VALUE_LENGTH
                    })
                    .ok_or_else(|| invalid("invalid authoritative request URI"))?;
                break;
            }
        }
        Ok(Metadata {
            method: self.method,
            uri,
            http_version: self.version,
            hostname,
        })
    }
}

/// Parse a bounded receive buffer; None requests more bytes. Only the head is
/// checked for CRLF/control characters, so an arbitrary binary entity is valid.
///
/// # Errors
/// Invalid framing/request/header syntax, unsupported Transfer-Encoding, invalid
/// Content-Length or exhausted parser limits. Messages never include input.
pub fn parse(input: &[u8], limits: Limits) -> Result<Option<RequestHead<'_>>, Error> {
    if input.len() > limits.capacity {
        return Err(invalid("HTTP input exceeds the bounded header buffer"));
    }
    let delimiter = input.windows(4).position(|part| part == b"\r\n\r\n");
    let head_len = delimiter.map_or(input.len(), |offset| offset + 4);
    strict_crlf(&input[..head_len], delimiter.is_some())?;
    let Some(delimiter) = delimiter else {
        if input.len() == limits.capacity {
            return Err(invalid("HTTP headers exceed configured limit"));
        }
        return Ok(None);
    };
    let first_line_end = input[..delimiter]
        .windows(2)
        .position(|part| part == b"\r\n")
        .ok_or_else(|| invalid("missing HTTP request line"))?;
    let (method, target, version) = request_line(&input[..first_line_end])?;
    let mut scratch = vec![httparse::EMPTY_HEADER; limits.header_count];
    let header_input = &input[first_line_end + 2..head_len];
    let (used, parsed) = match httparse::parse_headers(header_input, &mut scratch) {
        Ok(httparse::Status::Complete(parsed)) => parsed,
        _ => return Err(invalid("invalid HTTP header syntax or count")),
    };
    if used != header_input.len() {
        return Err(invalid("invalid HTTP header boundary"));
    }
    let headers: Vec<_> = parsed
        .iter()
        .map(|header| Header {
            name: header.name.as_bytes(),
            value: Some(header.value),
        })
        .collect();
    let mut transfer_encoding = headers
        .iter()
        .filter(|header| headers::name_equals(header, "transfer-encoding"));
    if let Some(header) = transfer_encoding.next() {
        if header
            .value
            .is_none_or(|value| !value.eq_ignore_ascii_case(b"identity"))
            || transfer_encoding.next().is_some()
        {
            return Err(invalid("unsupported transfer-encoding"));
        }
    }
    let content_length = match headers::parse_content_length(&headers) {
        ParsedContentLength::Absent => 0,
        ParsedContentLength::Found(size) => size,
        ParsedContentLength::Invalid => return Err(invalid("invalid content-length header")),
    };
    let prefix_size = content_length.min(input.len() - head_len);
    Ok(Some(RequestHead {
        method,
        target,
        version,
        headers,
        content_length,
        body_prefix: &input[head_len..head_len + prefix_size],
        consumed: head_len,
    }))
}

fn strict_crlf(input: &[u8], complete: bool) -> Result<(), Error> {
    for (index, byte) in input.iter().copied().enumerate() {
        if byte == 0
            || (byte == b'\n' && (index == 0 || input[index - 1] != b'\r'))
            || (byte == b'\r' && input.get(index + 1).map_or(complete, |next| *next != b'\n'))
        {
            return Err(invalid(
                "HTTP head requires strict CRLF framing without NUL",
            ));
        }
    }
    Ok(())
}

type RequestLine<'a> = (&'a [u8], &'a [u8], &'a [u8]);

fn request_line(input: &[u8]) -> Result<RequestLine<'_>, Error> {
    let mut parts = input.splitn(3, |byte| *byte == b' ');
    let method = parts.next().unwrap_or_default();
    let target = parts.next().unwrap_or_default();
    let version = parts.next().unwrap_or_default();
    if method.is_empty()
        || !method
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(byte))
        || target.first() != Some(&b'/')
        || target.iter().any(|byte| *byte <= 32 || *byte == 127)
        || !version.starts_with(b"HTTP/")
        || version.iter().any(|byte| b" \t".contains(byte))
    {
        return Err(invalid("unsupported HTTP request line"));
    }
    Ok((method, target, version))
}

fn invalid(message: &str) -> Error {
    error(ErrorCode::HostApiFailure, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits() -> Limits {
        Limits::new(MAX_TOTAL_HEADER_BYTES, MAX_HEADER_COUNT).unwrap()
    }

    fn complete(input: &[u8]) -> RequestHead<'_> {
        parse(input, limits()).unwrap().unwrap()
    }

    #[test]
    fn incremental_head_and_binary_prefix_are_borrowed_exactly() {
        let input = b"POST /authorize HTTP/1.1\r\nHoSt: \tExample:80 \t\r\nContent-Length: 4\r\nx-raw: \xff\x80\t\r\n\r\n\0\n\xffxignored";
        let consumed = input
            .windows(4)
            .position(|part| part == b"\r\n\r\n")
            .unwrap()
            + 4;
        for size in 0..consumed {
            assert!(parse(&input[..size], limits()).unwrap().is_none(), "{size}");
        }
        let head = complete(input);
        let mapped = head.metadata(&[]).unwrap();
        assert_eq!(mapped.method, b"POST");
        assert_eq!(mapped.uri, b"/authorize");
        assert_eq!(mapped.http_version, b"HTTP/1.1");
        assert_eq!(mapped.hostname, b"Example:80");
        assert_eq!(head.headers()[0].name, b"HoSt");
        assert_eq!(head.headers()[2].value, Some(b"\xff\x80".as_slice()));
        assert_eq!(head.content_length(), 4);
        assert_eq!(head.body_prefix(), b"\0\n\xffx");
        assert_eq!(head.consumed(), consumed);
        assert_eq!(head.body_prefix().as_ptr(), input[consumed..].as_ptr());
    }

    #[test]
    fn preserves_non_utf8_metadata_and_c_version_forms() {
        let head =
            complete(b"GET /\xff HTTP/x\x80\r\nHost: h\xff\r\nx-original-uri: /\x80\r\n\r\n");
        let mapped = head.metadata(&["x-original-uri"]).unwrap();
        assert_eq!(mapped.uri, b"/\x80");
        assert_eq!(mapped.hostname, b"h\xff");
        assert_eq!(mapped.http_version, b"HTTP/x\x80");
        assert_eq!(head.metadata(&[]).unwrap().uri, b"/\xff");
        assert!(parse(b"GET / HTTP/\r\nHost: h\r\n\r\n", limits()).is_ok());
    }

    #[test]
    fn rejects_non_crlf_folded_and_invalid_head_syntax() {
        for input in [
            b"GET / HTTP/1.1\nHost: h\n\n".as_slice(),
            b"GET / HTTP/1.1\rHost: h\r\n\r\n",
            b"GET / HTTP/1.1\r\nHost: h\r\n folded: value\r\n\r\n",
            b"GET / HTTP/1.1\r\nHost : h\r\n\r\n",
            b"GET / HTTP/1.1\r\nHost: h\x7f\r\n\r\n",
            b"GET / HTTP/1.1\r\nHost: h\0x\r\n\r\n",
            b"GET / HTTP/1.1\r\nHost: h\x01\r\n\r\n",
            b"GET / HTTP/1.1\r\n\r\n",
            b"GET  / HTTP/1.1\r\nHost: h\r\n\r\n",
            b"GET /a\t HTTP/1.1\r\nHost: h\r\n\r\n",
            b"GE\xffT / HTTP/1.1\r\nHost: h\r\n\r\n",
            b"GET / HTTP/1.1 extra\r\nHost: h\r\n\r\n",
            b"\r\nGET / HTTP/1.1\r\nHost: h\r\n\r\n",
        ] {
            assert!(parse(input, limits()).is_err());
        }
    }

    #[test]
    fn entity_framing_has_no_duplicate_or_chunked_fallback() {
        for (fields, length, prefix) in [
            ("", 0, b"".as_slice()),
            ("Content-Length: 0\r\n", 0, b""),
            ("Content-Length: \t003 \t\r\n", 3, b"abc"),
            (
                "Transfer-Encoding: Identity\r\nContent-Length: 8\r\n",
                8,
                b"abcdef",
            ),
        ] {
            let input = format!("POST / HTTP/1.1\r\nHost: h\r\n{fields}\r\nabcdef");
            let head = complete(input.as_bytes());
            assert_eq!(head.content_length(), length);
            assert_eq!(head.body_prefix(), prefix);
        }
        for fields in [
            "Content-Length: 3\r\ncOnTeNt-LeNgTh: 3\r\n",
            "Content-Length: -1\r\n",
            "Content-Length: +1\r\n",
            "Content-Length: 1, 1\r\n",
            "Content-Length: 184467440737095516160\r\n",
            "Content-Length: \r\n",
            "Transfer-Encoding: chunked\r\n",
            "Transfer-Encoding: \r\n",
            "Transfer-Encoding: identity, identity\r\n",
            "Transfer-Encoding: identity\r\nTRANSFER-ENCODING: identity\r\n",
        ] {
            let input = format!("POST / HTTP/1.1\r\nHost: h\r\n{fields}\r\nabcdef");
            assert!(parse(input.as_bytes(), limits()).is_err());
        }
    }

    #[test]
    fn original_uri_priority_and_all_sensitive_duplicates_are_checked() {
        let head = complete(
            b"GET /endpoint HTTP/1.1\r\nHost: h\r\nx-first: /first\r\nx-second: /second\r\n\r\n",
        );
        assert_eq!(
            head.metadata(&["X-First", "x-second"]).unwrap().uri,
            b"/first"
        );
        assert_eq!(
            head.metadata(&["x-second", "x-first"]).unwrap().uri,
            b"/second"
        );
        assert_eq!(head.metadata(&["x-absent"]).unwrap().uri, b"/endpoint");
        assert!(head.metadata(&["invalid header"]).is_err());
        for fields in [
            "Host: h\r\nHOST: h\r\n",
            "Host: h\r\nx-first: /ok\r\nx-second: /a\r\nX-Second: /a\r\n",
            "Host: h\r\nx-first: invalid\r\nx-second: /ok\r\n",
            "Host: h\r\nx-first: \r\nx-second: /ok\r\n",
            "x-first: /ok\r\n",
            "Host: \r\nx-first: /ok\r\n",
        ] {
            let input = format!("GET /endpoint HTTP/1.1\r\n{fields}\r\n");
            assert!(complete(input.as_bytes())
                .metadata(&["x-first", "x-second"])
                .is_err());
        }
    }

    #[test]
    fn exact_parser_count_and_receive_bounds() {
        for (bytes, count) in [(0, 1), (1, 0), (usize::MAX, 1), (1, MAX_HEADER_COUNT + 1)] {
            assert!(Limits::new(bytes, count).is_err());
        }
        let tight = Limits::new(1, 1).unwrap();
        assert_eq!(tight.capacity(), REQUEST_LINE_OVERHEAD + 1);
        assert!(parse(b"GET / HTTP/1.1\r\nHost: h\r\n\r\n", tight)
            .unwrap()
            .is_some());
        assert!(parse(b"GET / HTTP/1.1\r\nHost: h\r\nx: a\r\n\r\n", tight).is_err());
        let input = vec![b'x'; tight.capacity() - 1];
        assert!(parse(&input, tight).unwrap().is_none());
        let input = vec![b'x'; tight.capacity()];
        assert!(parse(&input, tight).is_err());
        let input = vec![b'x'; tight.capacity() + 1];
        assert!(parse(&input, tight).is_err());
        for (size, accepted) in [
            (MAX_HEADER_VALUE_LENGTH, true),
            (MAX_HEADER_VALUE_LENGTH + 1, false),
        ] {
            let input = format!(
                "GET / HTTP/1.1\r\nHost: h\r\nx-uri: /{}\r\n\r\n",
                "a".repeat(size - 1)
            );
            assert_eq!(
                complete(input.as_bytes()).metadata(&["x-uri"]).is_ok(),
                accepted
            );
        }
        for (size, accepted) in [(HOSTNAME_SIZE - 1, true), (HOSTNAME_SIZE, false)] {
            let input = format!("GET / HTTP/1.1\r\nHost: {}\r\n\r\n", "h".repeat(size));
            assert_eq!(complete(input.as_bytes()).metadata(&[]).is_ok(), accepted);
        }
    }
}
