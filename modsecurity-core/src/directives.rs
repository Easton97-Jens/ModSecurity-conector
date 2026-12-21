// SPDX-License-Identifier: Apache-2.0
//! Port of `common/include/msconnector/directives.h` (header only, no `.c`).
//!
//! Global semantic directive names. Host connectors still register their
//! directives through their own server APIs; [`crate::directive_spec`]
//! describes each name.

/// `MSCONNECTOR_DIRECTIVE_MODSECURITY`
pub const DIRECTIVE_MODSECURITY: &str = "modsecurity";
/// `MSCONNECTOR_DIRECTIVE_RULES`
pub const DIRECTIVE_RULES: &str = "modsecurity_rules";
/// `MSCONNECTOR_DIRECTIVE_RULES_FILE`
pub const DIRECTIVE_RULES_FILE: &str = "modsecurity_rules_file";
/// `MSCONNECTOR_DIRECTIVE_RULES_REMOTE`
pub const DIRECTIVE_RULES_REMOTE: &str = "modsecurity_rules_remote";
/// `MSCONNECTOR_DIRECTIVE_TRANSACTION_ID`
pub const DIRECTIVE_TRANSACTION_ID: &str = "modsecurity_transaction_id";
/// `MSCONNECTOR_DIRECTIVE_TRANSACTION_ID_EXPR`
pub const DIRECTIVE_TRANSACTION_ID_EXPR: &str = "modsecurity_transaction_id_expr";
/// `MSCONNECTOR_DIRECTIVE_PHASE4_MODE`
pub const DIRECTIVE_PHASE4_MODE: &str = "modsecurity_phase4_mode";
/// `MSCONNECTOR_DIRECTIVE_PHASE4_LOG`
pub const DIRECTIVE_PHASE4_LOG: &str = "modsecurity_phase4_log";
/// `MSCONNECTOR_DIRECTIVE_LATE_INTERVENTION_TIMEOUT`
pub const DIRECTIVE_LATE_INTERVENTION_TIMEOUT: &str = "modsecurity_late_intervention_timeout";
/// `MSCONNECTOR_DIRECTIVE_USE_ERROR_LOG`
pub const DIRECTIVE_USE_ERROR_LOG: &str = "modsecurity_use_error_log";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directive_names_match_c() {
        assert_eq!(DIRECTIVE_MODSECURITY, "modsecurity");
        assert_eq!(DIRECTIVE_RULES, "modsecurity_rules");
        assert_eq!(DIRECTIVE_RULES_FILE, "modsecurity_rules_file");
        assert_eq!(DIRECTIVE_RULES_REMOTE, "modsecurity_rules_remote");
        assert_eq!(DIRECTIVE_TRANSACTION_ID, "modsecurity_transaction_id");
        assert_eq!(
            DIRECTIVE_TRANSACTION_ID_EXPR,
            "modsecurity_transaction_id_expr"
        );
        assert_eq!(DIRECTIVE_PHASE4_MODE, "modsecurity_phase4_mode");
        assert_eq!(DIRECTIVE_PHASE4_LOG, "modsecurity_phase4_log");
        assert_eq!(
            DIRECTIVE_LATE_INTERVENTION_TIMEOUT,
            "modsecurity_late_intervention_timeout"
        );
        assert_eq!(DIRECTIVE_USE_ERROR_LOG, "modsecurity_use_error_log");
    }
}
