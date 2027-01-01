// SPDX-License-Identifier: Apache-2.0
//! Original V2 failure callback assertions against the real generated SDK.

use super::super::ffi;

#[test]
fn body_failure_owner_retains_only_an_uncommitted_actual_error_response() {
    for status in [400, 451, 500, 599] {
        assert_eq!(super::body_failure_owner_outcome(false, status, false), 1);
        assert_eq!(super::body_failure_owner_outcome(true, status, false), 2);
        assert_eq!(super::body_failure_owner_outcome(false, status, true), 2);
    }
    for status in [0, 200, 302, 399] {
        assert_eq!(super::body_failure_owner_outcome(false, status, false), 2);
    }
}

#[test]
fn body_failure_owner_rejects_missing_request_context_and_invalid_causes() {
    assert_eq!(
        unsafe { super::native_body_failure_owner(std::ptr::null_mut(), std::ptr::null_mut(), 2) },
        2
    );
    let mut request = ffi::request_st::default();
    for cause in [0, 6, 2] {
        assert_eq!(
            unsafe { super::native_body_failure_owner(&mut request, std::ptr::null_mut(), cause) },
            2
        );
    }
}
