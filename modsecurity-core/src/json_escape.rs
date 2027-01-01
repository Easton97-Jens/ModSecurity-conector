// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/json_escape.c` and
//! `common/include/msconnector/json_escape.h`.
//!
//! Deterministic JSON string escaping. Valid UTF-8 is retained; malformed
//! bytes are emitted as `\u00XX` escapes so the result remains valid UTF-8
//! JSON. A C NULL source maps to `None` and is treated as an empty string.
//!
//! C semantics preserved:
//! - `"`, `\` and the control bytes `\n`, `\r`, `\t` get two-byte escapes;
//!   every other byte below `0x20` becomes `\u00xx` with lowercase hex; DEL
//!   (`0x7f`) and every other ASCII byte pass through raw;
//! - UTF-8 validation is strict: no overlong forms, no surrogates
//!   (`U+D800`..`U+DFFF`), nothing above `U+10FFFF`; each byte that does not
//!   start a valid sequence is escaped as `\u00xx` on its own (a JSON
//!   decoder reads that escape as the code point `U+00XX`, not as the raw
//!   byte);
//! - the escape functions follow the `snprintf` contract: the return value is
//!   the full escaped length (saturating at `usize::MAX`) even when `dst` is
//!   too small, and a non-empty `dst` is always NUL-terminated;
//! - every escape and every UTF-8 sequence is written all-or-nothing. When
//!   one does not fit, C writes a NUL at the current position and leaves
//!   the rest of `dst` untouched except for a final NUL in its last slot.
//!
//! C's `dst`/`dst_size` pair maps to `dst: &mut [u8]`; a C NULL `dst` maps to
//! an empty slice, which C treats like `dst_size == 0`.

/// Lowercase hex digits used by `append_json_byte_escape`.
const HEX: &[u8; 16] = b"0123456789abcdef";

/// The C `dst`/`dst_size`/`position` triple shared by the `append_*`
/// helpers.
struct Sink<'a> {
    dst: &'a mut [u8],
    position: usize,
}

impl Sink<'_> {
    /// `terminate_at_current`.
    fn terminate_at_current(&mut self) {
        if let Some(last) = self.dst.len().checked_sub(1) {
            self.dst[self.position.min(last)] = 0;
        }
    }

    /// `append_json_char`.
    fn append_char(&mut self, value: u8) {
        if !self.dst.is_empty() && self.position < self.dst.len() - 1 {
            self.dst[self.position] = value;
        } else {
            self.terminate_at_current();
        }
        self.position = self.position.saturating_add(1);
    }

    /// `append_json_bytes`: all-or-nothing copy of `value`.
    fn append_bytes(&mut self, value: &[u8]) {
        // C also checks `position + value_size < dst_size`, which the second
        // condition already implies.
        if !self.dst.is_empty()
            && self.position < self.dst.len()
            && value.len() <= self.dst.len() - 1 - self.position
        {
            self.dst[self.position..self.position + value.len()].copy_from_slice(value);
        } else {
            self.terminate_at_current();
        }
        self.position = self.position.saturating_add(value.len());
    }

    /// `append_json_escape_sequence`.
    fn append_escape_sequence(&mut self, escape: u8) {
        self.append_bytes(&[b'\\', escape]);
    }

    /// `append_json_byte_escape`.
    fn append_byte_escape(&mut self, value: u8) {
        self.append_bytes(&[
            b'\\',
            b'u',
            b'0',
            b'0',
            HEX[usize::from(value >> 4)],
            HEX[usize::from(value & 0x0f)],
        ]);
    }
}

/// `utf8_continuation`.
const fn utf8_continuation(value: u8) -> bool {
    matches!(value, 0x80..=0xbf)
}

/// `valid_utf8_three_byte_sequence`.
fn valid_utf8_three_byte_sequence(value: &[u8]) -> bool {
    if value.len() < 3 || !utf8_continuation(value[2]) {
        return false;
    }
    match value[0] {
        0xe0 => matches!(value[1], 0xa0..=0xbf),
        0xed => matches!(value[1], 0x80..=0x9f),
        0xe1..=0xef => utf8_continuation(value[1]),
        _ => false,
    }
}

/// `valid_utf8_four_byte_sequence`.
fn valid_utf8_four_byte_sequence(value: &[u8]) -> bool {
    if value.len() < 4 || !utf8_continuation(value[2]) || !utf8_continuation(value[3]) {
        return false;
    }
    match value[0] {
        0xf0 => matches!(value[1], 0x90..=0xbf),
        0xf4 => matches!(value[1], 0x80..=0x8f),
        0xf1..=0xf3 => utf8_continuation(value[1]),
        _ => false,
    }
}

/// `valid_utf8_sequence_size`: length of the valid multi-byte sequence at
/// the start of `value`, or 0. ASCII bytes also report 0, as in C.
fn valid_utf8_sequence_size(value: &[u8]) -> usize {
    match value.first() {
        Some(0xc2..=0xdf) => {
            if value.len() >= 2 && utf8_continuation(value[1]) {
                2
            } else {
                0
            }
        }
        Some(0xe0..=0xef) => {
            if valid_utf8_three_byte_sequence(value) {
                3
            } else {
                0
            }
        }
        Some(0xf0..=0xf4) if valid_utf8_four_byte_sequence(value) => 4,
        _ => 0,
    }
}

/// `msconnector_json_utf8_is_valid_n`: true only when `src` is valid UTF-8.
///
/// `None` (C `src == NULL, src_size == 0`) is valid. Adapter contract: C
/// returns false for a NULL `src` with a non-zero `src_size`; a slice always
/// carries its own length, so an adapter must map that C case to `false`
/// itself instead of passing `None`.
#[must_use]
pub fn utf8_is_valid_n(src: Option<&[u8]>) -> bool {
    let Some(bytes) = src else {
        return true;
    };
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] < 0x80 {
            index += 1;
            continue;
        }
        let sequence_size = valid_utf8_sequence_size(&bytes[index..]);
        if sequence_size == 0 {
            return false;
        }
        index += sequence_size;
    }
    true
}

/// `append_json_default_value`: emits the byte at the start of `bytes` (or
/// the valid UTF-8 sequence it starts) and returns how many source bytes it
/// consumed.
fn append_default_value(bytes: &[u8], sink: &mut Sink) -> usize {
    let value = bytes[0];
    let sequence_size = valid_utf8_sequence_size(bytes);

    if value < 0x20 {
        sink.append_byte_escape(value);
        return 1;
    }
    if value < 0x80 {
        sink.append_char(value);
        return 1;
    }
    if sequence_size == 0 {
        sink.append_byte_escape(value);
        return 1;
    }
    sink.append_bytes(&bytes[..sequence_size]);
    sequence_size
}

/// `msconnector_json_escape_n`: escapes `src` into `dst` and returns the
/// full escaped length (without the NUL terminator).
///
/// `snprintf` contract: the return value does not depend on `dst`; the
/// output is complete only when the return value is below `dst.len()`.
/// Escaping into an empty `dst` measures the output without writing.
#[must_use]
pub fn escape_n(src: Option<&[u8]>, dst: &mut [u8]) -> usize {
    let bytes = src.unwrap_or_default();
    let mut sink = Sink { dst, position: 0 };
    let mut index = 0;

    while index < bytes.len() {
        match bytes[index] {
            b'"' => sink.append_escape_sequence(b'"'),
            b'\\' => sink.append_escape_sequence(b'\\'),
            b'\n' => sink.append_escape_sequence(b'n'),
            b'\r' => sink.append_escape_sequence(b'r'),
            b'\t' => sink.append_escape_sequence(b't'),
            _ => index += append_default_value(&bytes[index..], &mut sink) - 1,
        }
        index += 1;
    }

    sink.terminate_at_current();
    sink.position
}

/// `msconnector_json_escape`: [`escape_n`] for a C string.
///
/// As C measures `src` with `strlen`, only the bytes before the first NUL
/// are escaped; a NUL byte and everything after it are ignored.
#[must_use]
pub fn escape(src: Option<&[u8]>, dst: &mut [u8]) -> usize {
    let c_str = src.map(|bytes| {
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        &bytes[..end]
    });
    escape_n(c_str, dst)
}

/// Rust addition (no C counterpart): escapes all of `src` into a new
/// `String`, using the same rules as [`escape_n`]. NUL bytes are escaped as
/// `\u0000`, as `escape_n` does.
#[must_use]
pub fn escape_to_string(src: &[u8]) -> String {
    let len = escape_n(Some(src), &mut []);
    let mut buffer = vec![0u8; len.saturating_add(1)];
    let written = escape_n(Some(src), &mut buffer);
    buffer.truncate(written);
    // The output is ASCII escapes plus validated UTF-8 sequences, so the
    // conversion cannot fail; the lossy path only avoids a panic.
    String::from_utf8(buffer)
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Escapes into a buffer prefilled with `Z` so stale bytes stay visible.
    fn escaped(src: &[u8], dst_len: usize) -> (usize, Vec<u8>) {
        let mut dst = vec![b'Z'; dst_len];
        let len = escape_n(Some(src), &mut dst);
        (len, dst)
    }

    #[test]
    fn short_escapes_match_c() {
        let (len, dst) = escaped(b"a\"b\\c\nd\re\tf", 32);
        assert_eq!(len, 16);
        assert_eq!(&dst[..17], b"a\\\"b\\\\c\\nd\\re\\tf\0");
    }

    #[test]
    fn other_controls_use_lowercase_unicode_escapes() {
        let (len, dst) = escaped(b"\x00\x01\x08\x0c\x1b\x1f", 64);
        assert_eq!(len, 36);
        assert_eq!(&dst[..37], b"\\u0000\\u0001\\u0008\\u000c\\u001b\\u001f\0");
    }

    #[test]
    fn printable_ascii_and_del_pass_through() {
        let (len, dst) = escaped(b" ~\x7f/", 8);
        assert_eq!(len, 4);
        assert_eq!(&dst[..5], b" ~\x7f/\0");
    }

    #[test]
    fn valid_utf8_is_retained() {
        let text = "ä€😀\u{10ffff}".as_bytes();
        let (len, dst) = escaped(text, 32);
        assert_eq!(len, text.len());
        assert_eq!(&dst[..len], text);
        assert_eq!(dst[len], 0);
    }

    #[test]
    fn invalid_utf8_bytes_are_escaped_one_by_one() {
        // Lone continuation, overlong 2-byte, overlong 3-byte, surrogate,
        // above U+10FFFF, truncated sequence, invalid lead bytes.
        let cases: [(&[u8], &[u8]); 7] = [
            (b"\x80", b"\\u0080"),
            (b"\xc0\xaf", b"\\u00c0\\u00af"),
            (b"\xe0\x80\xaf", b"\\u00e0\\u0080\\u00af"),
            (b"\xed\xa0\x80", b"\\u00ed\\u00a0\\u0080"),
            (b"\xf4\x90\x80\x80", b"\\u00f4\\u0090\\u0080\\u0080"),
            (b"\xe2\x82", b"\\u00e2\\u0082"),
            (b"\xf5\xff", b"\\u00f5\\u00ff"),
        ];
        for (src, expected) in cases {
            assert_eq!(escape_to_string(src).as_bytes(), expected);
            assert!(!utf8_is_valid_n(Some(src)));
        }
        // A valid sequence right after an invalid byte is kept.
        assert_eq!(escape_to_string(b"\xff\xc3\xa4"), "\\u00ffä");
    }

    #[test]
    fn utf8_validation_matches_c() {
        assert!(utf8_is_valid_n(None));
        assert!(utf8_is_valid_n(Some(b"")));
        assert!(utf8_is_valid_n(Some(b"plain \x00 ascii \x7f")));
        assert!(utf8_is_valid_n(Some("ä€😀".as_bytes())));
        assert!(utf8_is_valid_n(Some(b"\xed\x9f\xbf"))); // U+D7FF
        assert!(utf8_is_valid_n(Some(b"\xee\x80\x80"))); // U+E000
        assert!(utf8_is_valid_n(Some(b"\xf4\x8f\xbf\xbf"))); // U+10FFFF
        assert!(!utf8_is_valid_n(Some(b"\xc1\xbf")));
        assert!(!utf8_is_valid_n(Some(b"\xf0\x8f\xbf\xbf")));
        assert!(!utf8_is_valid_n(Some(b"ok\xc3")));
    }

    #[test]
    fn truncation_keeps_snprintf_length_and_terminates() {
        let (len, dst) = escaped(b"abcdef", 4);
        assert_eq!(len, 6);
        assert_eq!(&dst, b"abc\0");

        let (len, dst) = escaped(b"abc", 0);
        assert_eq!(len, 3);
        assert!(dst.is_empty());

        let (len, dst) = escaped(b"abc", 1);
        assert_eq!(len, 3);
        assert_eq!(&dst, b"\0");
    }

    #[test]
    fn escapes_are_all_or_nothing() {
        // Expected bytes come from the C reference: the escape that does not
        // fit gets a NUL at its start, the last slot gets the final NUL and
        // the bytes in between stay untouched.
        let (len, dst) = escaped(b"ab\x01", 6);
        assert_eq!(len, 8);
        assert_eq!(&dst, b"ab\0ZZ\0");

        let (len, dst) = escaped(b"a\"", 3);
        assert_eq!(len, 3);
        assert_eq!(&dst, b"a\0\0");

        let (len, dst) = escaped("a€b".as_bytes(), 4);
        assert_eq!(len, 5);
        assert_eq!(&dst, b"a\0Z\0");

        let (len, dst) = escaped("a€b".as_bytes(), 5);
        assert_eq!(len, 5);
        assert_eq!(&dst, b"a\xe2\x82\xac\0");
    }

    #[test]
    fn null_source_is_empty() {
        let mut dst = *b"ZZ";
        assert_eq!(escape_n(None, &mut dst), 0);
        assert_eq!(&dst, b"\0Z");
        let mut dst = *b"ZZ";
        assert_eq!(escape(None, &mut dst), 0);
        assert_eq!(&dst, b"\0Z");
    }

    #[test]
    fn c_string_variant_stops_at_nul() {
        let mut dst = [b'Z'; 8];
        assert_eq!(escape(Some(b"a\"\0b"), &mut dst), 3);
        assert_eq!(&dst, b"a\\\"\0ZZZZ");

        let mut dst = [b'Z'; 16];
        assert_eq!(escape_n(Some(b"a\"\0b"), &mut dst), 10);
        assert_eq!(&dst[..11], b"a\\\"\\u0000b\0");
    }

    #[test]
    fn escape_to_string_returns_the_full_escape() {
        assert_eq!(escape_to_string(b""), "");
        assert_eq!(escape_to_string(b"say \"hi\"\n"), "say \\\"hi\\\"\\n");
        assert_eq!(escape_to_string(b"nul\0"), "nul\\u0000");
        assert_eq!(escape_to_string("ü\x7f".as_bytes()), "ü\x7f");
    }

    #[test]
    fn framework_original_utf8_smoke_escape_vectors() {
        let invalid_utf8 = [b'o', b'k', 0x80, 0xc0, 0xaf, 0];
        let valid_utf8 = [b'o', b'k', 0xc3, 0xa4, 0];
        let embedded_nul = [b'a', 0, b'b'];
        let mut escaped = [b'Z'; 128];

        // U0.1
        assert!(!utf8_is_valid_n(Some(&invalid_utf8[..5])));
        // U0.2
        assert!(utf8_is_valid_n(Some(&valid_utf8[..4])));
        let length = escape(Some(&invalid_utf8), &mut escaped);
        // U0.3
        assert_eq!(crate::cbuf::c_str(&escaped), b"ok\\u0080\\u00c0\\u00af");
        assert_eq!(escaped[length], 0, "C string terminator");
        escaped.fill(b'Z');
        let length = escape(Some(&valid_utf8), &mut escaped);
        // U0.4
        assert_eq!(crate::cbuf::c_str(&escaped), &valid_utf8[..4]);
        assert_eq!(escaped[length], 0, "C string terminator");
        escaped.fill(b'Z');
        let length = escape_n(Some(&embedded_nul), &mut escaped);
        // U0.5
        assert_eq!(crate::cbuf::c_str(&escaped), b"a\\u0000b");
        assert_eq!(escaped[length], 0, "explicit-length output terminator");
    }
}
