// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/rule_merge.c` and
//! `common/include/msconnector/rule_merge.h`.
//!
//! Collects the rule sources of a configuration scope and merges parent and
//! child scopes. Remote rules are rejected by policy: any remote key or URL
//! anywhere makes the operation fail, and a successful result never carries
//! remote fields.
//!
//! C writes the merged inline/file fields into `out` before it checks the
//! remote pair, so a failed C merge leaves a partly written `out`. The Rust
//! functions return `None` on failure and never a partial result.
//!
//! Crate NUL policy: as in [`crate::config`], a remote key or URL that is a
//! non-empty Rust string requests remote loading, also when it starts with a
//! NUL byte (C would treat that as empty).

use crate::config::Config;

/// `msconnector_rule_collection`; `Default` is
/// `msconnector_rule_collection_init` (all `None`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RuleCollection<'a> {
    /// Inline rules.
    pub inline_rules: Option<&'a str>,
    /// Rules file path.
    pub rules_file: Option<&'a str>,
    /// Remote rules key.
    pub rules_remote_key: Option<&'a str>,
    /// Remote rules URL.
    pub rules_remote_url: Option<&'a str>,
}

fn is_set(value: Option<&str>) -> bool {
    value.is_some_and(|value| !value.is_empty())
}

fn remote_pair_requested(key: Option<&str>, url: Option<&str>) -> bool {
    is_set(key) || is_set(url)
}

/// `msconnector_rule_collection_from_config`: the rule sources of `config`,
/// or `None` for a missing config or a requested remote pair.
#[must_use]
pub fn from_config<'a>(config: Option<&Config<'a>>) -> Option<RuleCollection<'a>> {
    let config = config?;
    if remote_pair_requested(config.rules_remote_key, config.rules_remote_url) {
        return None;
    }
    Some(RuleCollection {
        inline_rules: config.rules_inline,
        rules_file: config.rules_file,
        rules_remote_key: config.rules_remote_key,
        rules_remote_url: config.rules_remote_url,
    })
}

/// `msconnector_rule_collection_merge`: the child's inline rules and file
/// win when set, otherwise the parent's. Fails (`None`) when the parent or
/// the child requests remote rules. A missing parent or child counts as
/// empty. The remote fields of the result are always `None`.
#[must_use]
pub fn merge<'a>(
    parent: Option<&RuleCollection<'a>>,
    child: Option<&RuleCollection<'a>>,
) -> Option<RuleCollection<'a>> {
    let empty = RuleCollection::default();
    let parent = parent.unwrap_or(&empty);
    let child = child.unwrap_or(&empty);
    if remote_pair_requested(parent.rules_remote_key, parent.rules_remote_url)
        || remote_pair_requested(child.rules_remote_key, child.rules_remote_url)
    {
        return None;
    }
    Some(RuleCollection {
        inline_rules: child.inline_rules.or(parent.inline_rules),
        rules_file: child.rules_file.or(parent.rules_file),
        rules_remote_key: None,
        rules_remote_url: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_config_copies_local_sources() {
        let config = Config {
            rules_inline: Some("SecRuleEngine On"),
            rules_file: Some("/etc/rules.conf"),
            ..Config::default()
        };
        let rules = from_config(Some(&config)).expect("local rules");
        assert_eq!(rules.inline_rules, Some("SecRuleEngine On"));
        assert_eq!(rules.rules_file, Some("/etc/rules.conf"));
        assert_eq!(from_config(None), None);
    }

    #[test]
    fn remote_rules_anywhere_fail() {
        let remote = Config {
            rules_remote_url: Some("https://example.invalid/r"),
            ..Config::default()
        };
        assert_eq!(from_config(Some(&remote)), None);

        let with_remote = RuleCollection {
            rules_remote_key: Some("k"),
            ..RuleCollection::default()
        };
        let local = RuleCollection {
            inline_rules: Some("x"),
            ..RuleCollection::default()
        };
        assert_eq!(merge(Some(&with_remote), Some(&local)), None);
        assert_eq!(merge(Some(&local), Some(&with_remote)), None);
        // Empty strings do not request remote loading (as in C).
        let empty_remote = RuleCollection {
            rules_remote_key: Some(""),
            ..RuleCollection::default()
        };
        assert!(merge(Some(&empty_remote), None).is_some());
    }

    #[test]
    fn merge_prefers_the_child() {
        let parent = RuleCollection {
            inline_rules: Some("parent inline"),
            rules_file: Some("/parent.conf"),
            ..RuleCollection::default()
        };
        let child = RuleCollection {
            rules_file: Some("/child.conf"),
            ..RuleCollection::default()
        };
        let merged = merge(Some(&parent), Some(&child)).expect("merge");
        assert_eq!(merged.inline_rules, Some("parent inline"));
        assert_eq!(merged.rules_file, Some("/child.conf"));
        assert_eq!(merged.rules_remote_key, None);
        assert_eq!(merge(None, None), Some(RuleCollection::default()));
    }

    #[test]
    fn remote_value_starting_with_nul_fails() {
        // Intended deviation: C sees "\0x" as empty.
        let rules = RuleCollection {
            rules_remote_url: Some("\0x"),
            ..RuleCollection::default()
        };
        assert_eq!(merge(Some(&rules), None), None);
    }
}
