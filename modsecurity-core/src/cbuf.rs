// SPDX-License-Identifier: Apache-2.0
//! Internal helpers that reproduce C buffer semantics for ported writers.
//!
//! Not a port of a C module: these model `snprintf` into a caller buffer and
//! reading a NUL-terminated C string back out of a fixed buffer, so that
//! writers such as `runtime_report` and `connector_manifest` produce the
//! exact bytes the C code produces, including truncated output.

/// `snprintf(dst, dst.len(), "%s", text)`: write as much of `text` as fits
/// and always NUL-terminate a non-empty `dst`. Returns `true` when the text
/// did not fit (C: `written >= dst_size`).
pub(crate) fn snprintf(dst: &mut [u8], text: &[u8]) -> bool {
    let Some(capacity) = dst.len().checked_sub(1) else {
        return true;
    };
    let copied = text.len().min(capacity);
    dst[..copied].copy_from_slice(&text[..copied]);
    dst[copied] = 0;
    text.len() >= dst.len()
}

/// The C string held in `buffer`: the bytes before the first NUL (or the
/// whole buffer when it has none).
pub(crate) fn c_str(buffer: &[u8]) -> &[u8] {
    let end = buffer.iter().position(|&b| b == 0).unwrap_or(buffer.len());
    &buffer[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snprintf_matches_c() {
        let mut dst = [b'Z'; 6];
        assert!(!snprintf(&mut dst, b"abcd"));
        assert_eq!(&dst, b"abcd\0Z");
        let mut short = [b'Z'; 4];
        assert!(snprintf(&mut short, b"abcd"));
        assert_eq!(&short, b"abc\0");
        let mut exact = [b'Z'; 5];
        assert!(!snprintf(&mut exact, b"abcd"));
        assert_eq!(&exact, b"abcd\0");
        let mut empty: [u8; 0] = [];
        assert!(snprintf(&mut empty, b"x"));
    }

    #[test]
    fn c_str_stops_at_the_first_nul() {
        assert_eq!(c_str(b"ab\0cd"), b"ab");
        assert_eq!(c_str(b"abc"), b"abc");
    }
}
