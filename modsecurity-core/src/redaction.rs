// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/redaction.c` and
//! `common/include/msconnector/redaction.h`.
//!
//! Simple redaction helpers. Connectors remain responsible for not passing
//! sensitive payloads.

/// The redaction marker returned by `msconnector_redacted_string`.
pub const REDACTED: &str = "[redacted]";

/// `msconnector_redacted_string`.
#[must_use]
pub const fn redacted_string() -> &'static str {
    REDACTED
}

/// `msconnector_redact_copy`: copies the redaction marker into `dst` and
/// returns the marker length (always 10).
///
/// C ignores its `src` argument, so the Rust port does not take one. C
/// semantics preserved: the marker is copied up to `dst.len() - 1` bytes and
/// NUL-terminated; an empty `dst` (C NULL or size 0) is left untouched. There
/// is no truncation flag; truncation shows only as a return value of at
/// least `dst.len()`.
#[must_use]
pub fn redact_copy(dst: &mut [u8]) -> usize {
    let marker = REDACTED.as_bytes();
    if let Some(last) = dst.len().checked_sub(1) {
        let copy = marker.len().min(last);
        dst[..copy].copy_from_slice(&marker[..copy]);
        dst[copy] = 0;
    }
    marker.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_matches_c() {
        assert_eq!(redacted_string(), "[redacted]");
        assert_eq!(REDACTED.len(), 10);
    }

    #[test]
    fn copy_fits_and_terminates() {
        let mut dst = [b'Z'; 16];
        assert_eq!(redact_copy(&mut dst), 10);
        assert_eq!(&dst[..11], b"[redacted]\0");
        assert_eq!(&dst[11..], b"ZZZZZ");

        let mut exact = [b'Z'; 11];
        assert_eq!(redact_copy(&mut exact), 10);
        assert_eq!(&exact, b"[redacted]\0");
    }

    #[test]
    fn copy_truncates_and_still_returns_ten() {
        let mut short = [b'Z'; 10];
        assert_eq!(redact_copy(&mut short), 10);
        assert_eq!(&short, b"[redacted\0");

        let mut tiny = [b'Z'; 4];
        assert_eq!(redact_copy(&mut tiny), 10);
        assert_eq!(&tiny, b"[re\0");

        let mut one = [b'Z'; 1];
        assert_eq!(redact_copy(&mut one), 10);
        assert_eq!(one, [0]);

        let mut empty: [u8; 0] = [];
        assert_eq!(redact_copy(&mut empty), 10);
    }
}
