// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/config.c` and `common/include/msconnector/config.h`.
//!
//! Connector-neutral configuration: borrowed strings (the configuration owns
//! nothing), tri-state options, merge of a parent and a child scope, defaults
//! and fail-closed validation.
//!
//! The C representation is kept, including its "unset" sentinels:
//! `BoolOption::Unset` and `Phase4Mode::Unset` (C `-1`),
//! [`LATE_INTERVENTION_TIMEOUT_UNSET`] (C `(size_t)-1`) and `0` for the three
//! statuses. C NULL strings map to `None`. C can hold out-of-range enum
//! values and rejects them in [`validate`] ("invalid enable option", ...);
//! the Rust enums cannot express them, so those checks always pass here.
//!
//! Crate NUL policy: C treats a remote-rules key or URL whose first byte is
//! NUL as empty, so `"\0x"` does not request remote loading in C. Here any
//! non-empty string requests it, and the request is rejected — fail closed.

use crate::block_statuses;
use crate::http_status;
use crate::options::{self, BoolOption, Phase4Mode};

/// `MSCONNECTOR_LATE_INTERVENTION_TIMEOUT_UNSET` (`(size_t)-1`).
pub const LATE_INTERVENTION_TIMEOUT_UNSET: usize = usize::MAX;

/// `msconnector_config`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config<'a> {
    /// ModSecurity on/off for this scope.
    pub enable: BoolOption,
    /// Log interventions to the host error log.
    pub use_error_log: BoolOption,
    /// Inline rules.
    pub rules_inline: Option<&'a str>,
    /// Rules file path.
    pub rules_file: Option<&'a str>,
    /// Remote rules key (always rejected by [`validate`]).
    pub rules_remote_key: Option<&'a str>,
    /// Remote rules URL (always rejected by [`validate`]).
    pub rules_remote_url: Option<&'a str>,
    /// Static transaction id.
    pub transaction_id: Option<&'a str>,
    /// Host expression producing the transaction id.
    pub transaction_id_expr: Option<&'a str>,
    /// Phase-4 intervention policy.
    pub phase4_mode: Phase4Mode,
    /// Phase-4 event log path.
    pub phase4_log_path: Option<&'a str>,
    /// Host-side late-intervention budget in milliseconds; 0 disables it,
    /// [`LATE_INTERVENTION_TIMEOUT_UNSET`] means "inherit".
    pub late_intervention_timeout_ms: usize,
    /// Block status; 0 means unset.
    pub default_block_status: i32,
    /// Error status; 0 means unset.
    pub default_error_status: i32,
    /// Status for unsupported capabilities; 0 means unset.
    pub unsupported_status: i32,
}

impl Default for Config<'_> {
    /// `msconnector_config_init`: everything unset.
    fn default() -> Self {
        Self {
            enable: BoolOption::Unset,
            use_error_log: BoolOption::Unset,
            rules_inline: None,
            rules_file: None,
            rules_remote_key: None,
            rules_remote_url: None,
            transaction_id: None,
            transaction_id_expr: None,
            phase4_mode: Phase4Mode::Unset,
            phase4_log_path: None,
            late_intervention_timeout_ms: LATE_INTERVENTION_TIMEOUT_UNSET,
            default_block_status: 0,
            default_error_status: 0,
            unsupported_status: 0,
        }
    }
}

/// Remote-rules field set (see the module docs for the NUL policy).
fn is_set(value: Option<&str>) -> bool {
    value.is_some_and(|value| !value.is_empty())
}

/// C `remote_pair_requested`: the key or the URL is set (also used by
/// [`crate::rule_loader`]).
pub(crate) fn remote_pair_requested(config: &Config) -> bool {
    is_set(config.rules_remote_key) || is_set(config.rules_remote_url)
}

/// C `remote_pair_complete`: both the key and the URL are set.
pub(crate) fn remote_pair_complete(config: &Config) -> bool {
    is_set(config.rules_remote_key) && is_set(config.rules_remote_url)
}

fn merge_bool(parent: BoolOption, child: BoolOption) -> BoolOption {
    if child == BoolOption::Unset {
        parent
    } else {
        child
    }
}

fn merge_status(parent: i32, child: i32) -> i32 {
    if child != 0 {
        child
    } else {
        parent
    }
}

/// `msconnector_config_apply_defaults`: fill every unset field (enable off,
/// error log on, phase 4 off, late-intervention timeout 0, statuses
/// 403/500/501).
pub fn apply_defaults(config: &mut Config) {
    if config.enable == BoolOption::Unset {
        config.enable = options::DEFAULT_ENABLE;
    }
    if config.use_error_log == BoolOption::Unset {
        config.use_error_log = options::DEFAULT_USE_ERROR_LOG;
    }
    if config.phase4_mode == Phase4Mode::Unset {
        config.phase4_mode = options::DEFAULT_PHASE4_MODE;
    }
    if config.late_intervention_timeout_ms == LATE_INTERVENTION_TIMEOUT_UNSET {
        config.late_intervention_timeout_ms = 0;
    }
    if config.default_block_status == 0 {
        config.default_block_status = block_statuses::DEFAULT_BLOCK_STATUS;
    }
    if config.default_error_status == 0 {
        config.default_error_status = block_statuses::DEFAULT_ERROR_STATUS;
    }
    if config.unsupported_status == 0 {
        config.unsupported_status = block_statuses::DEFAULT_UNSUPPORTED_STATUS;
    }
}

/// `msconnector_config_merge`: the child overrides the parent field by
/// field, then defaults are applied and the result is validated.
///
/// The remote-rules key/URL and the transaction id/expression merge as
/// pairs: a child that sets either half replaces the parent's pair. A
/// missing parent or child (C NULL) counts as a fully unset scope. C writes
/// the merged configuration even when validation fails and returns the
/// validation result; here both come back as a tuple.
#[must_use]
pub fn merge<'a>(parent: Option<&Config<'a>>, child: Option<&Config<'a>>) -> (Config<'a>, bool) {
    let unset = Config::default();
    let parent = parent.unwrap_or(&unset);
    let child = child.unwrap_or(&unset);

    let (rules_remote_key, rules_remote_url) = if remote_pair_requested(child) {
        (child.rules_remote_key, child.rules_remote_url)
    } else {
        (parent.rules_remote_key, parent.rules_remote_url)
    };
    let (transaction_id, transaction_id_expr) = if child.transaction_id.is_some() {
        (child.transaction_id, None)
    } else if child.transaction_id_expr.is_some() {
        (None, child.transaction_id_expr)
    } else {
        (parent.transaction_id, parent.transaction_id_expr)
    };

    let mut out = Config {
        enable: merge_bool(parent.enable, child.enable),
        use_error_log: merge_bool(parent.use_error_log, child.use_error_log),
        rules_inline: child.rules_inline.or(parent.rules_inline),
        rules_file: child.rules_file.or(parent.rules_file),
        rules_remote_key,
        rules_remote_url,
        transaction_id,
        transaction_id_expr,
        phase4_mode: if child.phase4_mode == Phase4Mode::Unset {
            parent.phase4_mode
        } else {
            child.phase4_mode
        },
        phase4_log_path: child.phase4_log_path.or(parent.phase4_log_path),
        late_intervention_timeout_ms: if child.late_intervention_timeout_ms
            == LATE_INTERVENTION_TIMEOUT_UNSET
        {
            parent.late_intervention_timeout_ms
        } else {
            child.late_intervention_timeout_ms
        },
        default_block_status: merge_status(parent.default_block_status, child.default_block_status),
        default_error_status: merge_status(parent.default_error_status, child.default_error_status),
        unsupported_status: merge_status(parent.unsupported_status, child.unsupported_status),
    };
    apply_defaults(&mut out);
    let valid = validate(Some(&out)).is_ok();
    (out, valid)
}

/// `msconnector_config_validate`, fail closed, in the C order:
/// missing config, remote pair incomplete, remote loading requested,
/// transaction id and expression both set, block status not allowed, error
/// status not a valid HTTP error, unsupported status not a valid HTTP error.
/// A status of 0 (unset) passes.
///
/// # Errors
/// The C message string of the first failed check.
pub fn validate(config: Option<&Config>) -> Result<(), &'static str> {
    let Some(config) = config else {
        return Err("config is required");
    };
    if remote_pair_requested(config) && !remote_pair_complete(config) {
        return Err("incomplete remote rules pair");
    }
    if remote_pair_requested(config) {
        return Err("remote rule loading is disabled by security policy");
    }
    if config.transaction_id.is_some() && config.transaction_id_expr.is_some() {
        return Err("transaction id and expression are mutually exclusive");
    }
    if config.default_block_status != 0 && !block_statuses::is_allowed(config.default_block_status)
    {
        return Err("invalid default block status");
    }
    if !error_status_ok(config.default_error_status) {
        return Err("invalid default error status");
    }
    if !error_status_ok(config.unsupported_status) {
        return Err("invalid unsupported status");
    }
    Ok(())
}

fn error_status_ok(value: i32) -> bool {
    value == 0 || (http_status::is_valid(value) && http_status::is_error(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_c_init_and_defaults_fill_it() {
        let mut config = Config::default();
        assert_eq!(config.enable, BoolOption::Unset);
        assert_eq!(
            config.late_intervention_timeout_ms,
            LATE_INTERVENTION_TIMEOUT_UNSET
        );
        apply_defaults(&mut config);
        assert_eq!(config.enable, BoolOption::Off);
        assert_eq!(config.use_error_log, BoolOption::On);
        assert_eq!(config.phase4_mode, Phase4Mode::Off);
        assert_eq!(config.late_intervention_timeout_ms, 0);
        assert_eq!(
            (
                config.default_block_status,
                config.default_error_status,
                config.unsupported_status
            ),
            (403, 500, 501)
        );
        assert_eq!(validate(Some(&config)), Ok(()));
    }

    #[test]
    fn child_overrides_parent_field_by_field() {
        let parent = Config {
            enable: BoolOption::On,
            rules_file: Some("/etc/parent.conf"),
            phase4_mode: Phase4Mode::Strict,
            late_intervention_timeout_ms: 250,
            default_block_status: 429,
            ..Config::default()
        };
        let child = Config {
            rules_inline: Some("SecRuleEngine On"),
            enable: BoolOption::Off,
            late_intervention_timeout_ms: 0,
            ..Config::default()
        };
        let (merged, valid) = merge(Some(&parent), Some(&child));
        assert!(valid);
        assert_eq!(merged.enable, BoolOption::Off);
        assert_eq!(merged.rules_file, Some("/etc/parent.conf"));
        assert_eq!(merged.rules_inline, Some("SecRuleEngine On"));
        assert_eq!(merged.phase4_mode, Phase4Mode::Strict);
        assert_eq!(merged.late_intervention_timeout_ms, 0);
        assert_eq!(merged.default_block_status, 429);
        assert_eq!(merged.default_error_status, 500);
    }

    #[test]
    fn transaction_id_merges_as_a_pair() {
        let parent = Config {
            transaction_id: Some("static-id"),
            ..Config::default()
        };
        let child = Config {
            transaction_id_expr: Some("$request_id"),
            ..Config::default()
        };
        let (merged, valid) = merge(Some(&parent), Some(&child));
        assert!(valid);
        assert_eq!(merged.transaction_id, None);
        assert_eq!(merged.transaction_id_expr, Some("$request_id"));

        let (merged, _) = merge(Some(&child), Some(&parent));
        assert_eq!(merged.transaction_id, Some("static-id"));
        assert_eq!(merged.transaction_id_expr, None);

        let (merged, _) = merge(Some(&parent), None);
        assert_eq!(merged.transaction_id, Some("static-id"));
    }

    #[test]
    fn remote_rules_are_always_rejected() {
        let both = Config {
            rules_remote_key: Some("key"),
            rules_remote_url: Some("https://example.invalid/r"),
            ..Config::default()
        };
        assert_eq!(
            validate(Some(&both)),
            Err("remote rule loading is disabled by security policy")
        );
        let half = Config {
            rules_remote_url: Some("https://example.invalid/r"),
            ..Config::default()
        };
        assert_eq!(validate(Some(&half)), Err("incomplete remote rules pair"));
        // An empty string does not request remote loading (as in C).
        let empty = Config {
            rules_remote_key: Some(""),
            ..Config::default()
        };
        assert_eq!(validate(Some(&empty)), Ok(()));
        // The pair is inherited and still rejected after a merge.
        let (_, valid) = merge(Some(&both), None);
        assert!(!valid);
    }

    #[test]
    fn remote_value_starting_with_nul_is_rejected() {
        // Intended deviation: C sees "\0x" as empty and accepts it.
        let config = Config {
            rules_remote_key: Some("\0x"),
            ..Config::default()
        };
        assert_eq!(validate(Some(&config)), Err("incomplete remote rules pair"));
    }

    #[test]
    fn validation_order_and_messages_match_c() {
        assert_eq!(validate(None), Err("config is required"));
        let both_ids = Config {
            transaction_id: Some(""),
            transaction_id_expr: Some(""),
            ..Config::default()
        };
        assert_eq!(
            validate(Some(&both_ids)),
            Err("transaction id and expression are mutually exclusive")
        );
        let block = Config {
            default_block_status: 200,
            default_error_status: 200,
            ..Config::default()
        };
        assert_eq!(validate(Some(&block)), Err("invalid default block status"));
        let error = Config {
            default_error_status: 302,
            ..Config::default()
        };
        assert_eq!(validate(Some(&error)), Err("invalid default error status"));
        let unsupported = Config {
            unsupported_status: 600,
            ..Config::default()
        };
        assert_eq!(
            validate(Some(&unsupported)),
            Err("invalid unsupported status")
        );
        // 499 is a valid HTTP error status although it is not in the table.
        let not_in_table = Config {
            default_error_status: 499,
            ..Config::default()
        };
        assert_eq!(validate(Some(&not_in_table)), Ok(()));
    }
}
