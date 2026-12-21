// SPDX-License-Identifier: Apache-2.0
//! Port of `common/include/msconnector/rule_load_stats.h` (header-only
//! struct and static inline helpers).
//!
//! The C counters are `unsigned` and wrap on overflow (unsigned arithmetic
//! is modular in C). The Rust port uses `u32` with `wrapping_add` to keep
//! exactly that behaviour.

/// `msconnector_rule_load_stats`: number of loaded rules per source.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RuleLoadStats {
    /// Rules loaded from inline configuration.
    pub inline_rules: u32,
    /// Rules loaded from files.
    pub file_rules: u32,
    /// Rules loaded from remote sources.
    pub remote_rules: u32,
}

impl RuleLoadStats {
    /// `msconnector_rule_load_stats_init`: all counters zero.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            inline_rules: 0,
            file_rules: 0,
            remote_rules: 0,
        }
    }

    /// `msconnector_rule_load_stats_add`: add every counter of `other`
    /// (wrapping, as C `unsigned` does).
    pub fn add(&mut self, other: &RuleLoadStats) {
        self.inline_rules = self.inline_rules.wrapping_add(other.inline_rules);
        self.file_rules = self.file_rules.wrapping_add(other.file_rules);
        self.remote_rules = self.remote_rules.wrapping_add(other.remote_rules);
    }

    /// `msconnector_rule_load_stats_add_inline` (wrapping).
    pub fn add_inline(&mut self, count: u32) {
        self.inline_rules = self.inline_rules.wrapping_add(count);
    }

    /// `msconnector_rule_load_stats_add_file` (wrapping).
    pub fn add_file(&mut self, count: u32) {
        self.file_rules = self.file_rules.wrapping_add(count);
    }

    /// `msconnector_rule_load_stats_add_remote` (wrapping).
    pub fn add_remote(&mut self, count: u32) {
        self.remote_rules = self.remote_rules.wrapping_add(count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counters_add_per_source() {
        let mut stats = RuleLoadStats::new();
        stats.add_inline(2);
        stats.add_file(3);
        stats.add_remote(1);
        let mut total = RuleLoadStats::new();
        total.add(&stats);
        total.add(&stats);
        assert_eq!(
            total,
            RuleLoadStats {
                inline_rules: 4,
                file_rules: 6,
                remote_rules: 2
            }
        );
    }

    #[test]
    fn counters_wrap_like_c_unsigned() {
        let mut stats = RuleLoadStats::new();
        stats.add_inline(u32::MAX);
        stats.add_inline(2);
        assert_eq!(stats.inline_rules, 1);
    }
}
