// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/path_policy.c` and
//! `common/include/msconnector/path_policy.h`.
//!
//! Conservative, purely lexical path helpers for generated artifacts. They
//! never touch the file system, and no repository root policy is enforced
//! here. A C NULL path maps to `None`.
//!
//! C string semantics preserved: C reads a path only up to its first NUL
//! byte, so a NUL inside a Rust `&str` ends the path here as well. For
//! example `"\0abc"` is empty and `"logs\0/../x"` has no parent reference.
//! Character classes are the C-locale ones (ASCII only).
//!
//! Crate NUL policy: most modules reject an interior NUL where C would stop
//! at it. These predicates keep the C answer on purpose, because they only
//! classify a path; a path that contains a NUL can never be used: the file
//! system (`std::fs`) and every C boundary (`CString::new`) refuse it.
//! Callers that build or open paths therefore fail closed at that boundary.
//!
//! Adapter note: the functions take `&str`. A C path that is not valid UTF-8
//! can be converted with `String::from_utf8_lossy` without changing any
//! result, because a replacement character is never a separator, a `.`, a
//! `:` or an ASCII letter.

/// The bytes C sees: everything before the first NUL (`strlen`).
fn c_str(path: &str) -> &[u8] {
    let bytes = path.as_bytes();
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    &bytes[..end]
}

/// `msconnector_path_is_empty`: `None` or a path without bytes.
#[must_use]
pub fn is_empty(path: Option<&str>) -> bool {
    path.is_none_or(|path| c_str(path).is_empty())
}

/// `has_drive_absolute_prefix`: `X:/` or `X:\` with an ASCII letter `X`.
fn has_drive_absolute_prefix(path: &[u8]) -> bool {
    path.len() >= 3
        && path[0].is_ascii_alphabetic()
        && path[1] == b':'
        && (path[2] == b'/' || path[2] == b'\\')
}

/// `msconnector_path_is_absolute`: a leading `/` or `\`, or a drive prefix
/// `X:/` or `X:\`. `None` is not absolute. A bare drive (`C:`) or a
/// drive-relative path (`C:dir`) is not absolute.
#[must_use]
pub fn is_absolute(path: Option<&str>) -> bool {
    path.is_some_and(|path| {
        let bytes = c_str(path);
        matches!(bytes.first(), Some(b'/' | b'\\')) || has_drive_absolute_prefix(bytes)
    })
}

/// `is_path_separator`.
const fn is_path_separator(value: u8) -> bool {
    value == b'/' || value == b'\\'
}

/// `msconnector_path_has_parent_reference`: some segment, split on both `/`
/// and `\`, is exactly `..`. `None` has no parent reference.
#[must_use]
pub fn has_parent_reference(path: Option<&str>) -> bool {
    path.is_some_and(|path| {
        c_str(path)
            .split(|&b| is_path_separator(b))
            .any(|segment| segment == b"..")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_matches_c() {
        assert!(is_empty(None));
        assert!(is_empty(Some("")));
        assert!(is_empty(Some("\0abc")));
        assert!(!is_empty(Some("a")));
        assert!(!is_empty(Some(" ")));
        assert!(!is_empty(Some("/")));
    }

    #[test]
    fn absolute_matches_c() {
        assert!(is_absolute(Some("/var/log")));
        assert!(is_absolute(Some("/")));
        assert!(is_absolute(Some("\\share")));
        assert!(is_absolute(Some("C:/x")));
        assert!(is_absolute(Some("c:\\x")));
        assert!(is_absolute(Some("z:/")));
        assert!(!is_absolute(None));
        assert!(!is_absolute(Some("")));
        assert!(!is_absolute(Some("relative/path")));
        assert!(!is_absolute(Some("C:")));
        assert!(!is_absolute(Some("C:dir")));
        assert!(!is_absolute(Some("1:/x")));
        assert!(!is_absolute(Some(":/x")));
        assert!(!is_absolute(Some("CC:/x")));
        assert!(!is_absolute(Some("ä:/x")));
        assert!(!is_absolute(Some(" /x")));
        assert!(!is_absolute(Some("\0/x")));
        assert!(!is_absolute(Some("C:\0/")));
    }

    #[test]
    fn parent_reference_matches_c() {
        assert!(has_parent_reference(Some("..")));
        assert!(has_parent_reference(Some("../x")));
        assert!(has_parent_reference(Some("a/../b")));
        assert!(has_parent_reference(Some("a/..")));
        assert!(has_parent_reference(Some("a\\..\\b")));
        assert!(has_parent_reference(Some("a/..\\b")));
        assert!(has_parent_reference(Some("/..")));
        assert!(has_parent_reference(Some("C:\\..")));
        assert!(!has_parent_reference(None));
        assert!(!has_parent_reference(Some("")));
        assert!(!has_parent_reference(Some(".")));
        assert!(!has_parent_reference(Some("...")));
        assert!(!has_parent_reference(Some("..a")));
        assert!(!has_parent_reference(Some("a..")));
        assert!(!has_parent_reference(Some("a/.../b")));
        assert!(!has_parent_reference(Some("a/.. /b")));
        assert!(!has_parent_reference(Some("a//b/")));
        // C stops at the first NUL.
        assert!(!has_parent_reference(Some("logs\0/../x")));
        assert!(has_parent_reference(Some("..\0x")));
    }
}
