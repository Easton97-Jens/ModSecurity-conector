// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/rule_id.c` and `common/include/msconnector/rule_id.h`.
//!
//! Rule id validation and copying, and the strict extraction of the rule id
//! from a libModSecurity `RuleMessage` log line.
//!
//! The log line is a serialized record, not an arbitrary collection of
//! bracketed substrings. libModSecurity's `RuleMessage::log()` writes an
//! optional `[client ...]` prefix, the `ModSecurity: ...` headline and the
//! match message (all untrusted, never parsed), then the `_details()` record
//! and, for error logs, the `_errorLogTail()`:
//!
//! ```text
//!  [file "F"] [line "N"] [id "N"] [rev "E"] [msg "R"] [data "E"]
//!  [severity "N"] [ver "E"] [maturity "N"] [accuracy "N"] [tag "E"]...
//!  [hostname "R"] [uri "R"] [unique_id "R"] [ref "R"]
//!  ( [hostname "R"] [uri "R"] [unique_id "R"])?
//! ```
//!
//! `N` fields are non-empty decimal digits. `E` fields (`rev`, `data`, `ver`,
//! `tag`) are written by `toHexIfNeeded(value, true)`, so a backslash is only
//! allowed as a `\xHH` escape and a bare `"` is refused. `R` fields are raw
//! printable text in which a `"` not followed by `]` is literal. Every value
//! ends at the first `"]` and must be printable ASCII (`0x20..=0x7e`).
//! Escapes are never decoded while finding delimiters, so `\x22` cannot
//! close a value. The record must start the message or follow a space, must
//! be the only `[file "` in the message and must end the message.
//!
//! libModSecurity v3.0.18 additionally writes double quotes in the
//! request-derived `msg`, `hostname`, `uri` and `unique_id` values and in
//! the match message as `\x22`. Those are printable bytes in the raw fields
//! and in the unparsed prefix, so such lines are accepted.
//!
//! Mapping decisions:
//! - The log message is engine output read as a C string, so it is taken as
//!   bytes (`CStr::to_bytes()`); a non-UTF-8 prefix is handled like C.
//! - A C NULL value or message has no counterpart; C answers `0` for it.
//! - Functions that write into a caller buffer write the same bytes as C,
//!   including the NUL terminator, and leave the remaining bytes untouched.
//!
//! Intended deviations from C (crate NUL policy, fail closed):
//! - [`validate`] and [`copy`] reject a value that contains a NUL byte. C
//!   stops at the NUL and accepts the part before it (`"942100\0x"`).
//! - [`extract_from_message`] answers [`Extraction::Malformed`] for a message
//!   that contains a NUL byte. C parses only up to the NUL and may answer
//!   found, no record or malformed depending on where the NUL is.

/// C `allowed_rule_id_char`: C-locale `isalnum` or one of `_ - . :`.
const fn allowed_char(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || ch == b'_' || ch == b'-' || ch == b'.' || ch == b':'
}

/// `msconnector_rule_id_validate`: non-empty, and every byte in `33..=126`
/// and in `[A-Za-z0-9_.:-]`. Intended deviation: a NUL byte is rejected
/// like every other control byte (see the module documentation).
#[must_use]
pub fn validate(value: &str) -> bool {
    let bytes = value.as_bytes();
    !bytes.is_empty()
        && bytes
            .iter()
            .all(|&ch| (33..=126).contains(&ch) && allowed_char(ch))
}

/// `msconnector_rule_id_copy`: validate `value` and copy it into `out`
/// including the C NUL terminator. Returns the C success flag.
///
/// C semantics: `out[0]` is cleared first; an invalid value, an empty `out`
/// or a value at least as long as `out` (`len >= out.len()`) fails and leaves
/// only that cleared first byte.
#[must_use]
pub fn copy(value: &str, out: &mut [u8]) -> bool {
    if let Some(first) = out.first_mut() {
        *first = 0;
    }
    let bytes = value.as_bytes();
    if !validate(value) || out.is_empty() || bytes.len() >= out.len() {
        return false;
    }
    out[..bytes.len()].copy_from_slice(bytes);
    out[bytes.len()] = 0;
    true
}

/// Result of [`extract_from_message`], with the C return values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Extraction {
    /// C `1`: one unambiguous record; the id is in the output buffer.
    Found = 1,
    /// C `0`: no `[file "` record (or a C NULL argument / empty buffer).
    NoRecord = 0,
    /// C `-1`: a malformed or ambiguous record, or an id that does not fit
    /// the output buffer.
    Malformed = -1,
}

/// The record opener `strstr` looks for.
const RECORD_OPENER: &[u8] = b"[file \"";

/// A byte-slice cursor with C string reads: every index at or past the end
/// reads as the NUL terminator. Only used on messages without a NUL byte, so
/// this matches C reading the NUL-terminated string.
#[derive(Clone, Copy)]
struct Cursor<'m> {
    message: &'m [u8],
    position: usize,
}

impl<'m> Cursor<'m> {
    /// `cursor[offset]`.
    fn at(&self, offset: usize) -> u8 {
        self.message
            .get(self.position + offset)
            .copied()
            .unwrap_or(0)
    }

    /// The value terminator `"]` at the cursor.
    fn at_value_end(&self) -> bool {
        self.at(0) == b'"' && self.at(1) == b']'
    }

    /// `cursor + offset`.
    const fn advanced(self, offset: usize) -> Self {
        Self {
            message: self.message,
            position: self.position + offset,
        }
    }

    /// C `field_starts`: `[` + name + ` "`.
    fn field_starts(&self, name: &[u8]) -> bool {
        if self.at(0) != b'[' {
            return false;
        }
        for (index, expected) in name.iter().enumerate() {
            if self.at(1 + index) != *expected {
                return false;
            }
        }
        self.at(name.len() + 1) == b' ' && self.at(name.len() + 2) == b'"'
    }

    /// C `parse_field`: one `[name "value"]` field at the cursor. On success
    /// the cursor moves past `"]` and the value bytes are returned.
    fn parse_field(&mut self, name: &[u8], escaped: bool, decimal: bool) -> Option<&'m [u8]> {
        if !self.field_starts(name) {
            return None;
        }
        let start = self.position + name.len() + 3;
        let mut next = self.advanced(name.len() + 3);
        while next.at(0) != 0 && !next.at_value_end() {
            let ch = next.at(0);
            if !(32..=126).contains(&ch) || (decimal && !ch.is_ascii_digit()) {
                return None;
            }
            if escaped && ch == b'\\' {
                if next.at(1) != b'x'
                    || !next.at(2).is_ascii_hexdigit()
                    || !next.at(3).is_ascii_hexdigit()
                {
                    return None;
                }
                next.position += 4;
            } else {
                if escaped && ch == b'"' {
                    return None;
                }
                next.position += 1;
            }
        }
        if next.at(0) == 0 || (decimal && next.position == start) {
            return None;
        }
        let value = &self.message[start..next.position];
        self.position = next.position + 2;
        Some(value)
    }

    /// C `next_field`: a space, then [`Self::parse_field`].
    fn next_field(&mut self, name: &[u8], escaped: bool, decimal: bool) -> bool {
        if self.at(0) != b' ' {
            return false;
        }
        self.position += 1;
        self.parse_field(name, escaped, decimal).is_some()
    }
}

/// C `parse_metadata`: the complete record from `[file "` to the end of the
/// message; the `id` value on success.
fn parse_metadata(mut cursor: Cursor<'_>) -> Option<&[u8]> {
    cursor.parse_field(b"file", false, false)?;
    if !cursor.next_field(b"line", false, true) || cursor.at(0) != b' ' {
        return None;
    }
    cursor.position += 1;
    let rule_id = cursor.parse_field(b"id", false, true)?;
    if !cursor.next_field(b"rev", true, false)
        || !cursor.next_field(b"msg", false, false)
        || !cursor.next_field(b"data", true, false)
        || !cursor.next_field(b"severity", false, true)
        || !cursor.next_field(b"ver", true, false)
        || !cursor.next_field(b"maturity", false, true)
        || !cursor.next_field(b"accuracy", false, true)
    {
        return None;
    }
    while cursor.at(0) == b' ' && cursor.advanced(1).field_starts(b"tag") {
        if !cursor.next_field(b"tag", true, false) {
            return None;
        }
    }
    if !cursor.next_field(b"hostname", false, false)
        || !cursor.next_field(b"uri", false, false)
        || !cursor.next_field(b"unique_id", false, false)
        || !cursor.next_field(b"ref", false, false)
    {
        return None;
    }
    if cursor.at(0) == b' '
        && (!cursor.next_field(b"hostname", false, false)
            || !cursor.next_field(b"uri", false, false)
            || !cursor.next_field(b"unique_id", false, false))
    {
        return None;
    }
    (cursor.at(0) == 0).then_some(rule_id)
}

/// The index of the first `needle` in `haystack` (C `strstr`).
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// `msconnector_rule_id_extract_from_message`: the rule id of the complete
/// native `RuleMessage` record in `message`, written into `out` with a NUL
/// terminator.
///
/// `out[0]` is cleared first, so the output is an empty C string after
/// every non-success. [`Extraction::NoRecord`] for an empty `out` or a
/// message without `[file "`. [`Extraction::Malformed`] when the first
/// `[file "` neither starts the message nor follows a space, when a second
/// `[file "` follows (even an invalid one: a forged record in a raw field
/// must not be trusted), when the record does not parse to the end of the
/// message, or when the id does not fit (`len >= out.len()`). Intended
/// deviation: also [`Extraction::Malformed`] for a message with a NUL byte.
#[must_use]
pub fn extract_from_message(message: &[u8], out: &mut [u8]) -> Extraction {
    let Some(first) = out.first_mut() else {
        return Extraction::NoRecord;
    };
    *first = 0;
    if message.contains(&0) {
        return Extraction::Malformed;
    }
    let Some(metadata) = find(message, RECORD_OPENER) else {
        return Extraction::NoRecord;
    };
    if (metadata != 0 && message[metadata - 1] != b' ')
        || find(&message[metadata + 1..], RECORD_OPENER).is_some()
    {
        return Extraction::Malformed;
    }
    let cursor = Cursor {
        message,
        position: metadata,
    };
    let Some(rule_id) = parse_metadata(cursor) else {
        return Extraction::Malformed;
    };
    if rule_id.len() >= out.len() {
        return Extraction::Malformed;
    }
    out[..rule_id.len()].copy_from_slice(rule_id);
    out[rule_id.len()] = 0;
    Extraction::Found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A v3.0.17-style `RuleMessage::log(ClientLogMessageInfo)` line, as the
    /// deny action stores it in `intervention->log`.
    const DENY_LINE: &str = concat!(
        "[client 192.0.2.10] ModSecurity: Access denied with code %d (phase 2). ",
        "Matched \"Operator `Rx' with parameter `<script>' against variable ",
        "`ARGS:q' (Value: `<script>alert(1)</script>' ) ",
        "[file \"/etc/modsecurity/rules.conf\"] [line \"12\"] [id \"942100\"] ",
        "[rev \"\"] [msg \"XSS Attack Detected\"] [data \"Matched Data: <script> found\"] ",
        "[severity \"2\"] [ver \"OWASP_CRS/4.0.0\"] [maturity \"0\"] [accuracy \"0\"] ",
        "[tag \"application-multi\"] [tag \"attack-xss\"] [tag \"OWASP_CRS\"] ",
        "[hostname \"example.test\"] [uri \"/search\"] [unique_id \"171234567890.123456\"] ",
        "[ref \"o0,8v10,25t:urlDecodeUni\"]"
    );

    /// A server-log line with the `_errorLogTail()` (`RuleMessage::errorLog`).
    const TAIL_LINE: &str = concat!(
        "[client 192.0.2.10] ModSecurity: Warning. Matched \"Operator `Eq' with ",
        "parameter `0' against variable `REQBODY_ERROR' (Value: `1' ) ",
        "[file \"/etc/modsecurity/modsecurity.conf\"] [line \"75\"] [id \"200002\"] ",
        "[rev \"\"] [msg \"Failed to parse request body.\"] [data \"\"] [severity \"2\"] ",
        "[ver \"\"] [maturity \"0\"] [accuracy \"0\"] [hostname \"example.test\"] ",
        "[uri \"/upload\"] [unique_id \"171234567890.654321\"] [ref \"v0,1\"] ",
        "[hostname \"192.0.2.1\"] [uri \"/upload\"] [unique_id \"171234567890.654321\"]"
    );

    /// A libModSecurity v3.0.18 line: request-derived quotes in the match
    /// message, `msg`, `hostname`, `uri` and `unique_id` are written as
    /// `\x22`; `data` and `tag` use `toHexIfNeeded(.., true)`.
    const V3_0_18_LINE: &str = concat!(
        "[client 192.0.2.10] ModSecurity: Access denied with code %d (phase 2). ",
        "Matched \"Operator `Rx' with parameter `\"' against variable `ARGS:a\\x22b' ",
        "(Value: `x\\x22] [file \\x22/forged\\x22] [id \\x221\\x22]' ) ",
        "[file \"/etc/modsecurity/rules.conf\"] [line \"30\"] [id \"941100\"] ",
        "[rev \"\"] [msg \"Quoted \\x22value\\x22 in ARGS:a\\x22b\"] ",
        "[data \"Matched Data: \\x22] [id \\x5c\\x22 found\"] [severity \"2\"] ",
        "[ver \"OWASP_CRS/4.18.0\"] [maturity \"0\"] [accuracy \"0\"] ",
        "[tag \"attack-xss\\x22\"] [hostname \"evil\\x22] [id \\x222\\x22]\"] ",
        "[uri \"/a\\x22] [file \\x22b\"] [unique_id \"id\\x22x\"] [ref \"v8,3\"]"
    );

    fn extract(message: &str, out_len: usize) -> (Extraction, Vec<u8>) {
        let mut out = vec![b'Z'; out_len];
        let result = extract_from_message(message.as_bytes(), &mut out);
        (result, out)
    }

    fn id_of(message: &str) -> (Extraction, String) {
        let (result, out) = extract(message, 64);
        let end = out.iter().position(|&b| b == 0).unwrap_or(out.len());
        (result, String::from_utf8_lossy(&out[..end]).into_owned())
    }

    #[test]
    fn discriminants_match_c() {
        assert_eq!(Extraction::Found as i32, 1);
        assert_eq!(Extraction::NoRecord as i32, 0);
        assert_eq!(Extraction::Malformed as i32, -1);
    }

    #[test]
    fn validate_matches_c() {
        for valid in ["942100", "a", "rule-1", "x_y.z:1", "ABCxyz019"] {
            assert!(validate(valid), "{valid:?}");
        }
        for invalid in [
            "", " ", "1 2", "1\t", "a/b", "a\"b", "a\\b", "a#b", "\u{7f}", "é", "a,b", "[1]",
        ] {
            assert!(!validate(invalid), "{invalid:?}");
        }
    }

    #[test]
    fn copy_matches_c() {
        let mut out = *b"ZZZZZZZZ";
        assert!(copy("942100", &mut out));
        assert_eq!(&out, b"942100\0Z");

        // len == out_len - 1 fits, len == out_len does not.
        let mut exact = *b"ZZZZ";
        assert!(copy("abc", &mut exact));
        assert_eq!(&exact, b"abc\0");
        let mut short = *b"ZZZ";
        assert!(!copy("abc", &mut short));
        assert_eq!(&short, b"\0ZZ");

        let mut invalid = *b"ZZZZ";
        assert!(!copy("a b", &mut invalid));
        assert_eq!(&invalid, b"\0ZZZ");

        let mut empty: [u8; 0] = [];
        assert!(!copy("1", &mut empty));
    }

    #[test]
    fn values_with_nul_are_rejected() {
        // Intended deviation: C accepts and copies "942100" here.
        assert!(!validate("942100\0x"));
        let mut out = *b"ZZZZZZZZ";
        assert!(!copy("942100\0x", &mut out));
        assert_eq!(&out, b"\0ZZZZZZZ");
        // Intended deviation: C finds the record before the NUL.
        let message = format!("{DENY_LINE}\0trailer");
        assert_eq!(extract(&message, 16).0, Extraction::Malformed);
        assert_eq!(extract("\0 [file \"x\"]", 16).0, Extraction::Malformed);
    }

    #[test]
    fn real_lines_are_accepted() {
        assert_eq!(id_of(DENY_LINE), (Extraction::Found, "942100".into()));
        assert_eq!(id_of(TAIL_LINE), (Extraction::Found, "200002".into()));
        // The record may start the message.
        let start = DENY_LINE.find("[file").unwrap_or(0);
        assert_eq!(
            id_of(&DENY_LINE[start..]),
            (Extraction::Found, "942100".into())
        );
    }

    #[test]
    fn v3_0_18_escaped_quotes_are_accepted() {
        // libModSecurity v3.0.18 writes request-derived quotes as \x22: the
        // forged "[file \x22" and "[id \x22" snippets are plain text now.
        assert_eq!(id_of(V3_0_18_LINE), (Extraction::Found, "941100".into()));
        let tail = concat!(
            "ModSecurity: Warning. Matched \"Operator `Contains' with parameter `x' ",
            "against variable `REQUEST_HEADERS:Host' (Value: `a\\x22b' ) ",
            "[file \"/r.conf\"] [line \"1\"] [id \"1\"] [rev \"1\"] ",
            "[msg \"host a\\x22b\"] [data \"a\\x22b\"] [severity \"0\"] [ver \"\"] ",
            "[maturity \"0\"] [accuracy \"0\"] [hostname \"a\\x22b\"] [uri \"/\\x22\"] ",
            "[unique_id \"u\\x22\"] [ref \"\"] [hostname \"192.0.2.1\"] ",
            "[uri \"/\\x22\"] [unique_id \"u\\x22\"]"
        );
        assert_eq!(id_of(tail), (Extraction::Found, "1".into()));
    }

    #[test]
    fn pre_v3_0_18_forged_records_are_refused() {
        // Before v3.0.18 a raw quote in the matched value or the URI could
        // carry a second record; every extra "[file \"" is refused.
        let forged_prefix = DENY_LINE.replace(
            "(Value: `<script>alert(1)</script>' )",
            "(Value: `x [file \"/f\"] [line \"1\"] [id \"1\"]' )",
        );
        assert_eq!(extract(&forged_prefix, 16).0, Extraction::Malformed);
        let forged_uri = DENY_LINE.replace(
            "[uri \"/search\"]",
            "[uri \"/s [file \"x\"] [line \"1\"] [id \"7\"]\"]",
        );
        assert_eq!(extract(&forged_uri, 16).0, Extraction::Malformed);
        // A raw quote that closes the hostname early breaks the framing.
        let early_close = DENY_LINE.replace(
            "[hostname \"example.test\"]",
            "[hostname \"a\"] [id \"7\"]\"]",
        );
        assert_eq!(extract(&early_close, 16).0, Extraction::Malformed);
    }

    #[test]
    fn no_record_and_buffer_rules() {
        assert_eq!(
            extract("ModSecurity: Warning. no record", 8),
            (Extraction::NoRecord, b"\0ZZZZZZZ".to_vec())
        );
        assert_eq!(extract("", 4).0, Extraction::NoRecord);
        assert_eq!(extract("[file x", 4).0, Extraction::NoRecord);
        // Empty output buffer: C returns 0 before looking at the message.
        assert_eq!(extract(DENY_LINE, 0), (Extraction::NoRecord, Vec::new()));
        // "942100" needs 7 bytes with its terminator.
        assert_eq!(
            extract(DENY_LINE, 7),
            (Extraction::Found, b"942100\0".to_vec())
        );
        assert_eq!(
            extract(DENY_LINE, 6),
            (Extraction::Malformed, b"\0ZZZZZ".to_vec())
        );
        // Bytes after the terminator are left untouched, as in C.
        assert_eq!(
            extract(DENY_LINE, 9),
            (Extraction::Found, b"942100\0ZZ".to_vec())
        );
    }

    #[test]
    fn record_framing_is_strict() {
        let record = &DENY_LINE[DENY_LINE.find("[file").unwrap_or(0)..];
        // The opener must start the message or follow a space.
        assert_eq!(extract(&format!("x{record}"), 16).0, Extraction::Malformed);
        assert_eq!(extract(&format!(" {record}"), 16).0, Extraction::Found);
        // Nothing may follow the record.
        assert_eq!(extract(&format!("{record} "), 16).0, Extraction::Malformed);
        assert_eq!(extract(&format!("{record}x"), 16).0, Extraction::Malformed);
        let mutate = |from: &str, to: &str| extract(&record.replacen(from, to, 1), 16).0;
        // Decimal fields: digits only, non-empty.
        assert_eq!(
            mutate("[line \"12\"]", "[line \"\"]"),
            Extraction::Malformed
        );
        assert_eq!(
            mutate("[line \"12\"]", "[line \"1a\"]"),
            Extraction::Malformed
        );
        assert_eq!(
            mutate("[id \"942100\"]", "[id \"94-2\"]"),
            Extraction::Malformed
        );
        assert_eq!(
            mutate("[severity \"2\"]", "[severity \"\"]"),
            Extraction::Malformed
        );
        // Escaped fields: only \xHH, no bare quote.
        assert_eq!(mutate("[rev \"\"]", "[rev \"\\x2a\"]"), Extraction::Found);
        assert_eq!(mutate("[rev \"\"]", "[rev \"\\n\"]"), Extraction::Malformed);
        assert_eq!(
            mutate("[rev \"\"]", "[rev \"\\x2\"]"),
            Extraction::Malformed
        );
        assert_eq!(
            mutate("[rev \"\"]", "[rev \"a\"b\"]"),
            Extraction::Malformed
        );
        assert_eq!(
            mutate("[tag \"OWASP_CRS\"]", "[tag \"a\\xg0\"]"),
            Extraction::Malformed
        );
        // Raw fields: a quote without ']' and a backslash are literal.
        assert_eq!(mutate("[msg \"XSS", "[msg \"\"XSS\\"), Extraction::Found);
        // Field order and names are fixed.
        assert_eq!(mutate("[rev \"\"] ", ""), Extraction::Malformed);
        assert_eq!(mutate("[ref ", "[reff "), Extraction::Malformed);
        assert_eq!(mutate("] [line", "]  [line"), Extraction::Malformed);
        // Non-printable value bytes are refused.
        assert_eq!(mutate("/search", "/se\u{7f}rch"), Extraction::Malformed);
        assert_eq!(mutate("/search", "/s\u{e9}"), Extraction::Malformed);
        // Tags are optional.
        let untagged = record
            .replace("[tag \"application-multi\"] ", "")
            .replace("[tag \"attack-xss\"] ", "")
            .replace("[tag \"OWASP_CRS\"] ", "");
        assert_eq!(extract(&untagged, 16).0, Extraction::Found);
        // The tail must be complete and appears at most once.
        let tail = " [hostname \"h\"] [uri \"/\"] [unique_id \"u\"]";
        assert_eq!(extract(&format!("{record}{tail}"), 16).0, Extraction::Found);
        assert_eq!(
            extract(&format!("{record}{tail}{tail}"), 16).0,
            Extraction::Malformed
        );
        assert_eq!(
            extract(&format!("{record} [hostname \"h\"] [uri \"/\"]"), 16).0,
            Extraction::Malformed
        );
        // A non-UTF-8 prefix is not parsed, like in C.
        let mut bytes = b"\xff\xfe ".to_vec();
        bytes.extend_from_slice(record.as_bytes());
        let mut out = [0u8; 16];
        assert_eq!(extract_from_message(&bytes, &mut out), Extraction::Found);
    }
}
