// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/log_sanitize.c` and
//! `common/include/msconnector/log_sanitize.h`.
//!
//! Log-line sanitizing and body redaction into caller buffers. C's
//! `dst`/`dst_size` pair maps to `dst: &mut [u8]` (a C NULL `dst` maps to an
//! empty slice); the C return value and the `truncated` out flag map to
//! [`SanitizeOutcome`]. Like C, both functions write the NUL terminator, so a
//! non-empty `dst` is always a valid C string afterwards.

use std::io::Write;

/// Outcome of [`sanitize_message`] and [`redact_body_snippet`],
/// mirroring the C return value and the `truncated` out flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SanitizeOutcome {
    /// C return value: the full output length without the NUL terminator,
    /// counted even for bytes that did not fit `dst`.
    pub length: usize,
    /// C `truncated` out flag.
    pub truncated: bool,
}

/// `sanitized_char`: control bytes (`< 0x20` and `0x7f`) become a space;
/// every other byte, including bytes `>= 0x80`, passes through raw.
const fn sanitized_char(value: u8) -> u8 {
    if value < 32 || value == 127 {
        b' '
    } else {
        value
    }
}

/// `msconnector_sanitize_log_message`.
///
/// C semantics preserved:
/// - `dst[0]` is set to NUL first, so a `None` source leaves an empty
///   string and returns length 0, not truncated;
/// - each source byte is sanitized and stored while it fits before the NUL
///   slot (`dst.len() - 1` bytes); every byte that does not fit sets
///   `truncated`, and the returned length is always the source length;
/// - the NUL terminator follows the stored bytes.
#[must_use]
pub fn sanitize_message(src: Option<&[u8]>, dst: &mut [u8]) -> SanitizeOutcome {
    let mut truncated = false;
    if let Some(first) = dst.first_mut() {
        *first = 0;
    }
    let Some(src) = src else {
        return SanitizeOutcome {
            length: 0,
            truncated,
        };
    };

    let mut written: usize = 0;
    for &byte in src {
        let out = sanitized_char(byte);
        if !dst.is_empty() && written + 1 < dst.len() {
            dst[written] = out;
        } else {
            truncated = true;
        }
        written += 1;
    }
    if let Some(last) = dst.len().checked_sub(1) {
        dst[written.min(last)] = 0;
    }
    SanitizeOutcome {
        length: written,
        truncated,
    }
}

/// `char marker[64]` in `msconnector_redact_body_snippet`.
const MARKER_LEN: usize = 64;

/// `msconnector_redact_body_snippet`: writes `[redacted body: <n> bytes]`
/// into `dst`, where `<n>` is `body_size` in decimal.
///
/// C ignores the body pointer and never reads the body, so the Rust port
/// takes only its size. C semantics preserved (`snprintf` contract):
/// - `dst[0]` is set to NUL first;
/// - the marker is copied up to `dst.len() - 1` bytes and NUL-terminated;
/// - the returned length is the full marker length;
/// - `truncated` is set when `dst` is empty or the marker does not fit
///   before the NUL slot.
///
/// Adapter contract: C reports `truncated` only from `dst_size`, so a C NULL
/// `dst` with a large `dst_size` reports no truncation although nothing was
/// written. An empty Rust slice reports truncation; an adapter that maps a
/// NULL `dst` to an empty slice must not rely on the C result there.
#[must_use]
pub fn redact_body_snippet(body_size: usize, dst: &mut [u8]) -> SanitizeOutcome {
    if let Some(first) = dst.first_mut() {
        *first = 0;
    }

    let mut marker = [0u8; MARKER_LEN];
    let mut cursor = &mut marker[..];
    // C: `snprintf(...) < 0` returns 0. The longest marker (20-digit size) is
    // 43 bytes, so this write cannot fail; the branch mirrors C.
    if write!(cursor, "[redacted body: {body_size} bytes]").is_err() {
        return SanitizeOutcome {
            length: 0,
            truncated: false,
        };
    }
    let length = MARKER_LEN - cursor.len();

    if let Some(last) = dst.len().checked_sub(1) {
        let copy = length.min(last);
        dst[..copy].copy_from_slice(&marker[..copy]);
        dst[copy] = 0;
    }
    SanitizeOutcome {
        length,
        truncated: dst.is_empty() || length >= dst.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_bytes_become_spaces() {
        let mut dst = [b'Z'; 16];
        let outcome = sanitize_message(Some(b"a\x01b\n\x7f\x80\xffc"), &mut dst);
        assert_eq!(
            outcome,
            SanitizeOutcome {
                length: 8,
                truncated: false
            }
        );
        assert_eq!(&dst[..9], b"a b  \x80\xffc\0");
        assert_eq!(&dst[9..], b"ZZZZZZZ");
    }

    #[test]
    fn every_byte_maps_like_c() {
        for byte in 0..=u8::MAX {
            let mut dst = [b'Z'; 2];
            let outcome = sanitize_message(Some(&[byte]), &mut dst);
            assert_eq!(outcome.length, 1);
            assert!(!outcome.truncated);
            let expected = if byte < 0x20 || byte == 0x7f {
                b' '
            } else {
                byte
            };
            assert_eq!(dst, [expected, 0]);
        }
    }

    #[test]
    fn truncation_counts_every_source_byte() {
        let mut dst = [b'Z'; 4];
        let outcome = sanitize_message(Some(b"abcdef"), &mut dst);
        assert_eq!(
            outcome,
            SanitizeOutcome {
                length: 6,
                truncated: true
            }
        );
        assert_eq!(&dst, b"abc\0");

        let mut exact = [b'Z'; 4];
        let outcome = sanitize_message(Some(b"abc"), &mut exact);
        assert!(!outcome.truncated);
        assert_eq!(&exact, b"abc\0");

        let mut empty: [u8; 0] = [];
        let outcome = sanitize_message(Some(b"abc"), &mut empty);
        assert_eq!(
            outcome,
            SanitizeOutcome {
                length: 3,
                truncated: true
            }
        );

        let outcome = sanitize_message(Some(b""), &mut empty);
        assert_eq!(
            outcome,
            SanitizeOutcome {
                length: 0,
                truncated: false
            }
        );
    }

    #[test]
    fn null_source_leaves_an_empty_string() {
        let mut dst = *b"ZZZ";
        let outcome = sanitize_message(None, &mut dst);
        assert_eq!(
            outcome,
            SanitizeOutcome {
                length: 0,
                truncated: false
            }
        );
        assert_eq!(&dst, b"\0ZZ");
    }

    #[test]
    fn body_snippet_writes_the_marker() {
        let mut dst = [b'Z'; 40];
        let outcome = redact_body_snippet(1234, &mut dst);
        assert_eq!(
            outcome,
            SanitizeOutcome {
                length: 27,
                truncated: false
            }
        );
        assert_eq!(&dst[..28], b"[redacted body: 1234 bytes]\0");
        assert_eq!(&dst[28..], b"ZZZZZZZZZZZZ");

        let mut dst = [b'Z'; 64];
        let outcome = redact_body_snippet(usize::MAX, &mut dst);
        let expected = format!("[redacted body: {} bytes]\0", usize::MAX);
        assert_eq!(outcome.length, expected.len() - 1);
        assert_eq!(&dst[..expected.len()], expected.as_bytes());
    }

    #[test]
    fn body_snippet_truncates_like_snprintf() {
        // "[redacted body: 0 bytes]" is 24 bytes.
        let mut exact = [b'Z'; 25];
        let outcome = redact_body_snippet(0, &mut exact);
        assert_eq!(
            outcome,
            SanitizeOutcome {
                length: 24,
                truncated: false
            }
        );
        assert_eq!(&exact, b"[redacted body: 0 bytes]\0");

        let mut short = [b'Z'; 24];
        let outcome = redact_body_snippet(0, &mut short);
        assert_eq!(
            outcome,
            SanitizeOutcome {
                length: 24,
                truncated: true
            }
        );
        assert_eq!(&short, b"[redacted body: 0 bytes\0");

        let mut one = [b'Z'; 1];
        assert!(redact_body_snippet(0, &mut one).truncated);
        assert_eq!(one, [0]);

        let mut empty: [u8; 0] = [];
        assert_eq!(
            redact_body_snippet(7, &mut empty),
            SanitizeOutcome {
                length: 24,
                truncated: true
            }
        );
    }
}
