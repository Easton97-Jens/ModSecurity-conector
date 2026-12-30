// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/block_statuses.c` and its header.

use crate::http_status;

/// `MSCONNECTOR_DEFAULT_BLOCK_STATUS`
pub const DEFAULT_BLOCK_STATUS: i32 = 403;
/// `MSCONNECTOR_DEFAULT_ERROR_STATUS`
pub const DEFAULT_ERROR_STATUS: i32 = 500;
/// `MSCONNECTOR_DEFAULT_UNSUPPORTED_STATUS`
pub const DEFAULT_UNSUPPORTED_STATUS: i32 = 501;

/// `msconnector_block_status_support`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockStatusSupport {
    /// The block status being described.
    pub status: i32,
    /// The status can end the request phase.
    pub request_phase_supported: bool,
    /// The status can end the response phase.
    pub response_phase_supported: bool,
    /// A late intervention can still enforce this status.
    pub late_intervention_supported: bool,
}

/// `msconnector_block_status_is_allowed`.
#[must_use]
pub fn is_allowed(status: i32) -> bool {
    http_status::is_block_response(status)
}

/// `msconnector_block_status_normalize`.
///
/// C semantics: `0` falls back to the default block status, invalid or
/// not-allowed statuses fall back to the default error status, everything
/// else passes through.
#[must_use]
pub fn normalize(requested_status: i32) -> i32 {
    if requested_status == 0 {
        return DEFAULT_BLOCK_STATUS;
    }
    if !http_status::is_valid(requested_status) {
        return DEFAULT_ERROR_STATUS;
    }
    if !is_allowed(requested_status) {
        return DEFAULT_ERROR_STATUS;
    }
    requested_status
}

/// `msconnector_http_status_name`.
#[must_use]
pub fn http_status_name(status: i32) -> &'static str {
    if !http_status::is_valid(status) || http_status::info_find(status).is_none() {
        return "Unknown";
    }
    http_status::reason_phrase(status)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_matches_c() {
        assert_eq!(normalize(0), DEFAULT_BLOCK_STATUS);
        assert_eq!(normalize(403), 403);
        assert_eq!(normalize(503), 503);
        assert_eq!(normalize(200), DEFAULT_ERROR_STATUS); // allowed table says no
        assert_eq!(normalize(302), DEFAULT_ERROR_STATUS);
        assert_eq!(normalize(99), DEFAULT_ERROR_STATUS);
        assert_eq!(normalize(600), DEFAULT_ERROR_STATUS);
        assert_eq!(normalize(499), DEFAULT_ERROR_STATUS); // valid but not in table
    }

    #[test]
    fn allowed_matches_block_table() {
        assert!(is_allowed(403));
        assert!(is_allowed(401));
        assert!(!is_allowed(200));
        assert!(!is_allowed(99));
    }

    #[test]
    fn status_name_matches_c() {
        assert_eq!(http_status_name(403), "Forbidden");
        assert_eq!(http_status_name(203), "Unknown");
        assert_eq!(http_status_name(99), "Unknown");
        assert_eq!(http_status_name(600), "Unknown");
    }
}
