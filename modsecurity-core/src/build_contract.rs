// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/build_contract.c` and its header.
//!
//! The standard `make` targets every connector build exposes, in C table
//! order.
//!
//! Intended deviation from C: a target name is compared in full. C stops at
//! the first NUL byte (`strcmp`), so `"clean\0x"` is a standard target in C
//! but not here. Failing closed on such input is the crate-wide policy (see
//! `headers` and `transaction_id`).

const TARGETS: [&str; 7] = [
    "build-metadata",
    "build-starter",
    "build-runtime",
    "self-test",
    "self-test-runtime",
    "smoke",
    "clean",
];

/// `msconnector_build_contract_target_name`: the target at `index`, or
/// `None` (C `NULL`) when `index` is out of range.
#[must_use]
pub fn target_name(index: u32) -> Option<&'static str> {
    usize::try_from(index)
        .ok()
        .and_then(|index| TARGETS.get(index))
        .copied()
}

/// `msconnector_build_contract_target_count`.
#[must_use]
pub const fn target_count() -> usize {
    TARGETS.len()
}

/// `msconnector_build_contract_target_is_standard`. `None` (C `NULL`) is not
/// a standard target; the comparison is exact and case-sensitive.
#[must_use]
pub fn target_is_standard(name: Option<&str>) -> bool {
    name.is_some_and(|name| TARGETS.contains(&name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_match_c_table() {
        assert_eq!(target_count(), 7);
        assert_eq!(target_name(0), Some("build-metadata"));
        assert_eq!(target_name(1), Some("build-starter"));
        assert_eq!(target_name(2), Some("build-runtime"));
        assert_eq!(target_name(3), Some("self-test"));
        assert_eq!(target_name(4), Some("self-test-runtime"));
        assert_eq!(target_name(5), Some("smoke"));
        assert_eq!(target_name(6), Some("clean"));
    }

    #[test]
    fn out_of_range_index_is_none() {
        assert_eq!(target_name(7), None);
        assert_eq!(target_name(u32::MAX), None);
    }

    #[test]
    fn standard_target_check_matches_c() {
        for index in 0..7 {
            assert!(target_is_standard(target_name(index)));
        }
        assert!(!target_is_standard(None));
        assert!(!target_is_standard(Some("")));
        assert!(!target_is_standard(Some("Smoke")));
        assert!(!target_is_standard(Some("smoke ")));
        assert!(!target_is_standard(Some("build")));
        assert!(!target_is_standard(Some("self-test-runtime-x")));
    }

    #[test]
    fn names_with_nul_never_match() {
        // Intended deviation: C stops at the first NUL and would match.
        assert!(!target_is_standard(Some("clean\0x")));
        assert!(!target_is_standard(Some("smoke\0")));
    }
}
