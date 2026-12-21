// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/headers.c` and `common/include/msconnector/headers.h`.
//!
//! Connector-neutral header helpers. They do not allocate and never modify
//! caller-owned headers. C's pointer+length pairs map to byte slices;
//! C's nullable header value maps to `Option`.
//!
//! Intended deviation from C: lookup names (`&str`) are compared in full.
//! C stops at the first NUL byte (`strlen`), so a name such as `"host\0x"`
//! matches a `host` header in C. Here it matches only a header whose name is
//! exactly `host\0x` — a name that header validation
//! (`request_helpers::validate`) rejects. Lookup names are constants or
//! configuration values; not matching the shortened name is the fail-closed
//! choice.

/// `msconnector_header` as a borrowed view.
///
/// Adapter contract: a C header whose `name` pointer is NULL never matches a
/// lookup in C, not even the empty name. An adapter that converts C headers
/// must drop such headers instead of mapping the name to an empty slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header<'a> {
    /// Header name bytes (C `name`/`name_size`).
    pub name: &'a [u8],
    /// `None` mirrors a C `value == 0` header.
    pub value: Option<&'a [u8]>,
}

const fn is_ows(value: u8) -> bool {
    value == b' ' || value == b'\t'
}

fn c_isspace(value: u8) -> bool {
    matches!(value, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r')
}

fn c_isdigit(value: u8) -> bool {
    value.is_ascii_digit()
}

fn lower(value: u8) -> u8 {
    value.to_ascii_lowercase()
}

fn name_equal_n(left: &[u8], right: &str) -> bool {
    let right = right.as_bytes();
    left.len() == right.len()
        && left
            .iter()
            .zip(right.iter())
            .all(|(l, r)| lower(*l) == lower(*r))
}

/// `msconnector_header_name_is`.
#[must_use]
pub fn name_is(name: &[u8], expected: &str) -> bool {
    name_equal_n(name, expected)
}

/// `msconnector_header_name_equals`.
#[must_use]
pub fn name_equals(header: &Header, name: &str) -> bool {
    name_equal_n(header.name, name)
}

/// `msconnector_headers_find`/`msconnector_headers_find_first`: first header
/// with the given name (case-insensitive).
#[must_use]
pub fn find_first<'a>(headers: &'a [Header<'a>], name: &str) -> Option<&'a Header<'a>> {
    headers.iter().find(|header| name_equals(header, name))
}

/// `msconnector_headers_find_last`.
#[must_use]
pub fn find_last<'a>(headers: &'a [Header<'a>], name: &str) -> Option<&'a Header<'a>> {
    headers
        .iter()
        .rev()
        .find(|header| name_equals(header, name))
}

/// `msconnector_headers_count_name`.
#[must_use]
pub fn count_name(headers: &[Header], name: &str) -> usize {
    headers
        .iter()
        .filter(|header| name_equals(header, name))
        .count()
}

/// `msconnector_headers_find_value_slice`: value bytes of the first header
/// with the given name. Headers without a value are treated as absent, as in
/// C.
#[must_use]
pub fn find_value_slice<'a>(headers: &'a [Header<'a>], name: &str) -> Option<&'a [u8]> {
    find_first(headers, name).and_then(|header| header.value)
}

/// Outcome of [`copy_value`], mirroring the C out-parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyOutcome {
    /// C return value: `true` only on a complete copy.
    pub complete: bool,
    /// C `truncated` out flag.
    pub truncated: bool,
    /// Value bytes written into `dst`, not counting the NUL terminator that
    /// follows them.
    pub written: usize,
}

/// `msconnector_headers_copy_value`.
///
/// C semantics preserved, including the NUL terminators, so `dst` is always a
/// valid C string afterwards when it is non-empty:
/// - `dst[0]` is set to NUL first, so a missing header leaves an empty string;
/// - an empty destination reports `truncated` and copies nothing;
/// - an oversized value copies `dst.len() - 1` bytes, NUL-terminates in the
///   last slot, reports `truncated` and returns incomplete;
/// - a value that fits is copied and NUL-terminated.
#[must_use]
pub fn copy_value(headers: &[Header], name: &str, dst: &mut [u8]) -> CopyOutcome {
    if let Some(first) = dst.first_mut() {
        *first = 0;
    }
    let value = match find_value_slice(headers, name) {
        Some(value) => value,
        None => {
            return CopyOutcome {
                complete: false,
                truncated: false,
                written: 0,
            }
        }
    };
    if dst.is_empty() {
        return CopyOutcome {
            complete: false,
            truncated: true,
            written: 0,
        };
    }
    if value.len() >= dst.len() {
        let keep = dst.len() - 1;
        dst[..keep].copy_from_slice(&value[..keep]);
        dst[keep] = 0;
        return CopyOutcome {
            complete: false,
            truncated: true,
            written: keep,
        };
    }
    dst[..value.len()].copy_from_slice(value);
    // In bounds: this branch has value.len() < dst.len().
    dst[value.len()] = 0;
    CopyOutcome {
        complete: true,
        truncated: false,
        written: value.len(),
    }
}

/// `msconnector_header_is_set_cookie_name`.
#[must_use]
pub fn is_set_cookie_name(name: &[u8]) -> bool {
    name_is(name, "set-cookie")
}

/// `msconnector_header_is_cookie_name`.
#[must_use]
pub fn is_cookie_name(name: &[u8]) -> bool {
    name_is(name, "cookie")
}

/// `msconnector_header_is_content_length_name`.
#[must_use]
pub fn is_content_length_name(name: &[u8]) -> bool {
    name_is(name, "content-length")
}

/// `msconnector_header_value_can_be_combined`.
///
/// Single-value headers (`set-cookie`, `cookie`, `content-length`, `host`)
/// never combine; every other non-empty header name may.
#[must_use]
pub fn value_can_be_combined(name: &[u8]) -> bool {
    if is_set_cookie_name(name)
        || is_cookie_name(name)
        || is_content_length_name(name)
        || name_is(name, "host")
    {
        return false;
    }
    !name.is_empty()
}

/// `msconnector_headers_content_type_matches`: the first `content-type`
/// header equals `content_type` (case-insensitive) after optional leading
/// whitespace and is followed only by optional whitespace or `;`.
#[must_use]
pub fn content_type_matches(headers: &[Header], content_type: &str) -> bool {
    let Some(header) = find_first(headers, "content-type") else {
        return false;
    };
    let Some(value) = header.value else {
        return false;
    };
    let content_type = content_type.as_bytes();
    let mut value_index = 0;
    while value_index < value.len() && is_ows(value[value_index]) {
        value_index += 1;
    }
    if value.len() - value_index < content_type.len() {
        return false;
    }
    for (index, expected) in content_type.iter().enumerate() {
        if lower(value[value_index + index]) != lower(*expected) {
            return false;
        }
    }
    let mut suffix_index = value_index + content_type.len();
    while suffix_index < value.len() && is_ows(value[suffix_index]) {
        suffix_index += 1;
    }
    suffix_index == value.len() || value[suffix_index] == b';'
}

fn parse_decimal(value: &[u8]) -> Option<usize> {
    let mut index = 0;
    while index < value.len() && c_isspace(value[index]) {
        index += 1;
    }
    if index == value.len() || value[index] == b'+' || value[index] == b'-' {
        return None;
    }
    let mut result: usize = 0;
    while index < value.len() && c_isdigit(value[index]) {
        let digit = usize::from(value[index] - b'0');
        result = result.checked_mul(10)?.checked_add(digit)?;
        index += 1;
    }
    while index < value.len() && c_isspace(value[index]) {
        index += 1;
    }
    if index != value.len() {
        return None;
    }
    Some(result)
}

/// Outcome of [`parse_content_length`], mirroring the C return codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParsedContentLength {
    /// C `1`: exactly one valid `content-length` header, value returned.
    Found(usize),
    /// C `0`: no `content-length` header present.
    Absent,
    /// C `-1`: unparseable or duplicated `content-length` (fail closed for
    /// request-smuggling-sensitive framing).
    Invalid,
}

/// `msconnector_headers_parse_content_length`.
///
/// Every duplicate `content-length` header is rejected rather than relying on
/// an upstream's identical-value normalization; this keeps all host
/// translations fail-closed for request-smuggling-sensitive framing.
#[must_use]
pub fn parse_content_length(headers: &[Header]) -> ParsedContentLength {
    let mut seen = false;
    let mut parsed = 0;
    for header in headers {
        if !is_content_length_name(header.name) {
            continue;
        }
        let Some(value) = header.value.and_then(parse_decimal) else {
            return ParsedContentLength::Invalid;
        };
        if seen {
            return ParsedContentLength::Invalid;
        }
        parsed = value;
        seen = true;
    }
    if !seen {
        return ParsedContentLength::Absent;
    }
    ParsedContentLength::Found(parsed)
}

/// Outcome of [`sanitize_value_for_log`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sanitized {
    /// C return value: total source bytes considered (every byte is counted
    /// even when it did not fit the destination).
    pub written: usize,
    /// C `truncated` out flag.
    pub truncated: bool,
}

/// `msconnector_header_sanitize_value_for_log`.
///
/// Control characters (`< 32` and `== 127`) become spaces. The destination
/// receives at most `dst.len() - 1` bytes (the C NUL slot); every source byte
/// is still counted in `written`.
#[must_use]
pub fn sanitize_value_for_log(src: &[u8], dst: &mut [u8]) -> Sanitized {
    let mut written = 0;
    let mut truncated = false;
    for byte in src {
        let out = if *byte < 32 || *byte == 127 {
            b' '
        } else {
            *byte
        };
        if !dst.is_empty() && written + 1 < dst.len() {
            dst[written] = out;
        } else {
            truncated = true;
        }
        written += 1;
    }
    if !dst.is_empty() {
        let end = written.min(dst.len() - 1);
        dst[end] = 0;
    }
    Sanitized { written, truncated }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(name: &str, value: Option<&str>) -> Header<'static> {
        let leaked_name: &'static [u8] = Box::leak(name.as_bytes().to_vec().into_boxed_slice());
        let leaked_value: Option<&'static [u8]> =
            value.map(|v| Box::leak(v.as_bytes().to_vec().into_boxed_slice()) as &'static [u8]);
        Header {
            name: leaked_name,
            value: leaked_value,
        }
    }

    #[test]
    fn name_matching_is_case_insensitive() {
        assert!(name_is(b"Content-Length", "content-length"));
        assert!(name_is(b"CONTENT-LENGTH", "content-length"));
        assert!(!name_is(b"content-lengthx", "content-length"));
        assert!(!name_is(b"content", "content-length"));
        assert!(name_equals(&header("HOST", None), "host"));
    }

    #[test]
    fn find_first_last_and_count() {
        let headers = [
            header("a", Some("1")),
            header("A", Some("2")),
            header("b", Some("3")),
        ];
        assert_eq!(
            find_first(&headers, "a").and_then(|h| h.value),
            Some(&b"1"[..])
        );
        assert_eq!(
            find_last(&headers, "a").and_then(|h| h.value),
            Some(&b"2"[..])
        );
        assert_eq!(count_name(&headers, "a"), 2);
        assert_eq!(count_name(&headers, "z"), 0);
        assert!(find_first(&headers, "z").is_none());
        // A null-valued header is found but yields no value slice.
        let with_null = [header("c", None)];
        assert!(find_first(&with_null, "c").is_some());
        assert!(find_value_slice(&with_null, "c").is_none());
    }

    #[test]
    fn copy_value_writes_c_terminators_into_prefilled_buffers() {
        // Expected bytes come from the C reference (headers.c:46-62), run on
        // buffers prefilled with 'Z' so stale bytes are visible.
        let headers = [
            header("x-id", Some("abc")),
            header("x-long", Some("abcdef")),
        ];

        let mut fits = *b"ZZZZZZ";
        assert!(copy_value(&headers, "x-id", &mut fits).complete);
        assert_eq!(&fits, b"abc\0ZZ");

        let mut short = *b"ZZZ";
        assert!(copy_value(&headers, "x-long", &mut short).truncated);
        assert_eq!(&short, b"ab\0");

        let mut missing = *b"ZZZZZZ";
        let outcome = copy_value(&headers, "absent", &mut missing);
        assert!(!outcome.complete && !outcome.truncated);
        assert_eq!(&missing, b"\0ZZZZZ");

        let with_null = [header("x-id", None)];
        let mut null_value = *b"ZZZZZZ";
        assert!(!copy_value(&with_null, "x-id", &mut null_value).complete);
        assert_eq!(&null_value, b"\0ZZZZZ");
    }

    #[test]
    fn lookup_names_with_nul_never_match() {
        // Intended deviation: C stops at the first NUL and would match.
        let headers = [header("host", Some("example.com"))];
        assert!(find_first(&headers, "host\0x").is_none());
        assert_eq!(count_name(&headers, "host\0x"), 0);
        let typed = [header("content-type", Some("text/plain"))];
        assert!(!content_type_matches(&typed, "text/plain\0junk"));
    }

    #[test]
    fn copy_value_semantics_match_c() {
        let headers = [header("x", Some("abcdef"))];

        let mut dst = [0u8; 16];
        let outcome = copy_value(&headers, "x", &mut dst);
        assert_eq!(
            outcome,
            CopyOutcome {
                complete: true,
                truncated: false,
                written: 6
            }
        );

        let mut small = [0u8; 3];
        let outcome = copy_value(&headers, "x", &mut small);
        assert_eq!(
            outcome,
            CopyOutcome {
                complete: false,
                truncated: true,
                written: 2
            }
        );
        assert_eq!(&small[..2], b"ab");

        let mut empty: [u8; 0] = [];
        let outcome = copy_value(&headers, "x", &mut empty);
        assert_eq!(
            outcome,
            CopyOutcome {
                complete: false,
                truncated: true,
                written: 0
            }
        );

        let outcome = copy_value(&headers, "missing", &mut dst);
        assert_eq!(
            outcome,
            CopyOutcome {
                complete: false,
                truncated: false,
                written: 0
            }
        );
    }

    #[test]
    fn known_header_names() {
        assert!(is_set_cookie_name(b"Set-Cookie"));
        assert!(is_cookie_name(b"COOKIE"));
        assert!(is_content_length_name(b"content-length"));
        assert!(!value_can_be_combined(b"set-cookie"));
        assert!(!value_can_be_combined(b"cookie"));
        assert!(!value_can_be_combined(b"content-length"));
        assert!(!value_can_be_combined(b"HOST"));
        assert!(value_can_be_combined(b"accept"));
        assert!(!value_can_be_combined(b""));
    }

    #[test]
    fn content_type_matches_semantics() {
        let headers = [header(
            "content-type",
            Some("  Application/JSON ; charset=utf-8"),
        )];
        assert!(content_type_matches(&headers, "application/json"));
        assert!(content_type_matches(&headers, "APPLICATION/JSON"));
        assert!(!content_type_matches(&headers, "application/xml"));
        assert!(!content_type_matches(&headers, "application/jsonx"));
        assert!(!content_type_matches(&headers, ""));

        let exact = [header("content-type", Some("text/plain"))];
        assert!(content_type_matches(&exact, "text/plain"));

        let none = [header("accept", Some("text/plain"))];
        assert!(!content_type_matches(&none, "text/plain"));
    }

    #[test]
    fn parse_content_length_semantics() {
        let single = [header("content-length", Some(" 42 "))];
        assert_eq!(
            parse_content_length(&single),
            ParsedContentLength::Found(42)
        );

        let none = [header("accept", Some("*/*"))];
        assert_eq!(parse_content_length(&none), ParsedContentLength::Absent);

        let empty: [Header<'static>; 0] = [];
        assert_eq!(parse_content_length(&empty), ParsedContentLength::Absent);

        let duplicate = [
            header("content-length", Some("5")),
            header("Content-Length", Some("5")),
        ];
        assert_eq!(
            parse_content_length(&duplicate),
            ParsedContentLength::Invalid
        );

        let malformed = [header("content-length", Some("-5"))];
        assert_eq!(
            parse_content_length(&malformed),
            ParsedContentLength::Invalid
        );

        let plus = [header("content-length", Some("+5"))];
        assert_eq!(parse_content_length(&plus), ParsedContentLength::Invalid);

        let garbage = [header("content-length", Some("5x"))];
        assert_eq!(parse_content_length(&garbage), ParsedContentLength::Invalid);

        let overflow = [header(
            "content-length",
            Some("99999999999999999999999999999"),
        )];
        assert_eq!(
            parse_content_length(&overflow),
            ParsedContentLength::Invalid
        );

        let null_value = [header("content-length", None)];
        assert_eq!(
            parse_content_length(&null_value),
            ParsedContentLength::Invalid
        );
    }

    #[test]
    fn sanitize_value_semantics_match_c() {
        let mut dst = [0u8; 16];
        let outcome = sanitize_value_for_log(b"a\x01b\n", &mut dst);
        assert_eq!(
            outcome,
            Sanitized {
                written: 4,
                truncated: false
            }
        );
        assert_eq!(&dst[..4], b"a b ");

        let mut small = [0u8; 3];
        let outcome = sanitize_value_for_log(b"abcdef", &mut small);
        assert_eq!(
            outcome,
            Sanitized {
                written: 6,
                truncated: true
            }
        );
        assert_eq!(&small[..2], b"ab");

        let mut del = [0u8; 8];
        let outcome = sanitize_value_for_log(b"x\x7fy", &mut del);
        assert_eq!(
            outcome,
            Sanitized {
                written: 3,
                truncated: false
            }
        );
        assert_eq!(&del[..3], b"x y");

        let mut empty: [u8; 0] = [];
        let outcome = sanitize_value_for_log(b"abc", &mut empty);
        assert_eq!(
            outcome,
            Sanitized {
                written: 3,
                truncated: true
            }
        );
    }
}
