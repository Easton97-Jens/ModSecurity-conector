// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/runtime_paths.c` and
//! `common/include/msconnector/runtime_paths.h`.
//!
//! Lexical join of a runtime root and a relative artifact name. No file
//! system access.
//!
//! C writes into a caller buffer of `out_len` bytes and returns 0 when the
//! result does not fit, leaving the truncated text in the buffer. The Rust
//! port takes the same capacity and returns `None` in that case; it never
//! returns partial output (intended deviation: a truncated path must not be
//! usable by accident).
//!
//! Crate NUL policy: a `root` or `name` with an interior NUL byte is
//! rejected (C would join only the part before the NUL).

use crate::path_policy;

/// `msconnector_runtime_path_join`: `root` + `/` + `name`, without the `/`
/// when `root` already ends with `/` or `\`.
///
/// Returns `None` (C return 0) when `root` or `name` is missing or empty,
/// when `name` is absolute or contains a `..` segment, when the joined path
/// plus its NUL terminator does not fit `out_len` bytes, or when an input
/// contains a NUL byte.
#[must_use]
pub fn join(root: Option<&str>, name: Option<&str>, out_len: usize) -> Option<String> {
    let (root, name) = (root?, name?);
    if root.is_empty() || name.is_empty() || out_len == 0 {
        return None;
    }
    if root.contains('\0') || name.contains('\0') {
        return None;
    }
    if path_policy::is_absolute(Some(name)) || path_policy::has_parent_reference(Some(name)) {
        return None;
    }
    let separator = if root.ends_with('/') || root.ends_with('\\') {
        ""
    } else {
        "/"
    };
    let joined = format!("{root}{separator}{name}");
    // C: `written >= out_len` means the NUL terminator does not fit.
    if joined.len() >= out_len {
        return None;
    }
    Some(joined)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_with_a_single_separator() {
        assert_eq!(
            join(Some("/run"), Some("result.json"), 64).as_deref(),
            Some("/run/result.json")
        );
        assert_eq!(
            join(Some("/run/"), Some("result.json"), 64).as_deref(),
            Some("/run/result.json")
        );
        assert_eq!(
            join(Some("C:\\run\\"), Some("a.log"), 64).as_deref(),
            Some("C:\\run\\a.log")
        );
        assert_eq!(
            join(Some("rel"), Some("sub/a.log"), 64).as_deref(),
            Some("rel/sub/a.log")
        );
    }

    #[test]
    fn rejects_unsafe_or_missing_parts() {
        assert_eq!(join(None, Some("a"), 64), None);
        assert_eq!(join(Some("/run"), None, 64), None);
        assert_eq!(join(Some(""), Some("a"), 64), None);
        assert_eq!(join(Some("/run"), Some(""), 64), None);
        assert_eq!(join(Some("/run"), Some("/etc/passwd"), 64), None);
        assert_eq!(join(Some("/run"), Some("C:\\x"), 64), None);
        assert_eq!(join(Some("/run"), Some("../x"), 64), None);
        assert_eq!(join(Some("/run"), Some("a/../../x"), 64), None);
        assert_eq!(join(Some("/run"), Some("a\\..\\x"), 64), None);
        assert_eq!(join(Some("/run"), Some("a"), 0), None);
    }

    #[test]
    fn capacity_includes_the_terminator() {
        // "/r/a" is 4 bytes and needs 5 with the NUL terminator.
        assert_eq!(join(Some("/r"), Some("a"), 5).as_deref(), Some("/r/a"));
        assert_eq!(join(Some("/r"), Some("a"), 4), None);
    }

    #[test]
    fn interior_nul_is_rejected() {
        // Intended deviation: C would join only the part before the NUL.
        assert_eq!(join(Some("/run\0x"), Some("a"), 64), None);
        assert_eq!(join(Some("/run"), Some("a\0/../x"), 64), None);
    }
}
