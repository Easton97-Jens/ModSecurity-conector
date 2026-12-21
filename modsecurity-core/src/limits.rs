// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/limits.c` and its header.
//!
//! Connector-neutral size limits. The C macros (`unsigned int` literals,
//! e.g. `256U`) become `usize` constants; the C getters return `size_t`, so
//! the getter functions return `usize`.

/// `MSCONNECTOR_MAX_HEADER_COUNT`
pub const MAX_HEADER_COUNT: usize = 256;
/// `MSCONNECTOR_MAX_HEADER_NAME_LENGTH`
pub const MAX_HEADER_NAME_LENGTH: usize = 256;
/// `MSCONNECTOR_MAX_HEADER_VALUE_LENGTH`
pub const MAX_HEADER_VALUE_LENGTH: usize = 8192;
/// `MSCONNECTOR_MAX_TOTAL_HEADER_BYTES`
pub const MAX_TOTAL_HEADER_BYTES: usize = 65536;
/// `MSCONNECTOR_MAX_EVENT_JSON_BYTES`
pub const MAX_EVENT_JSON_BYTES: usize = 16384;
/// `MSCONNECTOR_MAX_TRANSACTION_ID_LENGTH`
pub const MAX_TRANSACTION_ID_LENGTH: usize = 128;
/// `MSCONNECTOR_MAX_RULE_ID_LENGTH`
pub const MAX_RULE_ID_LENGTH: usize = 128;
/// `MSCONNECTOR_MAX_LOG_MESSAGE_LENGTH`
pub const MAX_LOG_MESSAGE_LENGTH: usize = 1024;
/// `MSCONNECTOR_MAX_PATH_LENGTH`
pub const MAX_PATH_LENGTH: usize = 4096;
/// `MSCONNECTOR_MAX_JSON_FIELD_LENGTH`
pub const MAX_JSON_FIELD_LENGTH: usize = 1024;

/// `msconnector_limit_header_count`.
#[must_use]
pub const fn header_count() -> usize {
    MAX_HEADER_COUNT
}

/// `msconnector_limit_header_name_length`.
#[must_use]
pub const fn header_name_length() -> usize {
    MAX_HEADER_NAME_LENGTH
}

/// `msconnector_limit_header_value_length`.
#[must_use]
pub const fn header_value_length() -> usize {
    MAX_HEADER_VALUE_LENGTH
}

/// `msconnector_limit_total_header_bytes`.
#[must_use]
pub const fn total_header_bytes() -> usize {
    MAX_TOTAL_HEADER_BYTES
}

/// `msconnector_limit_event_json_bytes`.
#[must_use]
pub const fn event_json_bytes() -> usize {
    MAX_EVENT_JSON_BYTES
}

/// `msconnector_limit_transaction_id_length`.
#[must_use]
pub const fn transaction_id_length() -> usize {
    MAX_TRANSACTION_ID_LENGTH
}

/// `msconnector_limit_rule_id_length`.
#[must_use]
pub const fn rule_id_length() -> usize {
    MAX_RULE_ID_LENGTH
}

/// `msconnector_limit_log_message_length`.
#[must_use]
pub const fn log_message_length() -> usize {
    MAX_LOG_MESSAGE_LENGTH
}

/// `msconnector_limit_path_length`.
#[must_use]
pub const fn path_length() -> usize {
    MAX_PATH_LENGTH
}

/// `msconnector_limit_json_field_length`.
#[must_use]
pub const fn json_field_length() -> usize {
    MAX_JSON_FIELD_LENGTH
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_c() {
        assert_eq!(MAX_HEADER_COUNT, 256);
        assert_eq!(MAX_HEADER_NAME_LENGTH, 256);
        assert_eq!(MAX_HEADER_VALUE_LENGTH, 8192);
        assert_eq!(MAX_TOTAL_HEADER_BYTES, 65536);
        assert_eq!(MAX_EVENT_JSON_BYTES, 16384);
        assert_eq!(MAX_TRANSACTION_ID_LENGTH, 128);
        assert_eq!(MAX_RULE_ID_LENGTH, 128);
        assert_eq!(MAX_LOG_MESSAGE_LENGTH, 1024);
        assert_eq!(MAX_PATH_LENGTH, 4096);
        assert_eq!(MAX_JSON_FIELD_LENGTH, 1024);
    }

    #[test]
    fn getters_return_constants() {
        assert_eq!(header_count(), 256);
        assert_eq!(header_name_length(), 256);
        assert_eq!(header_value_length(), 8192);
        assert_eq!(total_header_bytes(), 65536);
        assert_eq!(event_json_bytes(), 16384);
        assert_eq!(transaction_id_length(), 128);
        assert_eq!(rule_id_length(), 128);
        assert_eq!(log_message_length(), 1024);
        assert_eq!(path_length(), 4096);
        assert_eq!(json_field_length(), 1024);
    }
}
