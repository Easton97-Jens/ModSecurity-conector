//! Port of `common/src/status.c` and `common/include/msconnector/status.h`.
//!
//! Connector-neutral decision status. The numeric values are part of the
//! contract (they appear in serialized evidence), so the discriminants are
//! pinned to the C enum.

/// `enum msconnector_status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Status {
    /// `MSCONNECTOR_STATUS_OK`
    Ok = 0,
    /// `MSCONNECTOR_STATUS_ERROR`
    Error = 1,
    /// `MSCONNECTOR_STATUS_BLOCKED`
    Blocked = 2,
    /// `MSCONNECTOR_STATUS_UNSUPPORTED`
    Unsupported = 3,
}

impl Status {
    /// `msconnector_status_name`. Unknown values map to `"error"` in C; the
    /// Rust enum is closed, so the mapping is exhaustive.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Error => "error",
            Status::Blocked => "blocked",
            Status::Unsupported => "unsupported",
        }
    }
}

/// `msconnector_status_from_result`: map a host-reported result string to a
/// status. `None` (C `NULL`) maps to [`Status::Error`].
///
/// Accepted result strings: `"pass"` → [`Status::Ok`], `"blocked"` →
/// [`Status::Blocked`], `"skipped"`/`"not_executable"` →
/// [`Status::Unsupported`], anything else → [`Status::Error`].
#[must_use]
pub fn status_from_result(result_status: Option<&str>) -> Status {
    match result_status {
        None => Status::Error,
        Some("pass") => Status::Ok,
        Some("blocked") => Status::Blocked,
        Some("skipped") | Some("not_executable") => Status::Unsupported,
        Some(_) => Status::Error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_match_c_table() {
        assert_eq!(Status::Ok.name(), "ok");
        assert_eq!(Status::Error.name(), "error");
        assert_eq!(Status::Blocked.name(), "blocked");
        assert_eq!(Status::Unsupported.name(), "unsupported");
    }

    #[test]
    fn result_mapping_matches_c() {
        assert_eq!(status_from_result(None), Status::Error);
        assert_eq!(status_from_result(Some("pass")), Status::Ok);
        assert_eq!(status_from_result(Some("blocked")), Status::Blocked);
        assert_eq!(status_from_result(Some("skipped")), Status::Unsupported);
        assert_eq!(
            status_from_result(Some("not_executable")),
            Status::Unsupported
        );
        assert_eq!(status_from_result(Some("")), Status::Error);
        assert_eq!(status_from_result(Some("PASS")), Status::Error);
    }
}
