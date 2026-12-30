// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/resource_limits.c` and its header.
//!
//! Per-connector resource limits. The defaults are the [`crate::limits`]
//! ceilings; a valid set has every field `> 0` and `<=` its ceiling, so a
//! connector can only tighten the Common limits, never relax them.
//!
//! Mapping decisions: C `NULL` limits map to `None` and fail every check, as
//! in C. Headers are a slice of [`Header`]; the C states "`header_count > 0`
//! with `headers == NULL`", "`name == NULL`" and "`value == NULL` with
//! `value_size > 0`" are rejected by C and cannot be represented here, so an
//! adapter that converts C headers in one of those states must reject them
//! itself. A `None` header value counts as `value_size == 0`, the only NULL
//! value C accepts.

use crate::headers::Header;
use crate::limits::{
    MAX_EVENT_JSON_BYTES, MAX_HEADER_COUNT, MAX_HEADER_NAME_LENGTH, MAX_HEADER_VALUE_LENGTH,
    MAX_LOG_MESSAGE_LENGTH, MAX_RULE_ID_LENGTH, MAX_TOTAL_HEADER_BYTES, MAX_TRANSACTION_ID_LENGTH,
};

/// `msconnector_resource_limits`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceLimits {
    /// Maximum number of headers (ceiling [`MAX_HEADER_COUNT`]).
    pub max_header_count: usize,
    /// Maximum header name size in bytes (ceiling [`MAX_HEADER_NAME_LENGTH`]).
    pub max_header_name_size: usize,
    /// Maximum header value size in bytes (ceiling
    /// [`MAX_HEADER_VALUE_LENGTH`]).
    pub max_header_value_size: usize,
    /// Maximum sum of all header name and value bytes (ceiling
    /// [`MAX_TOTAL_HEADER_BYTES`]).
    pub max_total_header_bytes: usize,
    /// Maximum event JSON size (ceiling [`MAX_EVENT_JSON_BYTES`]).
    pub max_event_json_bytes: usize,
    /// Maximum transaction id length (ceiling [`MAX_TRANSACTION_ID_LENGTH`]).
    pub max_transaction_id_length: usize,
    /// Maximum rule id length (ceiling [`MAX_RULE_ID_LENGTH`]).
    pub max_rule_id_length: usize,
    /// Maximum log message length (ceiling [`MAX_LOG_MESSAGE_LENGTH`]).
    pub max_log_message_length: usize,
}

impl ResourceLimits {
    /// `msconnector_resource_limits_init`: every field at its
    /// [`crate::limits`] ceiling. The C no-op for a `NULL` limits pointer
    /// has no counterpart.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            max_header_count: MAX_HEADER_COUNT,
            max_header_name_size: MAX_HEADER_NAME_LENGTH,
            max_header_value_size: MAX_HEADER_VALUE_LENGTH,
            max_total_header_bytes: MAX_TOTAL_HEADER_BYTES,
            max_event_json_bytes: MAX_EVENT_JSON_BYTES,
            max_transaction_id_length: MAX_TRANSACTION_ID_LENGTH,
            max_rule_id_length: MAX_RULE_ID_LENGTH,
            max_log_message_length: MAX_LOG_MESSAGE_LENGTH,
        }
    }
}

impl Default for ResourceLimits {
    /// Same as [`ResourceLimits::new`].
    fn default() -> Self {
        Self::new()
    }
}

/// `limit > 0 && limit <= ceiling`.
const fn within(limit: usize, ceiling: usize) -> bool {
    limit > 0 && limit <= ceiling
}

/// `msconnector_resource_limits_validate`: `limits` is present and every
/// field is `> 0` and `<=` its [`crate::limits`] ceiling.
#[must_use]
pub fn validate(limits: Option<&ResourceLimits>) -> bool {
    limits.is_some_and(|limits| {
        within(limits.max_header_count, MAX_HEADER_COUNT)
            && within(limits.max_header_name_size, MAX_HEADER_NAME_LENGTH)
            && within(limits.max_header_value_size, MAX_HEADER_VALUE_LENGTH)
            && within(limits.max_total_header_bytes, MAX_TOTAL_HEADER_BYTES)
            && within(limits.max_event_json_bytes, MAX_EVENT_JSON_BYTES)
            && within(limits.max_transaction_id_length, MAX_TRANSACTION_ID_LENGTH)
            && within(limits.max_rule_id_length, MAX_RULE_ID_LENGTH)
            && within(limits.max_log_message_length, MAX_LOG_MESSAGE_LENGTH)
    })
}

/// `msconnector_resource_limits_headers_ok`: `limits` is valid (see
/// [`validate`]), there are at most `max_header_count` headers, every name
/// is `1..=max_header_name_size` bytes, every value at most
/// `max_header_value_size` bytes, and the running total of name and value
/// bytes never exceeds `max_total_header_bytes`.
///
/// The total is checked before each addition against the remaining budget
/// (`size > max - total`), as in C, so it cannot overflow. Header names are
/// not checked for valid bytes here (see
/// [`crate::request_helpers::header_is_valid`]).
#[must_use]
pub fn headers_ok(headers: &[Header], limits: Option<&ResourceLimits>) -> bool {
    let Some(limits) = limits.filter(|limits| validate(Some(limits))) else {
        return false;
    };
    if headers.len() > limits.max_header_count {
        return false;
    }
    let mut total: usize = 0;
    for header in headers {
        let name_size = header.name.len();
        let value_size = header.value.map_or(0, <[u8]>::len);
        if name_size == 0
            || name_size > limits.max_header_name_size
            || value_size > limits.max_header_value_size
        {
            return false;
        }
        // Invariant: total <= max_total_header_bytes, so the subtractions
        // cannot underflow.
        if name_size > limits.max_total_header_bytes - total {
            return false;
        }
        total += name_size;
        if value_size > limits.max_total_header_bytes - total {
            return false;
        }
        total += value_size;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header<'a>(name: &'a [u8], value: Option<&'a [u8]>) -> Header<'a> {
        Header { name, value }
    }

    #[test]
    fn defaults_are_the_limits_ceilings() {
        let limits = ResourceLimits::new();
        assert_eq!(limits.max_header_count, 256);
        assert_eq!(limits.max_header_name_size, 256);
        assert_eq!(limits.max_header_value_size, 8192);
        assert_eq!(limits.max_total_header_bytes, 65536);
        assert_eq!(limits.max_event_json_bytes, 16384);
        assert_eq!(limits.max_transaction_id_length, 128);
        assert_eq!(limits.max_rule_id_length, 128);
        assert_eq!(limits.max_log_message_length, 1024);
        assert_eq!(ResourceLimits::default(), limits);
        assert!(validate(Some(&limits)));
    }

    #[test]
    fn validate_requires_every_field_in_one_to_ceiling() {
        assert!(!validate(None));
        let setters: [fn(&mut ResourceLimits, usize); 8] = [
            |l, v| l.max_header_count = v,
            |l, v| l.max_header_name_size = v,
            |l, v| l.max_header_value_size = v,
            |l, v| l.max_total_header_bytes = v,
            |l, v| l.max_event_json_bytes = v,
            |l, v| l.max_transaction_id_length = v,
            |l, v| l.max_rule_id_length = v,
            |l, v| l.max_log_message_length = v,
        ];
        let ceilings = [256, 256, 8192, 65536, 16384, 128, 128, 1024];
        for (set, ceiling) in setters.iter().zip(ceilings) {
            for (value, expected) in [
                (0, false),
                (1, true),
                (ceiling - 1, true),
                (ceiling, true),
                (ceiling + 1, false),
                (usize::MAX, false),
            ] {
                let mut limits = ResourceLimits::new();
                set(&mut limits, value);
                assert_eq!(validate(Some(&limits)), expected, "{value} vs {ceiling}");
            }
        }
    }

    #[test]
    fn headers_ok_rejects_invalid_or_missing_limits() {
        let headers = [header(b"a", Some(b"b"))];
        assert!(!headers_ok(&headers, None));
        assert!(!headers_ok(&[], None));
        let mut limits = ResourceLimits::new();
        limits.max_rule_id_length = 0;
        assert!(!headers_ok(&headers, Some(&limits)));
        assert!(!headers_ok(&[], Some(&limits)));
        assert!(headers_ok(&[], Some(&ResourceLimits::new())));
    }

    #[test]
    fn headers_ok_count_boundary() {
        let mut limits = ResourceLimits::new();
        limits.max_header_count = 3;
        let one = header(b"a", Some(b"1"));
        assert!(headers_ok(&[one; 3], Some(&limits)));
        assert!(!headers_ok(&[one; 4], Some(&limits)));
        let defaults = ResourceLimits::new();
        assert!(headers_ok(&[one; 256], Some(&defaults)));
        assert!(!headers_ok(&[one; 257], Some(&defaults)));
    }

    #[test]
    fn headers_ok_name_and_value_size_boundaries() {
        let limits = ResourceLimits::new();
        let name_max = [b'n'; 256];
        let name_over = [b'n'; 257];
        let value_max = [b'v'; 8192];
        let value_over = [b'v'; 8193];
        assert!(headers_ok(&[header(&name_max, None)], Some(&limits)));
        assert!(!headers_ok(&[header(&name_over, None)], Some(&limits)));
        assert!(!headers_ok(&[header(b"", Some(b"v"))], Some(&limits)));
        assert!(headers_ok(&[header(b"n", Some(&value_max))], Some(&limits)));
        assert!(!headers_ok(
            &[header(b"n", Some(&value_over))],
            Some(&limits)
        ));
        assert!(headers_ok(&[header(b"n", Some(b""))], Some(&limits)));
        assert!(headers_ok(&[header(b"n", None)], Some(&limits)));
    }

    #[test]
    fn headers_ok_running_total_boundary() {
        let mut limits = ResourceLimits::new();
        limits.max_total_header_bytes = 10;
        // 3 + 2 + 3 + 2 = 10: exactly at the limit.
        let at = [header(b"abc", Some(b"12")), header(b"def", Some(b"34"))];
        assert!(headers_ok(&at, Some(&limits)));
        // The final value pushes the total to 11.
        let value_over = [header(b"abc", Some(b"12")), header(b"def", Some(b"345"))];
        assert!(!headers_ok(&value_over, Some(&limits)));
        // The second name alone pushes the total to 11.
        let name_over = [header(b"abc", Some(b"1234")), header(b"defg", Some(b""))];
        assert!(!headers_ok(&name_over, Some(&limits)));
        // Value budget check: 10 name bytes leave no room for one value byte.
        let full_name = [header(b"0123456789", Some(b"x"))];
        assert!(!headers_ok(&full_name, Some(&limits)));
        let full_name_no_value = [header(b"0123456789", None)];
        assert!(headers_ok(&full_name_no_value, Some(&limits)));
    }

    #[test]
    fn headers_ok_default_total_ceiling() {
        // 8 headers of 256 + 8192 bytes = 67584 > 65536; 7 fit (59136).
        let limits = ResourceLimits::new();
        let name = [b'n'; 256];
        let value = [b'v'; 8192];
        let big = header(&name, Some(&value));
        assert!(headers_ok(&[big; 7], Some(&limits)));
        assert!(!headers_ok(&[big; 8], Some(&limits)));
    }
}
