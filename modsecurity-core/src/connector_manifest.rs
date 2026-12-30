// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/connector_manifest.c` and
//! `common/include/msconnector/connector_manifest.h`.
//!
//! One-line JSON connector manifest with a fixed key order: `connector`,
//! `server_family`, `source_kind`, `build_status`, `runtime_status`,
//! `verification_status`, `capabilities` (a decimal number).
//!
//! C semantics preserved byte for byte, as in `runtime_report`: each string
//! field is JSON-escaped into its own [`FIELD_SIZE`]-byte buffer, and the
//! result is written into `dst` like `snprintf`. The connector name must be
//! non-empty (C: not NULL and not starting with NUL).
//!
//! Crate NUL policy: a field with a NUL byte is rejected (nothing written,
//! outcome incomplete and not truncated); C would write only the part
//! before the NUL.

use crate::adapter_metadata::{self, AdapterMetadata};
use crate::capabilities::CapabilityFlags;
use crate::cbuf;
use crate::json_escape;
pub use crate::runtime_report::WriteOutcome;

/// `FIELD_SIZE`: escape buffer per string field, including its NUL.
pub const FIELD_SIZE: usize = 128;

/// `msconnector_connector_manifest`; `Default` is
/// `msconnector_connector_manifest_init` (every field `None`, no
/// capabilities).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ConnectorManifest<'a> {
    /// Connector name (required for [`write_json`]).
    pub connector: Option<&'a str>,
    /// Server family.
    pub server_family: Option<&'a str>,
    /// Kind of source.
    pub source_kind: Option<&'a str>,
    /// Build status.
    pub build_status: Option<&'a str>,
    /// Runtime status.
    pub runtime_status: Option<&'a str>,
    /// Verification status.
    pub verification_status: Option<&'a str>,
    /// Capability bit flags.
    pub capabilities: CapabilityFlags,
}

/// `msconnector_connector_manifest_from_metadata`: the manifest for complete
/// metadata (see `adapter_metadata::is_complete`), borrowing its strings;
/// `None` otherwise.
#[must_use]
pub fn from_metadata<'a>(metadata: Option<&AdapterMetadata<'a>>) -> Option<ConnectorManifest<'a>> {
    let metadata = metadata.filter(|m| adapter_metadata::is_complete(Some(m)))?;
    Some(ConnectorManifest {
        connector: metadata.connector_name,
        server_family: metadata.server_family,
        source_kind: metadata.source_kind,
        build_status: metadata.build_status,
        runtime_status: metadata.runtime_status,
        verification_status: metadata.verification_status,
        capabilities: metadata.capabilities.flags,
    })
}

/// `msconnector_connector_manifest_write_json`.
///
/// `dst[0]` is set to NUL first. A missing manifest, an empty `dst` or an
/// empty connector name writes nothing and returns an incomplete,
/// untruncated outcome.
#[must_use]
pub fn write_json(manifest: Option<&ConnectorManifest>, dst: &mut [u8]) -> WriteOutcome {
    const FAILED: WriteOutcome = WriteOutcome {
        complete: false,
        truncated: false,
    };
    if let Some(first) = dst.first_mut() {
        *first = 0;
    }
    let Some(manifest) = manifest else {
        return FAILED;
    };
    if dst.is_empty() || !adapter_metadata::is_nonempty(manifest.connector) {
        return FAILED;
    }
    let fields = [
        manifest.connector,
        manifest.server_family,
        manifest.source_kind,
        manifest.build_status,
        manifest.runtime_status,
        manifest.verification_status,
    ];
    if fields.iter().flatten().any(|field| field.contains('\0')) {
        return FAILED;
    }

    let mut truncated = false;
    let mut escaped = Vec::with_capacity(fields.len());
    for field in fields {
        let mut buffer = [0u8; FIELD_SIZE];
        let needed = json_escape::escape(field.map(str::as_bytes), &mut buffer);
        truncated |= needed >= FIELD_SIZE;
        escaped.push(cbuf::c_str(&buffer).to_vec());
    }

    let mut json = Vec::new();
    for (key, value) in [
        ("{\"connector\":\"", &escaped[0]),
        ("\",\"server_family\":\"", &escaped[1]),
        ("\",\"source_kind\":\"", &escaped[2]),
        ("\",\"build_status\":\"", &escaped[3]),
        ("\",\"runtime_status\":\"", &escaped[4]),
        ("\",\"verification_status\":\"", &escaped[5]),
    ] {
        json.extend_from_slice(key.as_bytes());
        json.extend_from_slice(value);
    }
    json.extend_from_slice(format!("\",\"capabilities\":{}}}", manifest.capabilities).as_bytes());

    truncated |= cbuf::snprintf(dst, &json);
    WriteOutcome {
        complete: !truncated,
        truncated,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(dst: &[u8]) -> &str {
        std::str::from_utf8(cbuf::c_str(dst)).expect("utf-8")
    }

    fn metadata() -> AdapterMetadata<'static> {
        let mut m = AdapterMetadata {
            connector_name: Some("nginx"),
            server_family: Some("nginx"),
            source_kind: Some("imported"),
            imported_path: Some("connectors/nginx"),
            build_status: Some("buildable"),
            runtime_status: Some("runtime-ready"),
            verification_status: Some("verified"),
            ..AdapterMetadata::default()
        };
        m.capabilities.flags = (1 << 1) | (1 << 2);
        m
    }

    #[test]
    fn manifest_from_complete_metadata() {
        let manifest = from_metadata(Some(&metadata())).expect("complete");
        assert_eq!(manifest.connector, Some("nginx"));
        assert_eq!(manifest.capabilities, 6);
        let mut incomplete = metadata();
        incomplete.build_status = None;
        assert!(from_metadata(Some(&incomplete)).is_none());
        assert!(from_metadata(None).is_none());
    }

    #[test]
    fn json_matches_c_format() {
        let manifest = from_metadata(Some(&metadata())).expect("complete");
        let mut dst = [0u8; 512];
        assert_eq!(
            write_json(Some(&manifest), &mut dst),
            WriteOutcome {
                complete: true,
                truncated: false
            }
        );
        assert_eq!(
            written(&dst),
            "{\"connector\":\"nginx\",\"server_family\":\"nginx\",\"source_kind\":\"imported\",\
             \"build_status\":\"buildable\",\"runtime_status\":\"runtime-ready\",\
             \"verification_status\":\"verified\",\"capabilities\":6}"
        );
    }

    #[test]
    fn connector_name_is_required() {
        let mut dst = [b'Z'; 64];
        let empty = ConnectorManifest {
            connector: Some(""),
            ..ConnectorManifest::default()
        };
        assert!(!write_json(Some(&empty), &mut dst).complete);
        assert_eq!(dst[0], 0);
        assert!(!write_json(Some(&ConnectorManifest::default()), &mut dst).complete);
        assert!(!write_json(None, &mut dst).complete);
    }

    #[test]
    fn truncation_like_snprintf() {
        let manifest = from_metadata(Some(&metadata())).expect("complete");
        let mut dst = [b'Z'; 20];
        let outcome = write_json(Some(&manifest), &mut dst);
        assert_eq!(
            outcome,
            WriteOutcome {
                complete: false,
                truncated: true
            }
        );
        assert_eq!(written(&dst), "{\"connector\":\"nginx");
    }

    #[test]
    fn field_with_nul_is_rejected() {
        // Intended deviation: C would write only the part before the NUL.
        let manifest = ConnectorManifest {
            connector: Some("nginx"),
            server_family: Some("ng\0x"),
            ..ConnectorManifest::default()
        };
        let mut dst = [0u8; 256];
        let outcome = write_json(Some(&manifest), &mut dst);
        assert!(!outcome.complete && !outcome.truncated);
    }
}
