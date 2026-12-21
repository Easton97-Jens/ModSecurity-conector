// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/directive_spec.c` and its header.
//!
//! Global semantic directive catalog: a static 10-entry table in C order.
//! Host connectors still register directives through their own server APIs.
//! C's NULL `default_value`/`allowed_values` entries map to `None`.
//!
//! Mapping decision: C `msconnector_directive_spec_find(NULL)` returns NULL;
//! the Rust lookup takes `&str`, so that case is carried by the type system
//! (a caller without a name has nothing to look up).
//!
//! Intended deviation from C: the lookup name is compared in full. C uses
//! `strcmp`, which stops at the first NUL byte, so `"modsecurity\0x"` finds
//! the `modsecurity` entry in C but finds nothing here (fail closed, same
//! policy as [`crate::headers`] and [`crate::transaction_id`]).

use crate::directives;

/// `msconnector_directive_value_type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum DirectiveValueType {
    /// `MSCONNECTOR_DIRECTIVE_VALUE_BOOL`
    Bool = 0,
    /// `MSCONNECTOR_DIRECTIVE_VALUE_STRING`
    String = 1,
    /// `MSCONNECTOR_DIRECTIVE_VALUE_PATH`
    Path = 2,
    /// `MSCONNECTOR_DIRECTIVE_VALUE_ENUM`
    Enum = 3,
    /// `MSCONNECTOR_DIRECTIVE_VALUE_SIZE`
    Size = 4,
}

/// `msconnector_directive_spec`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirectiveSpec {
    /// Directive name (one of the [`crate::directives`] constants).
    pub name: &'static str,
    /// Semantic value type.
    pub value_type: DirectiveValueType,
    /// Default value; `None` mirrors a C NULL.
    pub default_value: Option<&'static str>,
    /// Allowed-values hint; `None` mirrors a C NULL.
    pub allowed_values: Option<&'static str>,
    /// Human-readable description.
    pub description: &'static str,
}

static SPECS: [DirectiveSpec; 10] = [
    DirectiveSpec {
        name: directives::DIRECTIVE_MODSECURITY,
        value_type: DirectiveValueType::Bool,
        default_value: Some("off"),
        allowed_values: Some("on|off"),
        description: "Enable or disable connector processing.",
    },
    DirectiveSpec {
        name: directives::DIRECTIVE_RULES,
        value_type: DirectiveValueType::String,
        default_value: None,
        allowed_values: None,
        description: "Inline rules text.",
    },
    DirectiveSpec {
        name: directives::DIRECTIVE_RULES_FILE,
        value_type: DirectiveValueType::Path,
        default_value: None,
        allowed_values: None,
        description: "Rules file path.",
    },
    DirectiveSpec {
        name: directives::DIRECTIVE_RULES_REMOTE,
        value_type: DirectiveValueType::String,
        default_value: None,
        allowed_values: Some("key url"),
        description: "Rejected: remote rule loading is disabled by the common security policy.",
    },
    DirectiveSpec {
        name: directives::DIRECTIVE_TRANSACTION_ID,
        value_type: DirectiveValueType::String,
        default_value: None,
        allowed_values: None,
        description: "Static transaction ID.",
    },
    DirectiveSpec {
        name: directives::DIRECTIVE_TRANSACTION_ID_EXPR,
        value_type: DirectiveValueType::String,
        default_value: None,
        allowed_values: None,
        description: "Connector-parsed transaction ID expression.",
    },
    DirectiveSpec {
        name: directives::DIRECTIVE_PHASE4_MODE,
        value_type: DirectiveValueType::Enum,
        default_value: Some("off"),
        allowed_values: Some("off|safe|strict"),
        description: "Response-body intervention policy; off preserves native connector handling.",
    },
    DirectiveSpec {
        name: directives::DIRECTIVE_PHASE4_LOG,
        value_type: DirectiveValueType::Path,
        default_value: None,
        allowed_values: None,
        description: "Phase 4 log path.",
    },
    DirectiveSpec {
        name: directives::DIRECTIVE_LATE_INTERVENTION_TIMEOUT,
        value_type: DirectiveValueType::Size,
        default_value: Some("0"),
        allowed_values: Some("0|positive milliseconds"),
        description: "Optional host-side late-intervention budget in milliseconds.",
    },
    DirectiveSpec {
        name: directives::DIRECTIVE_USE_ERROR_LOG,
        value_type: DirectiveValueType::Bool,
        default_value: Some("on"),
        allowed_values: Some("on|off"),
        description: "Use connector error log.",
    },
];

/// `msconnector_directive_specs`: the whole catalog in C table order.
#[must_use]
pub fn specs() -> &'static [DirectiveSpec] {
    &SPECS
}

/// `msconnector_directive_spec_count`.
#[must_use]
pub fn count() -> usize {
    SPECS.len()
}

/// `msconnector_directive_spec_find`: exact (case-sensitive) name lookup;
/// the first matching entry wins.
#[must_use]
pub fn find(name: &str) -> Option<&'static DirectiveSpec> {
    SPECS.iter().find(|spec| spec.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_matches_c_table() {
        assert_eq!(count(), 10);
        assert_eq!(specs().len(), count());
        let names: Vec<&str> = specs().iter().map(|spec| spec.name).collect();
        assert_eq!(
            names,
            [
                "modsecurity",
                "modsecurity_rules",
                "modsecurity_rules_file",
                "modsecurity_rules_remote",
                "modsecurity_transaction_id",
                "modsecurity_transaction_id_expr",
                "modsecurity_phase4_mode",
                "modsecurity_phase4_log",
                "modsecurity_late_intervention_timeout",
                "modsecurity_use_error_log",
            ]
        );

        let types: Vec<i32> = specs().iter().map(|spec| spec.value_type as i32).collect();
        assert_eq!(types, [0, 1, 2, 1, 1, 1, 3, 2, 4, 0]);
    }

    #[test]
    fn entries_match_c() {
        let spec = find("modsecurity").expect("modsecurity in table");
        assert_eq!(spec.value_type, DirectiveValueType::Bool);
        assert_eq!(spec.default_value, Some("off"));
        assert_eq!(spec.allowed_values, Some("on|off"));
        assert_eq!(spec.description, "Enable or disable connector processing.");

        let spec = find("modsecurity_rules").expect("rules in table");
        assert_eq!(spec.value_type, DirectiveValueType::String);
        assert_eq!(spec.default_value, None);
        assert_eq!(spec.allowed_values, None);
        assert_eq!(spec.description, "Inline rules text.");

        let spec = find("modsecurity_rules_remote").expect("rules_remote in table");
        assert_eq!(spec.default_value, None);
        assert_eq!(spec.allowed_values, Some("key url"));
        assert_eq!(
            spec.description,
            "Rejected: remote rule loading is disabled by the common security policy."
        );

        let spec = find("modsecurity_phase4_mode").expect("phase4_mode in table");
        assert_eq!(spec.value_type, DirectiveValueType::Enum);
        assert_eq!(spec.default_value, Some("off"));
        assert_eq!(spec.allowed_values, Some("off|safe|strict"));
        assert_eq!(
            spec.description,
            "Response-body intervention policy; off preserves native connector handling."
        );

        let spec = find("modsecurity_late_intervention_timeout").expect("timeout in table");
        assert_eq!(spec.value_type, DirectiveValueType::Size);
        assert_eq!(spec.default_value, Some("0"));
        assert_eq!(spec.allowed_values, Some("0|positive milliseconds"));
        assert_eq!(
            spec.description,
            "Optional host-side late-intervention budget in milliseconds."
        );

        let spec = find("modsecurity_use_error_log").expect("use_error_log in table");
        assert_eq!(spec.value_type, DirectiveValueType::Bool);
        assert_eq!(spec.default_value, Some("on"));
        assert_eq!(spec.description, "Use connector error log.");

        let spec = find("modsecurity_phase4_log").expect("phase4_log in table");
        assert_eq!(spec.value_type, DirectiveValueType::Path);
        assert_eq!(spec.description, "Phase 4 log path.");
    }

    #[test]
    fn find_is_exact_like_strcmp() {
        assert!(find("").is_none());
        assert!(find("MODSECURITY").is_none());
        assert!(find("modsecurity ").is_none());
        assert!(find(" modsecurity").is_none());
        assert!(find("modsecurity_rule").is_none());
        assert!(find("enable").is_none());
        // The returned entry is the table row itself (C returns `&specs[i]`).
        assert!(std::ptr::eq(
            find("modsecurity_rules_file").expect("rules_file in table"),
            &specs()[2]
        ));
    }

    #[test]
    fn find_rejects_interior_nul() {
        // Intended deviation: C `strcmp` stops at the NUL and would match.
        assert!(find("modsecurity\0x").is_none());
        assert!(find("modsecurity\0").is_none());
    }

    #[test]
    fn discriminants_match_c() {
        assert_eq!(DirectiveValueType::Bool as i32, 0);
        assert_eq!(DirectiveValueType::String as i32, 1);
        assert_eq!(DirectiveValueType::Path as i32, 2);
        assert_eq!(DirectiveValueType::Enum as i32, 3);
        assert_eq!(DirectiveValueType::Size as i32, 4);
    }
}
