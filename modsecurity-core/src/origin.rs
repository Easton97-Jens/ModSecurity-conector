// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/origin.c` and `common/include/msconnector/origin.h`.
//!
//! Build-origin metadata: six borrowed strings describing where a component
//! comes from. C's nullable `const char *` fields map to `Option<&str>`.
//! The unused C++ wrapper `origin.hpp` has no Rust counterpart.

/// `msconnector_origin` as a borrowed view.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Origin<'a> {
    /// C `component`.
    pub component: Option<&'a str>,
    /// C `source_repository`.
    pub source_repository: Option<&'a str>,
    /// C `source_branch`.
    pub source_branch: Option<&'a str>,
    /// C `source_commit`.
    pub source_commit: Option<&'a str>,
    /// C `source_describe`.
    pub source_describe: Option<&'a str>,
    /// C `license`.
    pub license: Option<&'a str>,
}

/// `msconnector_origin_make`: stores the six fields as given.
#[must_use]
pub const fn make<'a>(
    component: Option<&'a str>,
    source_repository: Option<&'a str>,
    source_branch: Option<&'a str>,
    source_commit: Option<&'a str>,
    source_describe: Option<&'a str>,
    license: Option<&'a str>,
) -> Origin<'a> {
    Origin {
        component,
        source_repository,
        source_branch,
        source_commit,
        source_describe,
        license,
    }
}

/// `field_is_empty`: `None`, `""`, or (as C reads only up to the first NUL)
/// a string that starts with a NUL byte.
fn field_is_empty(field: Option<&str>) -> bool {
    field.is_none_or(|field| field.as_bytes().first().is_none_or(|&b| b == 0))
}

/// `msconnector_origin_is_empty`: true for a missing origin (C NULL) or
/// when every field is empty.
#[must_use]
pub fn is_empty(origin: Option<&Origin>) -> bool {
    origin.is_none_or(|origin| {
        field_is_empty(origin.component)
            && field_is_empty(origin.source_repository)
            && field_is_empty(origin.source_branch)
            && field_is_empty(origin.source_commit)
            && field_is_empty(origin.source_describe)
            && field_is_empty(origin.license)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn make_stores_fields_in_order() {
        let origin = make(
            Some("nginx"),
            Some("https://example.invalid/repo.git"),
            Some("main"),
            Some("0123abc"),
            Some("v1.0.0-3-g0123abc"),
            Some("Apache-2.0"),
        );
        assert_eq!(origin.component, Some("nginx"));
        assert_eq!(
            origin.source_repository,
            Some("https://example.invalid/repo.git")
        );
        assert_eq!(origin.source_branch, Some("main"));
        assert_eq!(origin.source_commit, Some("0123abc"));
        assert_eq!(origin.source_describe, Some("v1.0.0-3-g0123abc"));
        assert_eq!(origin.license, Some("Apache-2.0"));
        assert!(!is_empty(Some(&origin)));
    }

    #[test]
    fn empty_matches_c() {
        assert!(is_empty(None));
        assert!(is_empty(Some(&Origin::default())));
        assert!(is_empty(Some(&make(
            Some(""),
            None,
            Some(""),
            None,
            Some("\0x"),
            Some("")
        ))));
    }

    #[test]
    fn any_non_empty_field_makes_it_non_empty() {
        let fields = [
            make(Some("x"), None, None, None, None, None),
            make(None, Some("x"), None, None, None, None),
            make(None, None, Some("x"), None, None, None),
            make(None, None, None, Some("x"), None, None),
            make(None, None, None, None, Some("x"), None),
            make(None, None, None, None, None, Some("x")),
            make(Some(""), Some(""), Some(""), Some(""), Some(""), Some(" ")),
        ];
        for origin in &fields {
            assert!(!is_empty(Some(origin)));
        }
    }
}
