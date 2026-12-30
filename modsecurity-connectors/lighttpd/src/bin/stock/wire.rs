// SPDX-License-Identifier: Apache-2.0
//! Bounded HTTP/1.1 heads and incremental entity framing for one exchange.

use modsecurity_core::{
    headers::{self, Header, ParsedContentLength},
    limits::{MAX_HEADER_COUNT, MAX_TOTAL_HEADER_BYTES},
    transaction_contract::{METHOD_SIZE, URI_SIZE},
};

pub(super) const IO_CHUNK: usize = 2048;
const CHUNK_LINE_LIMIT: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Error {
    Incomplete,
    Protocol,
    HeaderLimit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Framing {
    None,
    Length(usize),
    Chunked,
    Close,
}

#[derive(Clone, Copy)]
pub(super) struct Limits {
    pub(super) count: usize,
    pub(super) total: usize,
}

impl Limits {
    pub(super) fn validate(self) -> Result<Self, Error> {
        if !(1..=MAX_HEADER_COUNT).contains(&self.count)
            || !(1..=MAX_TOTAL_HEADER_BYTES).contains(&self.total)
        {
            Err(Error::HeaderLimit)
        } else {
            Ok(self)
        }
    }
}

// Metadata remains borrowed bytes. Do not derive Debug for private HTTP data.
pub(super) struct RequestHead<'a> {
    pub(super) method: &'a str,
    pub(super) target: &'a [u8],
    pub(super) headers: Vec<Header<'a>>,
    pub(super) framing: Framing,
    pub(super) hostname: &'a [u8],
}

pub(super) struct ResponseHead<'a> {
    pub(super) status: u16,
    pub(super) headers: Vec<Header<'a>>,
    pub(super) framing: Framing,
    pub(super) no_body: bool,
    pub(super) chunked_header: bool,
}

/// Find the complete head without applying header checks to its body prefix.
pub(super) fn head_end(input: &[u8], maximum: usize) -> Result<Option<usize>, Error> {
    let end = input
        .windows(4)
        .position(|bytes| bytes == b"\r\n\r\n")
        .map(|index| index + 4);
    let head = &input[..end.unwrap_or(input.len())];
    if head.len() > maximum {
        return Err(Error::HeaderLimit);
    }
    for (index, byte) in head.iter().copied().enumerate() {
        if byte == 0
            || (byte == b'\n' && (index == 0 || head[index - 1] != b'\r'))
            || (byte == b'\r' && head.get(index + 1).is_some_and(|next| *next != b'\n'))
        {
            return Err(Error::Protocol);
        }
    }
    Ok(end)
}

pub(super) fn request(input: &[u8], limits: Limits) -> Result<RequestHead<'_>, Error> {
    let (line, fields) = split_head(input, limits)?;
    let mut parts = line.splitn(3, |byte| *byte == b' ');
    let method = parts.next().unwrap_or_default();
    let target = parts.next().unwrap_or_default();
    let version = parts.next().unwrap_or_default();
    if !token(method)
        || method.len() >= METHOD_SIZE
        || method == b"CONNECT"
        || target.first() != Some(&b'/')
        || target.len() >= URI_SIZE
        || !safe_text(target)
        || target.contains(&b' ')
        || version != b"HTTP/1.1"
    {
        return Err(Error::Protocol);
    }
    let headers = parse_fields(fields, limits.count)?;
    let mut hosts = headers
        .iter()
        .filter(|header| header.name.eq_ignore_ascii_case(b"host"));
    let hostname = hosts
        .next()
        .and_then(|header| header.value)
        .filter(|value| !value.is_empty())
        .ok_or(Error::Protocol)?;
    if hosts.next().is_some() {
        return Err(Error::Protocol);
    }
    let host = std::str::from_utf8(hostname).map_err(|_| Error::Protocol)?;
    if host.contains('@') || host.parse::<http::uri::Authority>().is_err() {
        return Err(Error::Protocol);
    }
    let facts = framing_fields(&headers)?;
    Ok(RequestHead {
        method: std::str::from_utf8(method).map_err(|_| Error::Protocol)?,
        target,
        hostname,
        headers,
        framing: if facts.chunked {
            Framing::Chunked
        } else {
            Framing::Length(facts.length.unwrap_or(0))
        },
    })
}

pub(super) fn response(
    input: &[u8],
    limits: Limits,
    head_request: bool,
) -> Result<ResponseHead<'_>, Error> {
    let (line, fields) = split_head(input, limits)?;
    if line.len() >= 1024 || !safe_text(line) {
        return Err(Error::Protocol);
    }
    let mut parts = line.splitn(3, |byte| *byte == b' ');
    let version = parts.next().unwrap_or_default();
    let status = parts.next().unwrap_or_default();
    if version != b"HTTP/1.1" || status.len() != 3 || !status.iter().all(u8::is_ascii_digit) {
        return Err(Error::Protocol);
    }
    let status = u16::from(status[0] - b'0') * 100
        + u16::from(status[1] - b'0') * 10
        + u16::from(status[2] - b'0');
    if !(100..=599).contains(&status) || status == 101 {
        return Err(Error::Protocol);
    }
    let headers = parse_fields(fields, limits.count)?;
    let facts = framing_fields(&headers)?;
    if (facts.chunked && (status < 200 || status == 204))
        || (status == 204 && facts.length.is_some_and(|length| length != 0))
    {
        return Err(Error::Protocol);
    }
    let no_body = head_request || status < 200 || status == 204 || status == 304;
    let framing = if no_body {
        Framing::None
    } else if facts.chunked {
        Framing::Chunked
    } else if let Some(length) = facts.length {
        Framing::Length(length)
    } else {
        Framing::Close
    };
    Ok(ResponseHead {
        status,
        headers,
        framing,
        no_body,
        chunked_header: facts.chunked,
    })
}

pub(super) fn has(headers: &[Header<'_>], name: &[u8]) -> bool {
    headers
        .iter()
        .any(|header| header.name.eq_ignore_ascii_case(name))
}

fn split_head(input: &[u8], limits: Limits) -> Result<(&[u8], &[u8]), Error> {
    limits.validate()?;
    let end = head_end(input, limits.total)?.ok_or(Error::Incomplete)?;
    if end != input.len() {
        return Err(Error::Protocol);
    }
    let start_end = input
        .windows(2)
        .position(|bytes| bytes == b"\r\n")
        .ok_or(Error::Protocol)?;
    Ok((&input[..start_end], &input[start_end + 2..]))
}

fn parse_fields(input: &[u8], maximum: usize) -> Result<Vec<Header<'_>>, Error> {
    let mut storage = [httparse::EMPTY_HEADER; MAX_HEADER_COUNT];
    let httparse::Status::Complete((consumed, fields)) =
        httparse::parse_headers(input, &mut storage[..maximum]).map_err(|error| {
            if error == httparse::Error::TooManyHeaders {
                Error::HeaderLimit
            } else {
                Error::Protocol
            }
        })?
    else {
        return Err(Error::Incomplete);
    };
    if consumed != input.len() {
        return Err(Error::Protocol);
    }
    let mut headers = Vec::with_capacity(fields.len());
    for field in fields {
        if !safe_text(field.value) {
            return Err(Error::Protocol);
        }
        let name = field.name.as_bytes();
        if [
            b"proxy-connection".as_slice(),
            b"te",
            b"trailer",
            b"upgrade",
        ]
        .iter()
        .any(|blocked| name.eq_ignore_ascii_case(blocked))
        {
            return Err(Error::Protocol);
        }
        if name.eq_ignore_ascii_case(b"connection")
            && (field.value.len() >= 128
                || field.value.split(|byte| *byte == b',').any(|value| {
                    let value = trim_ows(value);
                    !value.eq_ignore_ascii_case(b"close")
                        && !value.eq_ignore_ascii_case(b"keep-alive")
                }))
        {
            return Err(Error::Protocol);
        }
        headers.push(Header {
            name,
            value: Some(field.value),
        });
    }
    Ok(headers)
}

struct FramingFields {
    length: Option<usize>,
    chunked: bool,
}

fn framing_fields(headers: &[Header<'_>]) -> Result<FramingFields, Error> {
    let mut lengths = 0;
    let mut chunked = false;
    for header in headers {
        if header.name.eq_ignore_ascii_case(b"content-length") {
            lengths += 1;
            if lengths > 1 {
                return Err(Error::Protocol);
            }
        } else if header.name.eq_ignore_ascii_case(b"transfer-encoding") {
            if chunked
                || header
                    .value
                    .is_none_or(|value| !value.eq_ignore_ascii_case(b"chunked"))
            {
                return Err(Error::Protocol);
            }
            chunked = true;
        }
    }
    if chunked && lengths != 0 {
        return Err(Error::Protocol);
    }
    let length = match headers::parse_content_length(headers) {
        ParsedContentLength::Absent => None,
        ParsedContentLength::Found(length) => Some(length),
        ParsedContentLength::Invalid => return Err(Error::Protocol),
    };
    Ok(FramingFields { length, chunked })
}

fn token(value: &[u8]) -> bool {
    !value.is_empty()
        && value
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(byte))
}
fn safe_text(value: &[u8]) -> bool {
    value.iter().all(|byte| *byte >= 0x20 && *byte != 0x7f)
}
fn trim_ows(mut value: &[u8]) -> &[u8] {
    while matches!(value.first(), Some(b' ' | b'\t')) {
        value = &value[1..];
    }
    while matches!(value.last(), Some(b' ' | b'\t')) {
        value = &value[..value.len() - 1];
    }
    value
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChunkState {
    Size,
    Extension,
    SizeLf,
    Data,
    DataCr,
    DataLf,
    EndCr,
    EndLf,
    Done,
    Invalid,
}

pub(super) struct ChunkDecoder {
    state: ChunkState,
    remaining: usize,
    line_size: usize,
}

impl ChunkDecoder {
    pub(super) const fn new() -> Self {
        Self {
            state: ChunkState::Size,
            remaining: 0,
            line_size: 0,
        }
    }
    pub(super) fn done(&self) -> bool {
        self.state == ChunkState::Done
    }

    /// Decode into the front of the same bounded input buffer. One exchange
    /// owns the connection, so bytes after the last chunk are not another request.
    pub(super) fn decode(&mut self, data: &mut [u8]) -> Result<usize, Error> {
        let mut consumed = 0;
        let mut produced = 0;
        while consumed < data.len() && !matches!(self.state, ChunkState::Done | ChunkState::Invalid)
        {
            if self.state == ChunkState::Data {
                let span = self.remaining.min(data.len() - consumed);
                data.copy_within(consumed..consumed + span, produced);
                produced += span;
                consumed += span;
                self.remaining -= span;
                if self.remaining == 0 {
                    self.state = ChunkState::DataCr;
                }
            } else {
                self.state = self.framing_byte(data[consumed]);
                consumed += 1;
            }
        }
        if self.state == ChunkState::Invalid {
            Err(Error::Protocol)
        } else {
            Ok(produced)
        }
    }

    fn framing_byte(&mut self, value: u8) -> ChunkState {
        use ChunkState::*;
        match self.state {
            Size | Extension => {
                self.line_size += 1;
                if self.line_size > CHUNK_LINE_LIMIT {
                    return Invalid;
                }
                if value == b'\r' {
                    return if self.line_size > 1 { SizeLf } else { Invalid };
                }
                if self.state == Extension {
                    return if value == b'\t' || (0x20..0x7f).contains(&value) {
                        Extension
                    } else {
                        Invalid
                    };
                }
                if value == b';' {
                    return if self.line_size > 1 {
                        Extension
                    } else {
                        Invalid
                    };
                }
                let digit = match value {
                    b'0'..=b'9' => value - b'0',
                    b'a'..=b'f' => value - b'a' + 10,
                    b'A'..=b'F' => value - b'A' + 10,
                    _ => return Invalid,
                };
                if self.remaining > usize::MAX >> 4 {
                    return Invalid;
                }
                self.remaining = (self.remaining << 4) | usize::from(digit);
                Size
            }
            SizeLf if value == b'\n' => {
                self.line_size = 0;
                if self.remaining == 0 {
                    EndCr
                } else {
                    Data
                }
            }
            DataCr if value == b'\r' => DataLf,
            DataLf if value == b'\n' => Size,
            EndCr if value == b'\r' => EndLf,
            EndLf if value == b'\n' => Done,
            _ => Invalid,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn limits() -> Limits {
        Limits {
            count: MAX_HEADER_COUNT,
            total: MAX_TOTAL_HEADER_BYTES,
        }
    }

    #[test]
    fn borrowed_head_retains_target_header_case_and_obs_text() {
        let raw = b"POST /raw/%ff?x=1 HTTP/1.1\r\nHoSt: example.test:80\r\nX-Raw: \xff\x80\r\nContent-Length: 3\r\n\r\n";
        for size in 0..raw.len() {
            assert_eq!(head_end(&raw[..size], limits().total), Ok(None));
        }
        let head = request(raw, limits()).unwrap();
        assert_eq!(head.method, "POST");
        assert_eq!(head.target, b"/raw/%ff?x=1");
        assert_eq!(head.hostname, b"example.test:80");
        assert_eq!(head.headers[0].name, b"HoSt");
        assert_eq!(head.headers[1].value, Some(b"\xff\x80".as_slice()));
        assert_eq!(head.framing, Framing::Length(3));
        assert!(head.headers[1].value.unwrap().as_ptr() >= raw.as_ptr());
        let mut with_body = raw.to_vec();
        with_body.extend_from_slice(b"\0\n\r");
        assert_eq!(head_end(&with_body, raw.len()), Ok(Some(raw.len())));
    }

    #[test]
    fn framing_and_authority_fail_before_native_admission() {
        for headers in [
            "Host: a\r\nHost: b\r\n",
            "Host: a@b\r\n",
            "Host: a\r\nContent-Length: +1\r\n",
            "Host: a\r\nContent-Length: 1\r\nContent-Length: 1\r\n",
            "Host: a\r\nContent-Length: 1\r\nTransfer-Encoding: chunked\r\n",
            "Host: a\r\nTransfer-Encoding: gzip, chunked\r\n",
            "Host: a\r\nConnection: Host\r\n",
            "Host: a\r\nTrailer: X-Final\r\n",
            "Host: a\r\nUpgrade: websocket\r\n",
        ] {
            let input = format!("POST / HTTP/1.1\r\n{headers}\r\n");
            assert!(request(input.as_bytes(), limits()).is_err());
        }
        assert!(request(b"CONNECT / HTTP/1.1\r\nHost: a\r\n\r\n", limits()).is_err());
        assert!(request(b"GET http://a/ HTTP/1.1\r\nHost: a\r\n\r\n", limits()).is_err());
        assert!(request(b"GET / HTTP/1.0\r\nHost: a\r\n\r\n", limits()).is_err());
        assert_eq!(head_end(b"GET / HTTP/1.1\n\n", 100), Err(Error::Protocol));
    }

    #[test]
    fn actual_budgets_and_expect_presence_are_retained() {
        let input = b"POST / HTTP/1.1\r\nHost: a\r\nExpect: 100-continue\r\n\r\n";
        assert!(request(
            input,
            Limits {
                count: 1,
                total: 1024
            }
        )
        .is_err());
        assert_eq!(head_end(input, input.len() - 1), Err(Error::HeaderLimit));
        let head = request(input, limits()).unwrap();
        assert!(has(&head.headers, b"expect"));
        assert_eq!(head.framing, Framing::Length(0));
    }

    #[test]
    fn bodyless_metadata_does_not_create_an_entity_reader() {
        for (raw, head_request) in [
            (
                b"HTTP/1.1 200 OK\r\nContent-Length: 7\r\n\r\n".as_slice(),
                true,
            ),
            (
                b"HTTP/1.1 304 Not Modified\r\nContent-Length: 7\r\n\r\n",
                false,
            ),
            (b"HTTP/1.1 204 No Content\r\n\r\n", false),
            (b"HTTP/1.1 103 Early Hints\r\nLink: </style>\r\n\r\n", false),
        ] {
            let head = response(raw, limits(), head_request).unwrap();
            assert!(head.no_body);
            assert_eq!(head.framing, Framing::None);
        }
        let head = response(
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n",
            limits(),
            true,
        )
        .unwrap();
        assert!(head.chunked_header);
        assert_eq!(head.framing, Framing::None);
        assert!(response(b"HTTP/1.1 101 Switching Protocols\r\n\r\n", limits(), false).is_err());
        assert!(response(
            b"HTTP/1.1 204 No Content\r\nContent-Length: 1\r\n\r\n",
            limits(),
            false
        )
        .is_err());
    }

    #[test]
    fn response_entity_modes_preserve_decoded_boundaries() {
        let head = response(
            b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\n",
            limits(),
            false,
        )
        .unwrap();
        assert_eq!(head.status, 200);
        assert_eq!(head.framing, Framing::Length(3));
        assert_eq!(head.headers.len(), 1);
        assert_eq!(
            response(b"HTTP/1.1 200 OK\r\n\r\n", limits(), false)
                .unwrap()
                .framing,
            Framing::Close
        );
        assert_eq!(
            response(
                b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n",
                limits(),
                false
            )
            .unwrap()
            .framing,
            Framing::Chunked
        );
    }

    #[test]
    fn decoder_handles_every_input_split_and_binary_payload_without_a_second_message() {
        let raw = b"3;name=value\r\na\0b\r\n2\r\n\xffx\r\n0\r\n\r\nignored";
        for split in 0..=raw.len() {
            let mut decoder = ChunkDecoder::new();
            let mut body = Vec::new();
            for segment in [&raw[..split], &raw[split..]] {
                let mut input = segment.to_vec();
                let size = decoder.decode(&mut input).unwrap();
                body.extend_from_slice(&input[..size]);
            }
            assert!(decoder.done());
            assert_eq!(body, b"a\0b\xffx");
        }
    }

    #[test]
    fn chunked_requires_complete_terminal_framing_and_refuses_trailers() {
        for raw in [b"1\r\nx\r\n0\r\n".as_slice(), b"1\r\nx\r\n", b"1\r\nx"] {
            let mut decoder = ChunkDecoder::new();
            decoder.decode(&mut raw.to_vec()).unwrap();
            assert!(!decoder.done());
        }
        for raw in [
            b"0\r\nX-Final: yes\r\n\r\n".as_slice(),
            b"1\nx\r\n0\r\n\r\n",
            b"1\r\nx\n0\r\n\r\n",
            b"+1\r\nx\r\n",
            b";x\r\n",
            b" 1\r\n",
        ] {
            assert_eq!(
                ChunkDecoder::new().decode(&mut raw.to_vec()),
                Err(Error::Protocol)
            );
        }
        let mut oversized = b"1;".to_vec();
        oversized.extend(vec![b'x'; CHUNK_LINE_LIMIT]);
        assert_eq!(
            ChunkDecoder::new().decode(&mut oversized),
            Err(Error::Protocol)
        );
        let mut overflow = vec![b'f'; std::mem::size_of::<usize>() * 2 + 1];
        assert_eq!(
            ChunkDecoder::new().decode(&mut overflow),
            Err(Error::Protocol)
        );
    }
}
