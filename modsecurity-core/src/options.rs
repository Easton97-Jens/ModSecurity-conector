// SPDX-License-Identifier: Apache-2.0
//! Port of `common/include/msconnector/options.h` (header only, no `.c`).
//!
//! Option-name constants, the tri-state boolean and phase-4 mode enums, and
//! the connector defaults. The discriminants are pinned to the C enums,
//! including the `UNSET = -1` sentinel that `config.c` uses for inheritance.
//!
//! Rust enums are closed: a C variable holding a value outside the declared
//! enumerators (which `config.c` range-checks) has no Rust representation.

/// `MSCONNECTOR_OPTION_ENABLE`
pub const OPTION_ENABLE: &str = "enable";
/// `MSCONNECTOR_OPTION_RULES_INLINE`
pub const OPTION_RULES_INLINE: &str = "rules-inline";
/// `MSCONNECTOR_OPTION_RULES_FILE`
pub const OPTION_RULES_FILE: &str = "rules-file";
/// `MSCONNECTOR_OPTION_RULES_REMOTE`
pub const OPTION_RULES_REMOTE: &str = "rules-remote";
/// `MSCONNECTOR_OPTION_TRANSACTION_ID`
pub const OPTION_TRANSACTION_ID: &str = "transaction-id";
/// `MSCONNECTOR_OPTION_USE_ERROR_LOG`
pub const OPTION_USE_ERROR_LOG: &str = "use-error-log";
/// `MSCONNECTOR_OPTION_PHASE4_MODE`
pub const OPTION_PHASE4_MODE: &str = "phase4-mode";
/// `MSCONNECTOR_OPTION_PHASE4_LOG`
pub const OPTION_PHASE4_LOG: &str = "phase4-log";

/// `enum msconnector_bool_option`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum BoolOption {
    /// `MSCONNECTOR_BOOL_UNSET`
    Unset = -1,
    /// `MSCONNECTOR_BOOL_OFF`
    Off = 0,
    /// `MSCONNECTOR_BOOL_ON`
    On = 1,
}

/// `enum msconnector_phase4_mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Phase4Mode {
    /// `MSCONNECTOR_PHASE4_MODE_UNSET`
    Unset = -1,
    /// `MSCONNECTOR_PHASE4_MODE_OFF`
    Off = 0,
    /// `MSCONNECTOR_PHASE4_MODE_SAFE`
    Safe = 1,
    /// `MSCONNECTOR_PHASE4_MODE_STRICT`
    Strict = 2,
}

/// `MSCONNECTOR_DEFAULT_ENABLE` (`MSCONNECTOR_BOOL_OFF`).
pub const DEFAULT_ENABLE: BoolOption = BoolOption::Off;
/// `MSCONNECTOR_DEFAULT_USE_ERROR_LOG` (`MSCONNECTOR_BOOL_ON`).
pub const DEFAULT_USE_ERROR_LOG: BoolOption = BoolOption::On;
/// `MSCONNECTOR_DEFAULT_PHASE4_MODE` (`MSCONNECTOR_PHASE4_MODE_OFF`).
pub const DEFAULT_PHASE4_MODE: Phase4Mode = Phase4Mode::Off;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn option_names_match_c() {
        assert_eq!(OPTION_ENABLE, "enable");
        assert_eq!(OPTION_RULES_INLINE, "rules-inline");
        assert_eq!(OPTION_RULES_FILE, "rules-file");
        assert_eq!(OPTION_RULES_REMOTE, "rules-remote");
        assert_eq!(OPTION_TRANSACTION_ID, "transaction-id");
        assert_eq!(OPTION_USE_ERROR_LOG, "use-error-log");
        assert_eq!(OPTION_PHASE4_MODE, "phase4-mode");
        assert_eq!(OPTION_PHASE4_LOG, "phase4-log");
    }

    #[test]
    fn discriminants_match_c() {
        assert_eq!(BoolOption::Unset as i32, -1);
        assert_eq!(BoolOption::Off as i32, 0);
        assert_eq!(BoolOption::On as i32, 1);

        assert_eq!(Phase4Mode::Unset as i32, -1);
        assert_eq!(Phase4Mode::Off as i32, 0);
        assert_eq!(Phase4Mode::Safe as i32, 1);
        assert_eq!(Phase4Mode::Strict as i32, 2);
    }

    #[test]
    fn defaults_match_c() {
        assert_eq!(DEFAULT_ENABLE, BoolOption::Off);
        assert_eq!(DEFAULT_USE_ERROR_LOG, BoolOption::On);
        assert_eq!(DEFAULT_PHASE4_MODE, Phase4Mode::Off);
    }
}
