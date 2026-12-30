// SPDX-License-Identifier: Apache-2.0
//! Port of `common/include/msconnector/native_result.h` (header-only
//! `static inline` helpers).
//!
//! Classification of raw libModSecurity results:
//! - the byte-append calls `msc_append_request_body()` and
//!   `msc_append_response_body()` return `1` when the bytes were accepted and
//!   `0` when the configured `ProcessPartial` body limit was reached. `0` is
//!   not a failure and not an allow decision: with `Reject` the engine
//!   returns `1` and leaves an intervention pending, so the caller must still
//!   collect the intervention and finish the phase exactly once;
//! - phase evaluation (`msc_process_*`) succeeds only with `1`; a failed
//!   end-of-stream evaluation must never become a partial, allow or log-only
//!   result.
//!
//! Do not apply the body contract to `msc_request_body_from_file()`, where
//! `0` can also be an I/O or allocation failure.
//!
//! The Rust engine binding (`modsecurity-rs`) applies the same rules in its
//! own wrappers; these functions are for raw results.

/// `msconnector_native_body_result`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum NativeBodyResult {
    /// `MSCONNECTOR_NATIVE_BODY_FAILURE`: negative or unexpected positive.
    Failure = -1,
    /// `MSCONNECTOR_NATIVE_BODY_PARTIAL`: `ProcessPartial` limit reached.
    Partial = 0,
    /// `MSCONNECTOR_NATIVE_BODY_SUCCESS`: the bytes were accepted.
    Success = 1,
}

/// `msconnector_native_body_result_classify`: `0` is
/// [`NativeBodyResult::Partial`], `1` is [`NativeBodyResult::Success`], every
/// other value (negative or an unexpected positive) is
/// [`NativeBodyResult::Failure`].
#[must_use]
pub const fn classify(result: i32) -> NativeBodyResult {
    match result {
        0 => NativeBodyResult::Partial,
        1 => NativeBodyResult::Success,
        _ => NativeBodyResult::Failure,
    }
}

/// `msconnector_native_body_append_can_continue`: the append result is not a
/// failure (`0` or `1`).
#[must_use]
pub const fn body_append_can_continue(result: i32) -> bool {
    !matches!(classify(result), NativeBodyResult::Failure)
}

/// `msconnector_native_phase_succeeded`: only `1` is success.
#[must_use]
pub const fn phase_succeeded(result: i32) -> bool {
    result == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discriminants_match_c() {
        assert_eq!(NativeBodyResult::Failure as i32, -1);
        assert_eq!(NativeBodyResult::Partial as i32, 0);
        assert_eq!(NativeBodyResult::Success as i32, 1);
    }

    #[test]
    fn body_results() {
        assert_eq!(classify(0), NativeBodyResult::Partial);
        assert_eq!(classify(1), NativeBodyResult::Success);
        for result in [-1, 2, i32::MIN, i32::MAX] {
            assert_eq!(classify(result), NativeBodyResult::Failure);
            assert!(!body_append_can_continue(result));
        }
        assert!(body_append_can_continue(0));
        assert!(body_append_can_continue(1));
    }

    #[test]
    fn only_one_is_phase_success() {
        assert!(phase_succeeded(1));
        for result in [0, -1, 2, i32::MIN, i32::MAX] {
            assert!(!phase_succeeded(result));
        }
    }
}
