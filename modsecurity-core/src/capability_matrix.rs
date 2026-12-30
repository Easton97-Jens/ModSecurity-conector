// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/capability_matrix.c` and its header.
//!
//! The evidence test each declared capability requires.
//! [`CapabilityFlag::None`] has none. The `_raw` functions take the raw C
//! enum value (see [`crate::capabilities`] for its 32-bit width); a combined
//! or unknown value has no required test, as in C.

use crate::capabilities::CapabilityFlag;

/// `msconnector_capability_required_test`: the required evidence test, or
/// `None` (C `NULL`) for [`CapabilityFlag::None`].
#[must_use]
pub const fn required_test(flag: CapabilityFlag) -> Option<&'static str> {
    match flag {
        CapabilityFlag::ConnectionMetadata => Some("connection metadata smoke"),
        CapabilityFlag::RequestHeaders => Some("phase1 request header rule test"),
        CapabilityFlag::RequestBodyBuffered => Some("phase2 request body rule test"),
        CapabilityFlag::RequestBodyStreaming => Some("request body streaming capability test"),
        CapabilityFlag::ResponseHeaders => Some("phase3 response header rule test"),
        CapabilityFlag::ResponseBodyBuffered => Some("phase4 response body rule test"),
        CapabilityFlag::ResponseBodyStreaming => Some("response body streaming capability test"),
        CapabilityFlag::AuditLogArtifacts => Some("audit log artifact exists"),
        CapabilityFlag::ErrorLogArtifacts => Some("error log artifact exists"),
        CapabilityFlag::RuleReload => Some("rule reload test"),
        CapabilityFlag::ConfigReload => Some("config reload test"),
        CapabilityFlag::CustomTransactionId => Some("transaction id visible in event/log output"),
        CapabilityFlag::Phase4HardAbort => Some("phase4 hard-abort-after-200 event test"),
        CapabilityFlag::Phase4RuleEvaluation => Some("phase4 rule-observed event test"),
        CapabilityFlag::Phase4PreCommitDeny => Some("phase4 pre-commit deny status test"),
        CapabilityFlag::LateInterventionLogOnly => Some("phase4 post-commit log-only event test"),
        CapabilityFlag::LateInterventionAbort => Some("phase4 post-commit abort event test"),
        CapabilityFlag::LateInterventionStatusMetadata => {
            Some("phase4 requested/original/visible status metadata test")
        }
        CapabilityFlag::None => None,
    }
}

/// `msconnector_capability_required_test` over the raw C value: a combined
/// or unknown value is `None` (C `NULL`), as in C.
#[must_use]
pub fn required_test_raw(flag: u32) -> Option<&'static str> {
    CapabilityFlag::from_raw(flag).and_then(required_test)
}

/// `msconnector_capability_has_required_test`.
#[must_use]
pub const fn has_required_test(flag: CapabilityFlag) -> bool {
    required_test(flag).is_some()
}

/// `msconnector_capability_has_required_test` over the raw C value.
#[must_use]
pub fn has_required_test_raw(flag: u32) -> bool {
    required_test_raw(flag).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn required_tests_match_c() {
        assert_eq!(
            required_test(CapabilityFlag::ConnectionMetadata),
            Some("connection metadata smoke")
        );
        assert_eq!(
            required_test(CapabilityFlag::RequestBodyStreaming),
            Some("request body streaming capability test")
        );
        assert_eq!(
            required_test(CapabilityFlag::CustomTransactionId),
            Some("transaction id visible in event/log output")
        );
        assert_eq!(
            required_test(CapabilityFlag::Phase4HardAbort),
            Some("phase4 hard-abort-after-200 event test")
        );
        assert_eq!(
            required_test(CapabilityFlag::LateInterventionStatusMetadata),
            Some("phase4 requested/original/visible status metadata test")
        );
        assert_eq!(required_test(CapabilityFlag::None), None);
    }

    #[test]
    fn every_single_flag_has_a_required_test() {
        for bit in 0..18 {
            assert!(has_required_test_raw(1 << bit), "bit {bit}");
        }
        assert!(!has_required_test(CapabilityFlag::None));
        assert!(has_required_test(CapabilityFlag::RuleReload));
    }

    #[test]
    fn raw_none_combined_and_unknown_have_no_test() {
        assert_eq!(required_test_raw(0), None);
        assert_eq!(required_test_raw(0b11), None);
        assert_eq!(required_test_raw(1 << 18), None);
        assert_eq!(required_test_raw(u32::MAX), None);
        assert_eq!(required_test_raw(1 << 9), Some("rule reload test"));
        assert!(!has_required_test_raw(0b11));
    }
}
