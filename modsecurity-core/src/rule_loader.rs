// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/rule_loader.c` and
//! `common/include/msconnector/rule_loader.h`.
//!
//! Connector-neutral rule loading: validates the inline rules, the rule file
//! path and the remote pair of a [`Config`], delegates the actual loading to
//! a [`Backend`] and counts what was loaded in [`RuleLoadStats`]. Remote rule
//! loading is always refused by security policy.
//!
//! Mapping decisions:
//! - C's `msconnector_rule_loader_backend` (callbacks plus `userdata`) and
//!   the opaque `rules_set` pointer become the [`Backend`] trait; the backend
//!   owns its rule set. A C NULL callback is a trait method that is not
//!   overridden: its default refuses with the C "unsupported" error. The C
//!   `add_remote` callback is never called by C, so the trait has none.
//! - Results are `Ok(())` or `Err` with the C code, message and source
//!   ([`SOURCE`]). A failing backend returns its own [`Error`]; C passes the
//!   caller's error buffer to the callback, which may leave it untouched.
//! - C's "rule loader is required" for a NULL loader has no counterpart.
//!   C NULL strings and a NULL configuration map to `None`.
//!
//! Intended deviations from C (crate NUL policy, all fail closed):
//! - Inline rules that contain a NUL byte are refused with the C
//!   missing-rules error. C would pass only the part before the NUL to the
//!   engine (or treat a leading NUL as missing rules).
//! - A rule file path that contains a NUL byte is refused with the C
//!   invalid-path error. C would load the part before the NUL, and its parent
//!   reference check would not see a `..` after the NUL.
//! - A remote key or URL is empty only when the Rust string is empty (as in
//!   [`crate::config`]): `"\0x"` counts as set, so it gets the
//!   security-policy refusal (or "incomplete remote rules pair") where C sees
//!   a missing value.

use crate::config::{self, Config};
use crate::error::{Error, ErrorCode};
use crate::path_policy;
use crate::rule_load_stats::RuleLoadStats;

/// The C error source of every refusal in this module.
pub const SOURCE: &str = "rule_loader";

/// C `fail_error`: the refusal with [`SOURCE`].
fn refusal(code: ErrorCode, message: &str) -> Error {
    Error::with(code, message, SOURCE)
}

/// The refusal for remote rules, which C never loads.
fn remote_disabled() -> Error {
    refusal(
        ErrorCode::UnsupportedCapability,
        "remote rule loading is disabled by security policy",
    )
}

/// The rule-set operations a [`RuleLoader`] delegates to
/// (`msconnector_rule_loader_backend`).
///
/// The loader validates every argument first, so a backend only sees
/// non-empty inline rules and non-empty file paths without a `..` segment
/// and without NUL bytes.
pub trait Backend {
    /// C `add_inline`: add the inline `rules`. The default refuses like a C
    /// NULL callback ([`ErrorCode::UnsupportedCapability`], "inline rule
    /// loading is unsupported").
    ///
    /// # Errors
    /// The backend's own error when the rules cannot be added.
    fn add_inline(&mut self, rules: &str) -> Result<(), Error> {
        let _ = rules;
        Err(refusal(
            ErrorCode::UnsupportedCapability,
            "inline rule loading is unsupported",
        ))
    }

    /// C `add_file`: add the rules in the file at `path`. The default
    /// refuses like a C NULL callback ([`ErrorCode::UnsupportedCapability`],
    /// "file rule loading is unsupported").
    ///
    /// # Errors
    /// The backend's own error when the file cannot be loaded.
    fn add_file(&mut self, path: &str) -> Result<(), Error> {
        let _ = path;
        Err(refusal(
            ErrorCode::UnsupportedCapability,
            "file rule loading is unsupported",
        ))
    }
}

/// `msconnector_rule_loader`: a backend plus the counters of what it loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleLoader<B> {
    backend: B,
    stats: RuleLoadStats,
}

impl<B> RuleLoader<B> {
    /// `msconnector_rule_loader_init`: zero counters.
    #[must_use]
    pub const fn new(backend: B) -> Self {
        Self {
            backend,
            stats: RuleLoadStats::new(),
        }
    }

    /// `msconnector_rule_loader_stats`.
    #[must_use]
    pub const fn stats(&self) -> &RuleLoadStats {
        &self.stats
    }

    /// The backend. No C counterpart.
    #[must_use]
    pub const fn backend(&self) -> &B {
        &self.backend
    }

    /// The backend, consuming the loader. No C counterpart.
    #[must_use]
    pub fn into_backend(self) -> B {
        self.backend
    }

    /// `msconnector_rule_loader_add_remote`: always refused. A missing or
    /// empty key or URL is invalid configuration; otherwise remote loading is
    /// disabled by security policy. The backend is never called.
    ///
    /// # Errors
    /// - [`ErrorCode::InvalidConfig`] "remote rule key and url are required";
    /// - [`ErrorCode::UnsupportedCapability`] "remote rule loading is disabled
    ///   by security policy".
    pub fn add_remote(&self, key: Option<&str>, url: Option<&str>) -> Result<(), Error> {
        if key.is_none_or(str::is_empty) || url.is_none_or(str::is_empty) {
            return Err(refusal(
                ErrorCode::InvalidConfig,
                "remote rule key and url are required",
            ));
        }
        Err(remote_disabled())
    }
}

impl<B: Backend> RuleLoader<B> {
    /// `msconnector_rule_loader_add_inline`: non-empty `rules` go to
    /// [`Backend::add_inline`]; on success the inline counter grows by one.
    ///
    /// # Errors
    /// [`ErrorCode::InvalidConfig`] "inline rules are required" for missing,
    /// empty or NUL-containing rules, else the backend's error.
    pub fn add_inline(&mut self, rules: Option<&str>) -> Result<(), Error> {
        let Some(rules) = rules.filter(|rules| !rules.is_empty() && !rules.contains('\0')) else {
            return Err(refusal(
                ErrorCode::InvalidConfig,
                "inline rules are required",
            ));
        };
        self.backend.add_inline(rules)?;
        self.stats.add_inline(1);
        Ok(())
    }

    /// `msconnector_rule_loader_add_file`: a non-empty `path` without a `..`
    /// segment (see [`path_policy::has_parent_reference`]) goes to
    /// [`Backend::add_file`]; on success the file counter grows by one.
    ///
    /// # Errors
    /// [`ErrorCode::InvalidConfig`] "valid rule file path is required" for a
    /// missing, empty, NUL-containing or parent-referencing path, else the
    /// backend's error.
    pub fn add_file(&mut self, path: Option<&str>) -> Result<(), Error> {
        let Some(path) = path.filter(|path| {
            !path.is_empty()
                && !path.contains('\0')
                && !path_policy::has_parent_reference(Some(path))
        }) else {
            return Err(refusal(
                ErrorCode::InvalidConfig,
                "valid rule file path is required",
            ));
        };
        self.backend.add_file(path)?;
        self.stats.add_file(1);
        Ok(())
    }

    /// `msconnector_rule_loader_load_config`: refuse any remote rules first,
    /// then load the inline rules and the rule file, in this order, when
    /// they are present (`Some`, even if empty). Stops at the first error;
    /// rules loaded before it stay loaded and counted.
    ///
    /// # Errors
    /// - [`ErrorCode::InvalidConfig`] "config is required" for `None`;
    /// - [`ErrorCode::InvalidConfig`] "incomplete remote rules pair" when
    ///   only one of key and URL is set;
    /// - [`ErrorCode::UnsupportedCapability`] "remote rule loading is
    ///   disabled by security policy" when both are set;
    /// - the errors of [`Self::add_inline`] and [`Self::add_file`].
    pub fn load_config(&mut self, config: Option<&Config>) -> Result<(), Error> {
        let Some(config) = config else {
            return Err(refusal(ErrorCode::InvalidConfig, "config is required"));
        };
        if config::remote_pair_requested(config) {
            if !config::remote_pair_complete(config) {
                return Err(refusal(
                    ErrorCode::InvalidConfig,
                    "incomplete remote rules pair",
                ));
            }
            return Err(remote_disabled());
        }
        if config.rules_inline.is_some() {
            self.add_inline(config.rules_inline)?;
        }
        if config.rules_file.is_some() {
            self.add_file(config.rules_file)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Records every backend call; fails the calls whose argument is listed.
    #[derive(Default)]
    struct Recorder {
        calls: Vec<String>,
        fail_on: Vec<&'static str>,
    }

    impl Recorder {
        fn record(&mut self, kind: &str, value: &str) -> Result<(), Error> {
            self.calls.push(format!("{kind}:{value}"));
            if self.fail_on.contains(&value) {
                return Err(Error::with(
                    ErrorCode::RuleParseFailed,
                    "backend failed",
                    "test",
                ));
            }
            Ok(())
        }
    }

    impl Backend for Recorder {
        fn add_inline(&mut self, rules: &str) -> Result<(), Error> {
            self.record("inline", rules)
        }

        fn add_file(&mut self, path: &str) -> Result<(), Error> {
            self.record("file", path)
        }
    }

    /// A backend without any capability (C: NULL backend).
    struct Nothing;
    impl Backend for Nothing {}

    fn assert_refusal(result: Result<(), Error>, code: ErrorCode, message: &str) {
        assert_eq!(result, Err(Error::with(code, message, SOURCE)));
    }

    fn loader() -> RuleLoader<Recorder> {
        RuleLoader::new(Recorder::default())
    }

    #[test]
    fn new_loader_has_zero_stats() {
        assert_eq!(*loader().stats(), RuleLoadStats::new());
    }

    #[test]
    fn inline_rules_are_validated_before_the_backend() {
        let mut loader = loader();
        for rules in [None, Some(""), Some("\0SecRuleEngine On"), Some("a\0b")] {
            assert_refusal(
                loader.add_inline(rules),
                ErrorCode::InvalidConfig,
                "inline rules are required",
            );
        }
        assert!(loader.backend().calls.is_empty());
        assert_eq!(loader.add_inline(Some("SecRuleEngine On")), Ok(()));
        assert_eq!(loader.backend().calls, ["inline:SecRuleEngine On"]);
        assert_eq!(loader.stats().inline_rules, 1);
    }

    #[test]
    fn rule_file_paths_are_validated_before_the_backend() {
        let mut loader = loader();
        for path in [
            None,
            Some(""),
            Some(".."),
            Some("rules/../secret.conf"),
            Some("rules\\..\\secret.conf"),
            Some("rules\0/../../etc/shadow"),
            Some("\0"),
        ] {
            assert_refusal(
                loader.add_file(path),
                ErrorCode::InvalidConfig,
                "valid rule file path is required",
            );
        }
        assert!(loader.backend().calls.is_empty());
        for path in ["/etc/modsecurity/main.conf", "rules/..x/a.conf", "..."] {
            assert_eq!(loader.add_file(Some(path)), Ok(()));
        }
        assert_eq!(loader.stats().file_rules, 3);
    }

    #[test]
    fn backend_errors_propagate_and_are_not_counted() {
        let mut loader = RuleLoader::new(Recorder {
            fail_on: vec!["bad", "/bad.conf"],
            ..Recorder::default()
        });
        let failure = Err(Error::with(
            ErrorCode::RuleParseFailed,
            "backend failed",
            "test",
        ));
        assert_eq!(loader.add_inline(Some("bad")), failure);
        assert_eq!(loader.add_file(Some("/bad.conf")), failure);
        assert_eq!(*loader.stats(), RuleLoadStats::new());
        assert_eq!(loader.into_backend().calls.len(), 2);
    }

    #[test]
    fn missing_backend_capabilities_are_unsupported() {
        let mut loader = RuleLoader::new(Nothing);
        assert_refusal(
            loader.add_inline(Some("SecRuleEngine On")),
            ErrorCode::UnsupportedCapability,
            "inline rule loading is unsupported",
        );
        assert_refusal(
            loader.add_file(Some("/a.conf")),
            ErrorCode::UnsupportedCapability,
            "file rule loading is unsupported",
        );
        // Argument validation comes first, as in C.
        assert_refusal(
            loader.add_inline(Some("")),
            ErrorCode::InvalidConfig,
            "inline rules are required",
        );
        assert_eq!(*loader.stats(), RuleLoadStats::new());
    }

    #[test]
    fn remote_rules_are_always_refused() {
        let loader = loader();
        for (key, url) in [
            (None, Some("https://example.invalid/r")),
            (Some("k"), None),
            (Some(""), Some("https://example.invalid/r")),
            (Some("k"), Some("")),
        ] {
            assert_refusal(
                loader.add_remote(key, url),
                ErrorCode::InvalidConfig,
                "remote rule key and url are required",
            );
        }
        for (key, url) in [
            (Some("k"), Some("https://example.invalid/r")),
            // Crate NUL policy: a leading NUL does not make the value empty.
            (Some("\0k"), Some("u")),
        ] {
            assert_refusal(
                loader.add_remote(key, url),
                ErrorCode::UnsupportedCapability,
                "remote rule loading is disabled by security policy",
            );
        }
        assert!(loader.backend().calls.is_empty());
    }

    #[test]
    fn load_config_needs_a_config() {
        assert_refusal(
            loader().load_config(None),
            ErrorCode::InvalidConfig,
            "config is required",
        );
    }

    #[test]
    fn load_config_refuses_remote_rules_before_loading_anything() {
        let mut config = Config {
            rules_inline: Some("SecRuleEngine On"),
            rules_file: Some("/a.conf"),
            rules_remote_key: Some("k"),
            ..Config::default()
        };
        let mut loader = loader();
        assert_refusal(
            loader.load_config(Some(&config)),
            ErrorCode::InvalidConfig,
            "incomplete remote rules pair",
        );
        config.rules_remote_key = None;
        config.rules_remote_url = Some("https://example.invalid/r");
        assert_refusal(
            loader.load_config(Some(&config)),
            ErrorCode::InvalidConfig,
            "incomplete remote rules pair",
        );
        config.rules_remote_key = Some("\0");
        assert_refusal(
            loader.load_config(Some(&config)),
            ErrorCode::UnsupportedCapability,
            "remote rule loading is disabled by security policy",
        );
        assert!(loader.backend().calls.is_empty());
    }

    #[test]
    fn load_config_loads_inline_then_file() {
        let config = Config {
            rules_inline: Some("SecRuleEngine On"),
            rules_file: Some("/a.conf"),
            ..Config::default()
        };
        let mut loader = loader();
        assert_eq!(loader.load_config(Some(&config)), Ok(()));
        assert_eq!(
            loader.backend().calls,
            ["inline:SecRuleEngine On", "file:/a.conf"]
        );
        assert_eq!(loader.stats().inline_rules, 1);
        assert_eq!(loader.stats().file_rules, 1);
        assert_eq!(loader.load_config(Some(&Config::default())), Ok(()));
        assert_eq!(loader.backend().calls.len(), 2);
    }

    #[test]
    fn load_config_stops_at_the_first_error() {
        let config = Config {
            rules_inline: Some(""),
            rules_file: Some("/a.conf"),
            ..Config::default()
        };
        let mut loader = loader();
        assert_refusal(
            loader.load_config(Some(&config)),
            ErrorCode::InvalidConfig,
            "inline rules are required",
        );
        assert!(loader.backend().calls.is_empty());

        let config = Config {
            rules_inline: Some("SecRuleEngine On"),
            rules_file: Some("../a.conf"),
            ..Config::default()
        };
        assert_refusal(
            loader.load_config(Some(&config)),
            ErrorCode::InvalidConfig,
            "valid rule file path is required",
        );
        // The inline rules before the error stay loaded and counted.
        assert_eq!(loader.backend().calls, ["inline:SecRuleEngine On"]);
        assert_eq!(loader.stats().inline_rules, 1);
    }
}
