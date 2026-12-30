// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/adapter_metadata.c` and
//! `common/include/msconnector/adapter_metadata.h`.
//!
//! Common metadata a connector adapter declares: origin, capabilities and
//! eight borrowed descriptive strings. C NULL strings map to `None`.
//!
//! "Non-empty" follows C (`value != NULL && value[0] != '\0'`): a string
//! whose first byte is NUL counts as empty, so incomplete metadata is
//! reported as incomplete — the fail-closed answer, consistent with
//! `origin::is_empty`.

use crate::capabilities::Capabilities;
use crate::origin::Origin;

/// `msconnector_adapter_metadata`.
///
/// `Default` is `msconnector_adapter_metadata_init`: every string `None`,
/// an empty origin and capabilities with no flags.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AdapterMetadata<'a> {
    /// Source provenance of the adapter.
    pub origin: Origin<'a>,
    /// Declared capabilities.
    pub capabilities: Capabilities<'a>,
    /// Connector name.
    pub connector_name: Option<&'a str>,
    /// Server family (for example `nginx`).
    pub server_family: Option<&'a str>,
    /// Kind of source (imported, local, ...).
    pub source_kind: Option<&'a str>,
    /// Path the adapter was imported from.
    pub imported_path: Option<&'a str>,
    /// Integration path (not required for completeness).
    pub integration_path: Option<&'a str>,
    /// Build status vocabulary value.
    pub build_status: Option<&'a str>,
    /// Runtime status vocabulary value.
    pub runtime_status: Option<&'a str>,
    /// Verification status vocabulary value.
    pub verification_status: Option<&'a str>,
}

/// `string_is_nonempty`: present and not starting with a NUL byte.
pub(crate) fn is_nonempty(value: Option<&str>) -> bool {
    value.is_some_and(|value| value.as_bytes().first().is_some_and(|&b| b != 0))
}

/// `msconnector_adapter_metadata_is_complete`: the seven required strings
/// are non-empty. `integration_path`, `origin` and `capabilities` are not
/// checked (as in C). A missing metadata (C NULL) is incomplete.
#[must_use]
pub fn is_complete(metadata: Option<&AdapterMetadata>) -> bool {
    metadata.is_some_and(|m| {
        is_nonempty(m.connector_name)
            && is_nonempty(m.server_family)
            && is_nonempty(m.source_kind)
            && is_nonempty(m.imported_path)
            && is_nonempty(m.build_status)
            && is_nonempty(m.runtime_status)
            && is_nonempty(m.verification_status)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn complete() -> AdapterMetadata<'static> {
        AdapterMetadata {
            connector_name: Some("nginx"),
            server_family: Some("nginx"),
            source_kind: Some("imported"),
            imported_path: Some("connectors/nginx"),
            build_status: Some("buildable"),
            runtime_status: Some("runtime-ready"),
            verification_status: Some("verified"),
            ..AdapterMetadata::default()
        }
    }

    #[test]
    fn default_matches_c_init() {
        let metadata = AdapterMetadata::default();
        assert_eq!(metadata.connector_name, None);
        assert_eq!(metadata.capabilities.flags, 0);
        assert!(crate::origin::is_empty(Some(&metadata.origin)));
        assert!(!is_complete(Some(&metadata)));
    }

    #[test]
    fn completeness_needs_the_seven_strings_only() {
        let metadata = complete();
        assert!(is_complete(Some(&metadata)));
        // integration_path, origin and capabilities are not required.
        assert_eq!(metadata.integration_path, None);
        assert!(!is_complete(None));

        for clear in 0..7 {
            for (value, case) in [
                (Some(""), "empty"),
                (Some("\0x"), "starts with NUL"),
                (None, "missing"),
            ] {
                let m = with_field(clear, value);
                assert!(!is_complete(Some(&m)), "field {clear} {case}");
            }
        }
    }

    fn with_field(index: usize, value: Option<&'static str>) -> AdapterMetadata<'static> {
        let mut m = complete();
        match index {
            0 => m.connector_name = value,
            1 => m.server_family = value,
            2 => m.source_kind = value,
            3 => m.imported_path = value,
            4 => m.build_status = value,
            5 => m.runtime_status = value,
            _ => m.verification_status = value,
        }
        m
    }
}
