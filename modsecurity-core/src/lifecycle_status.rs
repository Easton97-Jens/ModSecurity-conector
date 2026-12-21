// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/lifecycle_status.c` and its header.
//!
//! Status vocabulary only; no current connector status is implied by these
//! enums. The discriminants are pinned to the C enums.
//!
//! Not expressible in Rust: C returns `"unknown"` for a value outside the
//! declared enumerators. The Rust enums are closed, so the three name
//! functions are exhaustive and never return `"unknown"`.

/// `msconnector_build_status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum BuildStatus {
    /// `MSCONNECTOR_BUILD_STATUS_NOT_STARTED`
    NotStarted = 0,
    /// `MSCONNECTOR_BUILD_STATUS_STARTER`
    Starter = 1,
    /// `MSCONNECTOR_BUILD_STATUS_COMPILES`
    Compiles = 2,
    /// `MSCONNECTOR_BUILD_STATUS_LINKS`
    Links = 3,
    /// `MSCONNECTOR_BUILD_STATUS_RUNTIME_READY`
    RuntimeReady = 4,
}

/// `msconnector_runtime_status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum RuntimeStatus {
    /// `MSCONNECTOR_RUNTIME_STATUS_NOT_VERIFIED`
    NotVerified = 0,
    /// `MSCONNECTOR_RUNTIME_STATUS_SELF_TEST_ONLY`
    SelfTestOnly = 1,
    /// `MSCONNECTOR_RUNTIME_STATUS_SMOKE_VERIFIED`
    SmokeVerified = 2,
    /// `MSCONNECTOR_RUNTIME_STATUS_MATRIX_VERIFIED`
    MatrixVerified = 3,
}

/// `msconnector_verification_status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum VerificationStatus {
    /// `MSCONNECTOR_VERIFICATION_STATUS_NONE`
    None = 0,
    /// `MSCONNECTOR_VERIFICATION_STATUS_STATIC_ONLY`
    StaticOnly = 1,
    /// `MSCONNECTOR_VERIFICATION_STATUS_SELF_TEST`
    SelfTest = 2,
    /// `MSCONNECTOR_VERIFICATION_STATUS_RUNTIME_SMOKE`
    RuntimeSmoke = 3,
    /// `MSCONNECTOR_VERIFICATION_STATUS_FULL_MATRIX`
    FullMatrix = 4,
}

/// `msconnector_build_status_name`.
#[must_use]
pub fn build_status_name(status: BuildStatus) -> &'static str {
    match status {
        BuildStatus::NotStarted => "not_started",
        BuildStatus::Starter => "starter",
        BuildStatus::Compiles => "compiles",
        BuildStatus::Links => "links",
        BuildStatus::RuntimeReady => "runtime_ready",
    }
}

/// `msconnector_runtime_status_name`.
#[must_use]
pub fn runtime_status_name(status: RuntimeStatus) -> &'static str {
    match status {
        RuntimeStatus::NotVerified => "not_verified",
        RuntimeStatus::SelfTestOnly => "self_test_only",
        RuntimeStatus::SmokeVerified => "smoke_verified",
        RuntimeStatus::MatrixVerified => "matrix_verified",
    }
}

/// `msconnector_verification_status_name`.
#[must_use]
pub fn verification_status_name(status: VerificationStatus) -> &'static str {
    match status {
        VerificationStatus::None => "none",
        VerificationStatus::StaticOnly => "static_only",
        VerificationStatus::SelfTest => "self_test",
        VerificationStatus::RuntimeSmoke => "runtime_smoke",
        VerificationStatus::FullMatrix => "full_matrix",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_status_matches_c() {
        let table = [
            (BuildStatus::NotStarted, 0, "not_started"),
            (BuildStatus::Starter, 1, "starter"),
            (BuildStatus::Compiles, 2, "compiles"),
            (BuildStatus::Links, 3, "links"),
            (BuildStatus::RuntimeReady, 4, "runtime_ready"),
        ];
        for (status, value, name) in table {
            assert_eq!(status as i32, value);
            assert_eq!(build_status_name(status), name);
        }
    }

    #[test]
    fn runtime_status_matches_c() {
        let table = [
            (RuntimeStatus::NotVerified, 0, "not_verified"),
            (RuntimeStatus::SelfTestOnly, 1, "self_test_only"),
            (RuntimeStatus::SmokeVerified, 2, "smoke_verified"),
            (RuntimeStatus::MatrixVerified, 3, "matrix_verified"),
        ];
        for (status, value, name) in table {
            assert_eq!(status as i32, value);
            assert_eq!(runtime_status_name(status), name);
        }
    }

    #[test]
    fn verification_status_matches_c() {
        let table = [
            (VerificationStatus::None, 0, "none"),
            (VerificationStatus::StaticOnly, 1, "static_only"),
            (VerificationStatus::SelfTest, 2, "self_test"),
            (VerificationStatus::RuntimeSmoke, 3, "runtime_smoke"),
            (VerificationStatus::FullMatrix, 4, "full_matrix"),
        ];
        for (status, value, name) in table {
            assert_eq!(status as i32, value);
            assert_eq!(verification_status_name(status), name);
        }
    }
}
