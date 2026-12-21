// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/rule_error.c` and
//! `common/include/msconnector/rule_error.h`.
//!
//! Thin helpers that set a rule-loading error with the default message of
//! its code. C ignores a NULL error pointer; the Rust functions take
//! `&mut Error`, so that case does not exist.

use crate::error::{self, Error, ErrorCode};

/// `msconnector_rule_error_set_parse_failed`: code `RuleParseFailed` with
/// its default message and the given source.
pub fn set_parse_failed(error: &mut Error, source: Option<&str>) {
    set(error, ErrorCode::RuleParseFailed, source);
}

/// `msconnector_rule_error_set_load_failed`: code `RuleLoadFailed` with its
/// default message and the given source.
pub fn set_load_failed(error: &mut Error, source: Option<&str>) {
    set(error, ErrorCode::RuleLoadFailed, source);
}

/// `msconnector_rule_error_clear`: reset to "no error" (`msconnector_error_init`).
pub fn clear(error: &mut Error) {
    *error = Error::new(ErrorCode::None);
}

fn set(error: &mut Error, code: ErrorCode, source: Option<&str>) {
    error.set(
        code,
        Some(error::default_message(code).to_string()),
        source.map(str::to_string),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_load_failures_use_the_default_messages() {
        let mut error = Error::new(ErrorCode::None);
        set_parse_failed(&mut error, Some("rules.conf"));
        assert_eq!(error.code, ErrorCode::RuleParseFailed);
        assert_eq!(
            error.message.as_deref(),
            Some("ModSecurity rule parsing failed")
        );
        assert_eq!(error.source.as_deref(), Some("rules.conf"));

        set_load_failed(&mut error, None);
        assert_eq!(error.code, ErrorCode::RuleLoadFailed);
        assert_eq!(
            error.message.as_deref(),
            Some("ModSecurity rule loading failed")
        );
        assert_eq!(error.source, None);
    }

    #[test]
    fn clear_resets_to_no_error() {
        let mut error = Error::with(ErrorCode::RuleLoadFailed, "x", "y");
        clear(&mut error);
        assert_eq!(error, Error::new(ErrorCode::None));
    }
}
