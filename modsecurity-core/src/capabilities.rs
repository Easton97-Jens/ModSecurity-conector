//! Port of `common/src/capabilities.c` and
//! `common/include/msconnector/capabilities.h`, including the header's
//! `static inline msconnector_capabilities_has`.
//!
//! Capabilities are single-bit flags (bits 0 to 17) that combine into a
//! 64-bit [`CapabilityFlags`] word. The C functions take one
//! `enum msconnector_capability_flag`, but C passes combined or unknown
//! values through unchanged. The `_raw` functions take that raw value and
//! reproduce the C result for values the Rust enum cannot hold.
//!
//! Raw width: every C enumerator fits in `unsigned int`, so the C enum type
//! is 32 bits wide (GCC). A 64-bit flags word passed where C expects the
//! enum is truncated to its low 32 bits by the implicit conversion. The
//! `_raw` functions therefore take `u32`; a caller that holds a 64-bit word
//! makes the C truncation explicit with `as u32`.
//!
//! Intended deviation from C: [`capability_from_name`] compares a name in
//! full. C stops at the first NUL byte (`strcmp`), so `"rule-reload\0x"`
//! maps to the rule-reload flag in C but to [`CapabilityFlag::None`] here.
//! Failing closed on such input is the crate-wide policy (see `headers` and
//! `transaction_id`).

/// `msconnector_capability_flags`: a combination of [`CapabilityFlag`] bits.
pub type CapabilityFlags = u64;

/// `enum msconnector_capability_flag`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u64)]
pub enum CapabilityFlag {
    /// `MSCONNECTOR_CAPABILITY_NONE`
    None = 0,
    /// `MSCONNECTOR_CAPABILITY_CONNECTION_METADATA`
    ConnectionMetadata = 1 << 0,
    /// `MSCONNECTOR_CAPABILITY_REQUEST_HEADERS`
    RequestHeaders = 1 << 1,
    /// `MSCONNECTOR_CAPABILITY_REQUEST_BODY_BUFFERED`
    RequestBodyBuffered = 1 << 2,
    /// `MSCONNECTOR_CAPABILITY_REQUEST_BODY_STREAMING`
    RequestBodyStreaming = 1 << 3,
    /// `MSCONNECTOR_CAPABILITY_RESPONSE_HEADERS`
    ResponseHeaders = 1 << 4,
    /// `MSCONNECTOR_CAPABILITY_RESPONSE_BODY_BUFFERED`
    ResponseBodyBuffered = 1 << 5,
    /// `MSCONNECTOR_CAPABILITY_RESPONSE_BODY_STREAMING`
    ResponseBodyStreaming = 1 << 6,
    /// `MSCONNECTOR_CAPABILITY_AUDIT_LOG_ARTIFACTS`
    AuditLogArtifacts = 1 << 7,
    /// `MSCONNECTOR_CAPABILITY_ERROR_LOG_ARTIFACTS`
    ErrorLogArtifacts = 1 << 8,
    /// `MSCONNECTOR_CAPABILITY_RULE_RELOAD`
    RuleReload = 1 << 9,
    /// `MSCONNECTOR_CAPABILITY_CONFIG_RELOAD`
    ConfigReload = 1 << 10,
    /// `MSCONNECTOR_CAPABILITY_CUSTOM_TRANSACTION_ID`
    CustomTransactionId = 1 << 11,
    /// `MSCONNECTOR_CAPABILITY_PHASE4_HARD_ABORT`
    Phase4HardAbort = 1 << 12,
    /// `MSCONNECTOR_CAPABILITY_PHASE4_RULE_EVALUATION`
    Phase4RuleEvaluation = 1 << 13,
    /// `MSCONNECTOR_CAPABILITY_PHASE4_PRE_COMMIT_DENY`
    Phase4PreCommitDeny = 1 << 14,
    /// `MSCONNECTOR_CAPABILITY_LATE_INTERVENTION_LOG_ONLY`
    LateInterventionLogOnly = 1 << 15,
    /// `MSCONNECTOR_CAPABILITY_LATE_INTERVENTION_ABORT`
    LateInterventionAbort = 1 << 16,
    /// `MSCONNECTOR_CAPABILITY_LATE_INTERVENTION_STATUS_METADATA`
    LateInterventionStatusMetadata = 1 << 17,
}

/// Capability names in C table order (`capability_names` in
/// `capabilities.c`).
const CAPABILITY_NAMES: [(CapabilityFlag, &str); 19] = [
    (CapabilityFlag::None, "none"),
    (CapabilityFlag::ConnectionMetadata, "connection-metadata"),
    (CapabilityFlag::RequestHeaders, "request-headers"),
    (CapabilityFlag::RequestBodyBuffered, "request-body-buffered"),
    (
        CapabilityFlag::RequestBodyStreaming,
        "request-body-streaming",
    ),
    (CapabilityFlag::ResponseHeaders, "response-headers"),
    (
        CapabilityFlag::ResponseBodyBuffered,
        "response-body-buffered",
    ),
    (
        CapabilityFlag::ResponseBodyStreaming,
        "response-body-streaming",
    ),
    (CapabilityFlag::AuditLogArtifacts, "audit-log-artifacts"),
    (CapabilityFlag::ErrorLogArtifacts, "error-log-artifacts"),
    (CapabilityFlag::RuleReload, "rule-reload"),
    (CapabilityFlag::ConfigReload, "config-reload"),
    (CapabilityFlag::CustomTransactionId, "custom-transaction-id"),
    (CapabilityFlag::Phase4HardAbort, "phase4-hard-abort"),
    (
        CapabilityFlag::Phase4RuleEvaluation,
        "phase4-rule-evaluation",
    ),
    (
        CapabilityFlag::Phase4PreCommitDeny,
        "phase4-pre-commit-deny",
    ),
    (
        CapabilityFlag::LateInterventionLogOnly,
        "late-intervention-log-only",
    ),
    (
        CapabilityFlag::LateInterventionAbort,
        "late-intervention-abort",
    ),
    (
        CapabilityFlag::LateInterventionStatusMetadata,
        "late-intervention-status-metadata",
    ),
];

impl CapabilityFlag {
    /// Maps a raw C `enum msconnector_capability_flag` value to the enum;
    /// `None` for a combined or unknown value. No C counterpart.
    #[must_use]
    pub fn from_raw(raw: u32) -> Option<Self> {
        CAPABILITY_NAMES
            .iter()
            .find(|(flag, _)| *flag as u64 == u64::from(raw))
            .map(|(flag, _)| *flag)
    }
}

/// `msconnector_capabilities`. The C `const char *` fields are borrowed and
/// nullable; `None` is C `NULL`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Capabilities<'a> {
    /// Declared capability bits.
    pub flags: CapabilityFlags,
    /// Connector name.
    pub connector_name: Option<&'a str>,
    /// Connector version.
    pub connector_version: Option<&'a str>,
    /// Host server family.
    pub server_family: Option<&'a str>,
    /// Free-form notes.
    pub notes: Option<&'a str>,
}

/// `msconnector_capabilities_has` (header `static inline`): `capabilities`
/// is present and shares a bit with `flag`. [`CapabilityFlag::None`] is
/// never set.
#[must_use]
pub fn capabilities_has(capabilities: Option<&Capabilities<'_>>, flag: CapabilityFlag) -> bool {
    capabilities.is_some_and(|capabilities| (capabilities.flags & flag as u64) != 0)
}

/// `msconnector_capabilities_has` over the raw C value. A combined `flag`
/// is true when any of its bits is set, as in C.
#[must_use]
pub fn capabilities_has_raw(capabilities: Option<&Capabilities<'_>>, flag: u32) -> bool {
    capabilities.is_some_and(|capabilities| (capabilities.flags & u64::from(flag)) != 0)
}

/// `msconnector_capability_name`. Every [`CapabilityFlag`] has a name;
/// [`CapabilityFlag::None`] is `"none"`.
#[must_use]
pub fn capability_name(flag: CapabilityFlag) -> &'static str {
    capability_name_raw(flag as u32)
}

/// `msconnector_capability_name` over the raw C value: a combined or
/// unknown value is `"unknown"`, as in C.
#[must_use]
pub fn capability_name_raw(flag: u32) -> &'static str {
    CAPABILITY_NAMES
        .iter()
        .find(|(entry, _)| *entry as u64 == u64::from(flag))
        .map_or("unknown", |(_, name)| name)
}

/// `msconnector_capability_from_name`. `None` (C `NULL`), an unknown name
/// and `"none"` all map to [`CapabilityFlag::None`]. The comparison is exact
/// and case-sensitive; a name with a NUL byte never matches (see the module
/// docs).
#[must_use]
pub fn capability_from_name(name: Option<&str>) -> CapabilityFlag {
    let Some(name) = name else {
        return CapabilityFlag::None;
    };
    CAPABILITY_NAMES
        .iter()
        .find(|(_, entry)| *entry == name)
        .map_or(CapabilityFlag::None, |(flag, _)| *flag)
}

/// `msconnector_capabilities_add`: `flags` with the bits of `flag` set.
#[must_use]
pub const fn capabilities_add(flags: CapabilityFlags, flag: CapabilityFlag) -> CapabilityFlags {
    flags | flag as u64
}

/// `msconnector_capabilities_add` over the raw C value: any bits of `flag`
/// are set, combined or unknown ones included, as in C.
#[must_use]
pub const fn capabilities_add_raw(flags: CapabilityFlags, flag: u32) -> CapabilityFlags {
    flags | flag as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_values_match_c() {
        assert_eq!(CapabilityFlag::None as u64, 0);
        for (bit, (flag, _)) in CAPABILITY_NAMES.iter().skip(1).enumerate() {
            assert_eq!(*flag as u64, 1u64 << bit, "flag {flag:?}");
        }
        assert_eq!(
            CapabilityFlag::LateInterventionStatusMetadata as u64,
            1 << 17
        );
    }

    #[test]
    fn names_match_c_table() {
        assert_eq!(capability_name(CapabilityFlag::None), "none");
        assert_eq!(
            capability_name(CapabilityFlag::ConnectionMetadata),
            "connection-metadata"
        );
        assert_eq!(capability_name(CapabilityFlag::RuleReload), "rule-reload");
        assert_eq!(
            capability_name(CapabilityFlag::Phase4PreCommitDeny),
            "phase4-pre-commit-deny"
        );
        assert_eq!(
            capability_name(CapabilityFlag::LateInterventionStatusMetadata),
            "late-intervention-status-metadata"
        );
        for (flag, name) in CAPABILITY_NAMES {
            assert_eq!(capability_name(flag), name);
        }
    }

    #[test]
    fn raw_names_match_c() {
        assert_eq!(capability_name_raw(0), "none");
        assert_eq!(capability_name_raw(1 << 9), "rule-reload");
        assert_eq!(capability_name_raw(1 << 18), "unknown");
        assert_eq!(capability_name_raw(0b11), "unknown");
        assert_eq!(capability_name_raw(u32::MAX), "unknown");
    }

    #[test]
    fn from_raw_accepts_single_flags_only() {
        assert_eq!(CapabilityFlag::from_raw(0), Some(CapabilityFlag::None));
        assert_eq!(
            CapabilityFlag::from_raw(1 << 17),
            Some(CapabilityFlag::LateInterventionStatusMetadata)
        );
        assert_eq!(CapabilityFlag::from_raw(1 << 18), None);
        assert_eq!(CapabilityFlag::from_raw(0b11), None);
    }

    #[test]
    fn from_name_matches_c() {
        for (flag, name) in CAPABILITY_NAMES {
            assert_eq!(capability_from_name(Some(name)), flag);
        }
        assert_eq!(capability_from_name(None), CapabilityFlag::None);
        assert_eq!(capability_from_name(Some("")), CapabilityFlag::None);
        assert_eq!(capability_from_name(Some("unknown")), CapabilityFlag::None);
        assert_eq!(
            capability_from_name(Some("Rule-Reload")),
            CapabilityFlag::None
        );
        assert_eq!(
            capability_from_name(Some("rule-reload ")),
            CapabilityFlag::None
        );
    }

    #[test]
    fn names_with_nul_never_match() {
        // Intended deviation: C stops at the first NUL and would match.
        assert_eq!(
            capability_from_name(Some("rule-reload\0x")),
            CapabilityFlag::None
        );
        assert_eq!(
            capability_from_name(Some("request-headers\0")),
            CapabilityFlag::None
        );
    }

    #[test]
    fn add_and_has_match_c() {
        let flags = capabilities_add(0, CapabilityFlag::RequestHeaders);
        let flags = capabilities_add(flags, CapabilityFlag::RuleReload);
        assert_eq!(flags, (1 << 1) | (1 << 9));
        assert_eq!(capabilities_add(flags, CapabilityFlag::None), flags);
        assert_eq!(capabilities_add_raw(0, 0b101), 0b101);
        assert_eq!(capabilities_add_raw(1 << 40, 1), (1 << 40) | 1);

        let capabilities = Capabilities {
            flags,
            connector_name: Some("envoy"),
            ..Capabilities::default()
        };
        assert!(capabilities_has(
            Some(&capabilities),
            CapabilityFlag::RequestHeaders
        ));
        assert!(capabilities_has(
            Some(&capabilities),
            CapabilityFlag::RuleReload
        ));
        assert!(!capabilities_has(
            Some(&capabilities),
            CapabilityFlag::ConfigReload
        ));
        assert!(!capabilities_has(Some(&capabilities), CapabilityFlag::None));
        assert!(!capabilities_has(None, CapabilityFlag::RequestHeaders));

        // A combined raw flag is true when any of its bits is set.
        assert!(capabilities_has_raw(
            Some(&capabilities),
            (1 << 1) | (1 << 10)
        ));
        assert!(!capabilities_has_raw(
            Some(&capabilities),
            (1 << 0) | (1 << 10)
        ));
        assert!(!capabilities_has_raw(Some(&capabilities), 0));
        assert!(!capabilities_has_raw(None, u32::MAX));
    }

    #[test]
    fn has_ignores_bits_above_the_c_enum_width() {
        // Bits 32..63 can sit in the flags word, but no C enum value reaches
        // them, so `has` never reports them.
        let capabilities = Capabilities {
            flags: 1 << 40,
            ..Capabilities::default()
        };
        assert!(!capabilities_has_raw(Some(&capabilities), u32::MAX));
    }
}
