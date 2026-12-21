// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/config_parser.c` and its header.
//!
//! Fail-closed parsers for connector configuration values, C semantics
//! preserved:
//! - keyword tokens match exactly and ASCII case-insensitively (C-locale
//!   `tolower`); no whitespace trimming, the empty string never matches;
//! - decimals are ASCII digits only: no sign (not even `+`), no whitespace,
//!   leading zeros allowed, overflow past `SIZE_MAX` (`usize::MAX`) rejected;
//! - [`parse_size`] rejects `0`, [`parse_nonnegative_size`] accepts it;
//! - [`parse_http_status`] additionally requires `<= INT_MAX` and
//!   [`http_status::is_valid`];
//! - [`validate_content_type_token`] needs exactly one `/` with a non-empty
//!   type and subtype and rejects bytes `<= 0x20`, `0x7F` and `;`. Bytes
//!   `>= 0x80` are accepted, as in C.
//!
//! Mapping decisions: C returns `1`/`0` and writes the parsed value through
//! an optional out-pointer that stays untouched on failure; Rust returns
//! `Option` (`None` = C `0`). A C NULL input fails every parser; the Rust
//! parsers take `&str`, so that case is carried by the type system.
//!
//! Intended deviation from C: an interior NUL byte is rejected. C stops at
//! the first NUL (`"on\0x"` parses as `on`, `"12\0x"` as `12`, `"a/b\0;"`
//! validates as `a/b`); every Rust parser fails closed on such input, the
//! same policy as [`crate::headers`] and [`crate::transaction_id`].

use crate::http_status;
use crate::options::{BoolOption, Phase4Mode};

/// C `token_equals`: exact ASCII case-insensitive match without trimming;
/// an empty value never matches.
fn token_equals(value: &str, expected: &str) -> bool {
    !value.is_empty() && value.eq_ignore_ascii_case(expected)
}

/// `msconnector_parse_bool`: `on`/`true`/`1`/`yes` → [`BoolOption::On`],
/// `off`/`false`/`0`/`no` → [`BoolOption::Off`], anything else → `None`.
/// Never returns [`BoolOption::Unset`].
#[must_use]
pub fn parse_bool(value: &str) -> Option<BoolOption> {
    if ["on", "true", "1", "yes"]
        .iter()
        .any(|token| token_equals(value, token))
    {
        return Some(BoolOption::On);
    }
    if ["off", "false", "0", "no"]
        .iter()
        .any(|token| token_equals(value, token))
    {
        return Some(BoolOption::Off);
    }
    None
}

/// `msconnector_parse_phase4_mode`: `off`/`safe`/`strict`, anything else →
/// `None`. Never returns [`Phase4Mode::Unset`].
#[must_use]
pub fn parse_phase4_mode(value: &str) -> Option<Phase4Mode> {
    if token_equals(value, "off") {
        return Some(Phase4Mode::Off);
    }
    if token_equals(value, "safe") {
        return Some(Phase4Mode::Safe);
    }
    if token_equals(value, "strict") {
        return Some(Phase4Mode::Strict);
    }
    None
}

/// C `parse_decimal`: ASCII digits only, `SIZE_MAX` overflow check, optional
/// rejection of zero. Deliberately not `str::parse::<usize>`, which accepts
/// a leading `+`.
fn parse_decimal(value: &str, require_positive: bool) -> Option<usize> {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes[0] == b'+' || bytes[0] == b'-' {
        return None;
    }
    let mut result: usize = 0;
    for &ch in bytes {
        if !ch.is_ascii_digit() {
            return None;
        }
        let digit = usize::from(ch - b'0');
        if result > (usize::MAX - digit) / 10 {
            return None;
        }
        result = result * 10 + digit;
    }
    if require_positive && result == 0 {
        return None;
    }
    Some(result)
}

/// `msconnector_parse_size`: positive decimal size (`0` is rejected).
#[must_use]
pub fn parse_size(value: &str) -> Option<usize> {
    parse_decimal(value, true)
}

/// `msconnector_parse_nonnegative_size`: decimal size, `0` accepted.
#[must_use]
pub fn parse_nonnegative_size(value: &str) -> Option<usize> {
    parse_decimal(value, false)
}

/// `msconnector_parse_http_status`: positive decimal `<= INT_MAX` that is a
/// valid HTTP status (`100..=599`, see [`http_status::is_valid`]).
#[must_use]
pub fn parse_http_status(value: &str) -> Option<i32> {
    let parsed = parse_decimal(value, true)?;
    let status = i32::try_from(parsed).ok()?;
    if !http_status::is_valid(status) {
        return None;
    }
    Some(status)
}

/// `msconnector_validate_content_type_token`: `type/subtype` with exactly
/// one `/`, both parts non-empty, no byte `<= 0x20`, no `0x7F`, no `;`.
/// Bytes `>= 0x80` are accepted (C behavior kept).
#[must_use]
pub fn validate_content_type_token(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let mut slash_seen = false;
    let mut type_len: usize = 0;
    let mut subtype_len: usize = 0;
    for &ch in bytes {
        if ch <= 32 || ch == 127 || ch == b';' {
            return false;
        }
        if ch == b'/' {
            if slash_seen {
                return false;
            }
            slash_seen = true;
            continue;
        }
        if slash_seen {
            subtype_len += 1;
        } else {
            type_len += 1;
        }
    }
    slash_seen && type_len > 0 && subtype_len > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bool_tokens_match_c() {
        for on in [
            "on", "ON", "On", "oN", "true", "TRUE", "TrUe", "1", "yes", "YES",
        ] {
            assert_eq!(parse_bool(on), Some(BoolOption::On), "{on:?}");
        }
        for off in ["off", "OFF", "Off", "false", "FALSE", "0", "no", "NO", "nO"] {
            assert_eq!(parse_bool(off), Some(BoolOption::Off), "{off:?}");
        }
        for bad in [
            "", " on", "on ", "o", "onn", "of", "offf", "y", "n", "t", "f", "2", "01", "00", "+1",
            "-0", "enable", "\ton", "on\n", "\u{e9}",
        ] {
            assert_eq!(parse_bool(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn phase4_tokens_match_c() {
        assert_eq!(parse_phase4_mode("off"), Some(Phase4Mode::Off));
        assert_eq!(parse_phase4_mode("OFF"), Some(Phase4Mode::Off));
        assert_eq!(parse_phase4_mode("safe"), Some(Phase4Mode::Safe));
        assert_eq!(parse_phase4_mode("SaFe"), Some(Phase4Mode::Safe));
        assert_eq!(parse_phase4_mode("strict"), Some(Phase4Mode::Strict));
        assert_eq!(parse_phase4_mode("STRICT"), Some(Phase4Mode::Strict));
        for bad in [
            "", "on", "0", "1", "false", " safe", "safe ", "stric", "strictly",
        ] {
            assert_eq!(parse_phase4_mode(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn size_parsers_match_c() {
        assert_eq!(parse_size("1"), Some(1));
        assert_eq!(parse_size("0010"), Some(10));
        assert_eq!(parse_size("0"), None);
        assert_eq!(parse_size("000"), None);
        assert_eq!(parse_nonnegative_size("0"), Some(0));
        assert_eq!(parse_nonnegative_size("000"), Some(0));
        assert_eq!(parse_nonnegative_size("4096"), Some(4096));

        for bad in [
            "", "+1", "-1", "+0", "-0", " 1", "1 ", "1\t", "1a", "a1", "0x10", "1e3", "1.0",
            "1_000", "\u{661}",
        ] {
            assert_eq!(parse_size(bad), None, "{bad:?}");
            assert_eq!(parse_nonnegative_size(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn size_overflow_boundary_matches_c() {
        let max = usize::MAX.to_string();
        assert_eq!(parse_size(&max), Some(usize::MAX));
        assert_eq!(parse_nonnegative_size(&max), Some(usize::MAX));
        assert_eq!(
            parse_size(&format!("000{max}")),
            Some(usize::MAX),
            "leading zeros do not count towards overflow"
        );

        let max_minus_one = (usize::MAX - 1).to_string();
        assert_eq!(parse_size(&max_minus_one), Some(usize::MAX - 1));

        // SIZE_MAX + 1 and SIZE_MAX * 10 overflow.
        let mut over = max.clone().into_bytes();
        *over.last_mut().expect("non-empty") += 1;
        let over = String::from_utf8(over).expect("ascii");
        assert_eq!(parse_size(&over), None);
        assert_eq!(parse_nonnegative_size(&over), None);
        assert_eq!(parse_size(&format!("{max}0")), None);
    }

    #[test]
    fn http_status_parser_matches_c() {
        assert_eq!(parse_http_status("100"), Some(100));
        assert_eq!(parse_http_status("403"), Some(403));
        assert_eq!(parse_http_status("0403"), Some(403));
        assert_eq!(parse_http_status("599"), Some(599));
        assert_eq!(parse_http_status("299"), Some(299));
        for bad in [
            "",
            "0",
            "000",
            "99",
            "600",
            "+403",
            "-403",
            " 403",
            "403 ",
            "4o3",
            "2147483647",
            "2147483648",
            "4294967295",
            "4294967296",
            "4294967699",
        ] {
            assert_eq!(parse_http_status(bad), None, "{bad:?}");
        }
        assert_eq!(parse_http_status(&usize::MAX.to_string()), None);
    }

    #[test]
    fn content_type_token_matches_c() {
        for good in [
            "text/html",
            "a/b",
            "application/vnd.api+json",
            "*/*",
            "text/\u{e9}",
            "\u{e9}/\u{e9}",
            "a\"b/c(d)",
            "a=b/c,d",
            "~/~",
        ] {
            assert!(validate_content_type_token(good), "{good:?}");
        }
        for bad in [
            "",
            "/",
            "text",
            "text/",
            "/html",
            "text//html",
            "a/b/c",
            "text/html;charset=utf-8",
            "text/html;",
            ";/b",
            "text /html",
            "text/ html",
            " text/html",
            "text/html ",
            "text\t/html",
            "a\u{7f}/b",
            "a/\u{1f}",
            "a/\n",
        ] {
            assert!(!validate_content_type_token(bad), "{bad:?}");
        }
    }

    #[test]
    fn interior_nul_is_rejected_not_truncated() {
        // Intended deviation: C stops at the first NUL and would accept all
        // of these (as "on", "off", "safe", "12", "403" and "a/b").
        assert_eq!(parse_bool("on\0x"), None);
        assert_eq!(parse_bool("off\0"), None);
        assert_eq!(parse_phase4_mode("safe\0x"), None);
        assert_eq!(parse_size("12\0x"), None);
        assert_eq!(parse_nonnegative_size("0\0"), None);
        assert_eq!(parse_http_status("403\0"), None);
        assert!(!validate_content_type_token("a/b\0;"));
        assert!(!validate_content_type_token("a/b\0"));
        // A leading NUL is the empty C string, which fails in C as well.
        assert_eq!(parse_bool("\0"), None);
        assert!(!validate_content_type_token("\0a/b"));
    }
}
