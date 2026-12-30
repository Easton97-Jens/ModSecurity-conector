// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/origin_governance.c` and
//! `common/include/msconnector/origin_governance.h`.
//!
//! Provenance record derived from adapter metadata. Borrowed strings; C NULL
//! maps to `None`. "Non-empty" follows C (see `adapter_metadata`).

use crate::adapter_metadata::{self, AdapterMetadata};

/// `msconnector_origin_governance`.
///
/// `Default` is `msconnector_origin_governance_init` (`memset 0`): every
/// field `None`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OriginGovernance<'a> {
    /// Source repository URL.
    pub source_repository: Option<&'a str>,
    /// Source branch.
    pub source_branch: Option<&'a str>,
    /// Source commit.
    pub source_commit: Option<&'a str>,
    /// `git describe` of the source.
    pub source_describe: Option<&'a str>,
    /// License identifier.
    pub license: Option<&'a str>,
    /// Imported path.
    pub imported_path: Option<&'a str>,
    /// Kind of source.
    pub source_kind: Option<&'a str>,
    /// Upstream base (never set from metadata).
    pub upstream_base: Option<&'a str>,
    /// Local modifications (never set from metadata).
    pub local_modifications: Option<&'a str>,
    /// Applied patches (never set from metadata).
    pub patches_applied: Option<&'a str>,
}

/// `msconnector_origin_governance_is_complete`: the seven provenance fields
/// are non-empty; `upstream_base`, `local_modifications` and
/// `patches_applied` are not required. A missing record is incomplete.
#[must_use]
pub fn is_complete(governance: Option<&OriginGovernance>) -> bool {
    governance.is_some_and(|g| {
        adapter_metadata::is_nonempty(g.source_repository)
            && adapter_metadata::is_nonempty(g.source_branch)
            && adapter_metadata::is_nonempty(g.source_commit)
            && adapter_metadata::is_nonempty(g.source_describe)
            && adapter_metadata::is_nonempty(g.license)
            && adapter_metadata::is_nonempty(g.imported_path)
            && adapter_metadata::is_nonempty(g.source_kind)
    })
}

/// `msconnector_origin_governance_from_metadata`: copy the origin fields,
/// `imported_path` and `source_kind` from `metadata`; the other three fields
/// are `None`. C returns the completeness of the result through the same
/// call; here it is the second element of the tuple. (C returns 0 without
/// touching `out` for a NULL argument; the Rust signature has no NULL.)
#[must_use]
pub fn from_metadata<'a>(metadata: &AdapterMetadata<'a>) -> (OriginGovernance<'a>, bool) {
    let governance = OriginGovernance {
        source_repository: metadata.origin.source_repository,
        source_branch: metadata.origin.source_branch,
        source_commit: metadata.origin.source_commit,
        source_describe: metadata.origin.source_describe,
        license: metadata.origin.license,
        imported_path: metadata.imported_path,
        source_kind: metadata.source_kind,
        upstream_base: None,
        local_modifications: None,
        patches_applied: None,
    };
    let complete = is_complete(Some(&governance));
    (governance, complete)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::origin::Origin;

    fn metadata() -> AdapterMetadata<'static> {
        AdapterMetadata {
            origin: Origin {
                component: Some("nginx"),
                source_repository: Some("https://example.invalid/repo"),
                source_branch: Some("main"),
                source_commit: Some("0123abcd"),
                source_describe: Some("v1.0-1-g0123abcd"),
                license: Some("Apache-2.0"),
            },
            imported_path: Some("connectors/nginx"),
            source_kind: Some("imported"),
            ..AdapterMetadata::default()
        }
    }

    #[test]
    fn copies_provenance_and_reports_completeness() {
        let (governance, complete) = from_metadata(&metadata());
        assert!(complete);
        assert_eq!(governance.source_commit, Some("0123abcd"));
        assert_eq!(governance.imported_path, Some("connectors/nginx"));
        assert_eq!(governance.upstream_base, None);
        assert_eq!(governance.local_modifications, None);
        assert_eq!(governance.patches_applied, None);
    }

    #[test]
    fn missing_field_makes_it_incomplete() {
        let mut m = metadata();
        m.origin.license = Some("");
        let (_, complete) = from_metadata(&m);
        assert!(!complete);
        assert!(!is_complete(None));
        assert!(!is_complete(Some(&OriginGovernance::default())));
    }
}
