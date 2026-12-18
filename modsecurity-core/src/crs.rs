//! Port of `common/src/crs.c` and its header.
//!
//! Neutral CRS/ruleset setup convention. Validation only checks
//! configuration consistency; it does not load CRS, verify a runtime, or
//! create CRS pass, production, or full-matrix claims for any connector.
//!
//! The C validator writes its message with `snprintf` into a caller buffer
//! and returns `0`; here the message is the `Err` value, with the C strings
//! unchanged. C `NULL` strings are `None`. A value is empty, as in C, when
//! it is `None` or `""`.
//!
//! Intended deviation from C: a value whose first byte is NUL (`"\0x"`) is
//! empty to C. Here it counts as empty where a value is required (`missing
//! crs path`, `missing fixture rules`, as in C) but as present where values
//! are forbidden (`disabled has paths`, where C accepts it). Such input thus
//! fails closed in both places, the crate-wide policy for interior NUL bytes
//! (see `headers` and `transaction_id`). A NUL after the first byte changes
//! nothing: C and Rust both see a non-empty value.

const MISSING_CONFIG: &str = "missing config";
const INVALID_MODE: &str = "invalid mode";
const DISABLED_HAS_PATHS: &str = "disabled has paths";
const MISSING_CRS_PATH: &str = "missing crs path";
const MISSING_FIXTURE_RULES: &str = "missing fixture rules";

/// `msconnector_crs_mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum CrsMode {
    /// `MSCONNECTOR_CRS_DISABLED`
    Disabled = 0,
    /// `MSCONNECTOR_CRS_EXTERNAL_PATH`
    ExternalPath = 1,
    /// `MSCONNECTOR_CRS_BUNDLED_PATH`
    BundledPath = 2,
    /// `MSCONNECTOR_CRS_TEST_FIXTURE`
    TestFixture = 3,
}

impl CrsMode {
    /// Maps a raw C `msconnector_crs_mode` value to the enum; `None` for a
    /// value outside the C enum. No C counterpart.
    #[must_use]
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Disabled),
            1 => Some(Self::ExternalPath),
            2 => Some(Self::BundledPath),
            3 => Some(Self::TestFixture),
            _ => None,
        }
    }
}

/// `msconnector_crs_config`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrsConfig<'a> {
    /// CRS source mode.
    pub mode: CrsMode,
    /// Path of the CRS setup file (`crs-setup.conf`).
    pub setup_conf_path: Option<&'a str>,
    /// Directory holding the CRS rule files.
    pub rules_dir: Option<&'a str>,
    /// Inline rules loaded before CRS.
    pub preamble_inline: Option<&'a str>,
    /// Include the recommended ModSecurity setup (C `int` flag; any nonzero
    /// value is `true`).
    pub include_recommended_setup: bool,
}

impl CrsConfig<'_> {
    /// `msconnector_crs_config_init`: [`CrsMode::Disabled`], no paths, no
    /// preamble, no recommended setup. The C no-op for a `NULL` config
    /// pointer has no counterpart.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            mode: CrsMode::Disabled,
            setup_conf_path: None,
            rules_dir: None,
            preamble_inline: None,
            include_recommended_setup: false,
        }
    }
}

impl Default for CrsConfig<'_> {
    /// Same as [`CrsConfig::new`].
    fn default() -> Self {
        Self::new()
    }
}

/// `msconnector_crs_mode_name`.
#[must_use]
pub const fn mode_name(mode: CrsMode) -> &'static str {
    match mode {
        CrsMode::Disabled => "disabled",
        CrsMode::ExternalPath => "external_path",
        CrsMode::BundledPath => "bundled_path",
        CrsMode::TestFixture => "test_fixture",
    }
}

/// `msconnector_crs_mode_name` over the raw C value: a value outside the C
/// enum is `"unknown"`, as in C.
#[must_use]
pub const fn mode_name_raw(mode: i32) -> &'static str {
    match CrsMode::from_raw(mode) {
        Some(mode) => mode_name(mode),
        None => "unknown",
    }
}

/// C `empty()` where a value is required: `None`, `""`, or a leading NUL
/// byte (C reads that as `""`).
fn is_missing(value: Option<&str>) -> bool {
    value.is_none_or(|value| value.as_bytes().first().is_none_or(|&byte| byte == 0))
}

/// C `!empty()` where a value is forbidden: any byte, a leading NUL
/// included (see the module docs).
fn is_present(value: Option<&str>) -> bool {
    value.is_some_and(|value| !value.is_empty())
}

fn validate_mode(mode: CrsMode, cfg: &CrsConfig<'_>) -> Result<(), &'static str> {
    match mode {
        CrsMode::Disabled => {
            if is_present(cfg.setup_conf_path)
                || is_present(cfg.rules_dir)
                || cfg.include_recommended_setup
            {
                return Err(DISABLED_HAS_PATHS);
            }
        }
        CrsMode::ExternalPath | CrsMode::BundledPath => {
            if is_missing(cfg.setup_conf_path) && is_missing(cfg.rules_dir) {
                return Err(MISSING_CRS_PATH);
            }
        }
        CrsMode::TestFixture => {
            if is_missing(cfg.setup_conf_path)
                && is_missing(cfg.rules_dir)
                && is_missing(cfg.preamble_inline)
            {
                return Err(MISSING_FIXTURE_RULES);
            }
        }
    }
    Ok(())
}

/// `msconnector_crs_config_validate`. `Ok(())` is the C return `1`; `Err`
/// carries the message C writes into the error buffer before returning `0`:
///
/// - `"missing config"`: `cfg` is `None` (C `NULL`);
/// - `"disabled has paths"`: disabled mode with a setup path, a rules
///   directory or the recommended setup (an inline preamble is tolerated);
/// - `"missing crs path"`: external or bundled mode with neither a setup
///   path nor a rules directory;
/// - `"missing fixture rules"`: test-fixture mode with no setup path, rules
///   directory or inline preamble.
///
/// C truncates the message to the caller's buffer; that is the adapter's
/// job here.
pub fn config_validate(cfg: Option<&CrsConfig<'_>>) -> Result<(), &'static str> {
    let cfg = cfg.ok_or(MISSING_CONFIG)?;
    validate_mode(cfg.mode, cfg)
}

/// `msconnector_crs_config_validate` for a C config whose `mode` field holds
/// `raw_mode`, which [`CrsMode`] may not be able to express; `cfg.mode` is
/// ignored. The C check order is kept: `"missing config"` first, then
/// `"invalid mode"` for a value outside the C enum, then the checks of
/// [`config_validate`].
pub fn config_validate_raw(cfg: Option<&CrsConfig<'_>>, raw_mode: i32) -> Result<(), &'static str> {
    let cfg = cfg.ok_or(MISSING_CONFIG)?;
    let mode = CrsMode::from_raw(raw_mode).ok_or(INVALID_MODE)?;
    validate_mode(mode, cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config<'a>(
        mode: CrsMode,
        setup_conf_path: Option<&'a str>,
        rules_dir: Option<&'a str>,
        preamble_inline: Option<&'a str>,
        include_recommended_setup: bool,
    ) -> CrsConfig<'a> {
        CrsConfig {
            mode,
            setup_conf_path,
            rules_dir,
            preamble_inline,
            include_recommended_setup,
        }
    }

    #[test]
    fn mode_names_match_c() {
        assert_eq!(CrsMode::Disabled as i32, 0);
        assert_eq!(CrsMode::TestFixture as i32, 3);
        assert_eq!(mode_name(CrsMode::Disabled), "disabled");
        assert_eq!(mode_name(CrsMode::ExternalPath), "external_path");
        assert_eq!(mode_name(CrsMode::BundledPath), "bundled_path");
        assert_eq!(mode_name(CrsMode::TestFixture), "test_fixture");
        assert_eq!(mode_name_raw(1), "external_path");
        assert_eq!(mode_name_raw(4), "unknown");
        assert_eq!(mode_name_raw(-1), "unknown");
    }

    #[test]
    fn init_matches_c_and_validates() {
        let cfg = CrsConfig::new();
        assert_eq!(cfg, config(CrsMode::Disabled, None, None, None, false));
        assert_eq!(CrsConfig::default(), cfg);
        assert_eq!(config_validate(Some(&cfg)), Ok(()));
    }

    #[test]
    fn missing_config_and_invalid_mode() {
        assert_eq!(config_validate(None), Err("missing config"));
        assert_eq!(config_validate_raw(None, 99), Err("missing config"));
        let cfg = CrsConfig::new();
        assert_eq!(config_validate_raw(Some(&cfg), 4), Err("invalid mode"));
        assert_eq!(config_validate_raw(Some(&cfg), -1), Err("invalid mode"));
        assert_eq!(
            config_validate_raw(Some(&cfg), i32::MIN),
            Err("invalid mode")
        );
        // The raw mode replaces cfg.mode.
        assert_eq!(config_validate_raw(Some(&cfg), 1), Err("missing crs path"));
    }

    #[test]
    fn disabled_rejects_paths_but_tolerates_preamble() {
        let ok = |cfg: CrsConfig<'_>| config_validate(Some(&cfg));
        assert_eq!(
            ok(config(CrsMode::Disabled, Some(""), Some(""), None, false)),
            Ok(())
        );
        assert_eq!(
            ok(config(
                CrsMode::Disabled,
                None,
                None,
                Some("SecRuleEngine On"),
                false
            )),
            Ok(())
        );
        assert_eq!(
            ok(config(
                CrsMode::Disabled,
                Some("/crs-setup.conf"),
                None,
                None,
                false
            )),
            Err("disabled has paths")
        );
        assert_eq!(
            ok(config(CrsMode::Disabled, None, Some("/rules"), None, false)),
            Err("disabled has paths")
        );
        assert_eq!(
            ok(config(CrsMode::Disabled, None, None, None, true)),
            Err("disabled has paths")
        );
    }

    #[test]
    fn path_modes_need_a_setup_path_or_rules_dir() {
        for mode in [CrsMode::ExternalPath, CrsMode::BundledPath] {
            let check = |setup, rules, preamble, include| {
                config_validate(Some(&config(mode, setup, rules, preamble, include)))
            };
            assert_eq!(check(None, None, None, false), Err("missing crs path"));
            assert_eq!(
                check(Some(""), Some(""), None, false),
                Err("missing crs path")
            );
            // Preamble and recommended setup do not count as a CRS path.
            assert_eq!(check(None, None, Some("x"), true), Err("missing crs path"));
            assert_eq!(check(Some("/crs-setup.conf"), None, None, false), Ok(()));
            assert_eq!(check(None, Some("/rules"), None, false), Ok(()));
            assert_eq!(check(Some("/s"), Some("/r"), None, true), Ok(()));
        }
    }

    #[test]
    fn fixture_mode_needs_any_rule_source() {
        let check = |setup, rules, preamble| {
            config_validate(Some(&config(
                CrsMode::TestFixture,
                setup,
                rules,
                preamble,
                false,
            )))
        };
        assert_eq!(check(None, None, None), Err("missing fixture rules"));
        assert_eq!(
            check(Some(""), Some(""), Some("")),
            Err("missing fixture rules")
        );
        assert_eq!(check(None, None, Some("SecRule ARGS x")), Ok(()));
        assert_eq!(check(Some("/s"), None, None), Ok(()));
        assert_eq!(check(None, Some("/r"), None), Ok(()));
        // The recommended setup is not a rule source.
        assert_eq!(
            config_validate(Some(&config(CrsMode::TestFixture, None, None, None, true))),
            Err("missing fixture rules")
        );
    }

    #[test]
    fn leading_nul_fails_closed() {
        // Required values: a leading NUL is empty, as in C.
        assert_eq!(
            config_validate(Some(&config(
                CrsMode::ExternalPath,
                Some("\0x"),
                None,
                None,
                false
            ))),
            Err("missing crs path")
        );
        assert_eq!(
            config_validate(Some(&config(
                CrsMode::TestFixture,
                None,
                None,
                Some("\0x"),
                false
            ))),
            Err("missing fixture rules")
        );
        // Forbidden values: intended deviation, C accepts this as empty.
        assert_eq!(
            config_validate(Some(&config(
                CrsMode::Disabled,
                Some("\0x"),
                None,
                None,
                false
            ))),
            Err("disabled has paths")
        );
        assert_eq!(
            config_validate(Some(&config(
                CrsMode::Disabled,
                None,
                Some("\0"),
                None,
                false
            ))),
            Err("disabled has paths")
        );
        // A later NUL leaves the value non-empty in C and Rust.
        assert_eq!(
            config_validate(Some(&config(
                CrsMode::BundledPath,
                Some("/s\0x"),
                None,
                None,
                false
            ))),
            Ok(())
        );
    }
}
