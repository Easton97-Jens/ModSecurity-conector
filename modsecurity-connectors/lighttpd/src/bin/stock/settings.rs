// SPDX-License-Identifier: Apache-2.0
//! Canonical sidecar flags and the retained explicit environment entry.

use super::runtime::Selection;
use std::{
    env,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::Path,
    time::Duration,
};

const DEFAULT_CAPACITY: usize = 256 * 1024 * 1024;
const DEFAULT_RESERVE: usize = 64 * 1024 * 1024;
const DEFAULT_TIMEOUT_MS: usize = 10_000;

pub(super) struct Settings {
    pub(super) listen: SocketAddr,
    pub(super) upstream: SocketAddr,
    pub(super) selection: Selection,
    pub(super) spool_directory: String,
    pub(super) spool_capacity: usize,
    pub(super) spool_free_reserve: usize,
    pub(super) timeout: Duration,
}

impl Settings {
    pub(super) fn load() -> Result<Self, String> {
        let args = env::args_os()
            .skip(1)
            .map(|value| {
                value
                    .into_string()
                    .map_err(|_| "sidecar arguments must be valid Unicode".to_owned())
            })
            .collect::<Result<Vec<_>, _>>()?;
        Self::from_inputs(&args, environment)
    }

    fn from_inputs(
        args: &[String],
        mut environment: impl FnMut(&str) -> Result<Option<String>, String>,
    ) -> Result<Self, String> {
        let mut config = None;
        let mut rules = None;
        let mut listen = None;
        let mut upstream = None;
        let mut spool_directory = None;
        let mut capacity = DEFAULT_CAPACITY;
        let mut reserve = DEFAULT_RESERVE;
        let mut timeout_ms = DEFAULT_TIMEOUT_MS;
        let canonical = !args.is_empty();
        if canonical {
            let (pairs, remainder) = args.as_chunks::<2>();
            for pair in pairs {
                match pair[0].as_str() {
                    "--config" => config = Some(pair[1].clone()),
                    "--listen" => listen = Some(pair[1].clone()),
                    "--upstream" => upstream = Some(pair[1].clone()),
                    "--spool-directory" => spool_directory = Some(pair[1].clone()),
                    "--spool-capacity-bytes" => capacity = positive(&pair[1])?,
                    "--spool-free-reserve-bytes" => reserve = positive(&pair[1])?,
                    "--timeout-ms" => timeout_ms = positive(&pair[1])?,
                    _ => return Err("unknown stock-lighttpd argument".to_owned()),
                }
            }
            if !remainder.is_empty() || config.is_none() || listen.is_none() || upstream.is_none() {
                return Err(
                    "stock-lighttpd requires --config, --listen and --upstream with paired values"
                        .to_owned(),
                );
            }
        } else {
            config = environment("LIGHTTPD_STOCK_RUNTIME_CONFIG")?;
            rules = environment("LIGHTTPD_STOCK_RULES_FILE")?;
            listen =
                environment("LIGHTTPD_STOCK_LISTEN")?.or_else(|| Some("127.0.0.1:8081".to_owned()));
            upstream = environment("LIGHTTPD_STOCK_UPSTREAM")?;
            spool_directory = environment("LIGHTTPD_STOCK_SPOOL_DIRECTORY")?;
            if let Some(value) = environment("LIGHTTPD_STOCK_SPOOL_CAPACITY_BYTES")? {
                capacity = positive(&value)?;
            }
            if let Some(value) = environment("LIGHTTPD_STOCK_SPOOL_FREE_RESERVE_BYTES")? {
                reserve = positive(&value)?;
            }
            if let Some(value) = environment("LIGHTTPD_STOCK_TIMEOUT_MS")? {
                timeout_ms = positive(&value)?;
            }
        }
        let selection = match (config, rules) {
            (Some(value), None) if !value.is_empty() => Selection::Configuration(value),
            (None, Some(value)) if !value.is_empty() => Selection::Rules(value),
            _ => {
                return Err(
                    "select exactly one nonempty Runtime configuration or legacy rules file"
                        .to_owned(),
                )
            }
        };
        let listen = address(listen)?;
        let upstream = address(upstream)?;
        if !listen.ip().is_loopback()
            || !upstream.ip().is_loopback()
            || upstream.port() == 0
            || listen == upstream
        {
            return Err(
                "stock-lighttpd requires distinct loopback listen and upstream addresses"
                    .to_owned(),
            );
        }
        if canonical
            && (listen.ip() != IpAddr::V4(Ipv4Addr::LOCALHOST)
                || upstream.ip() != IpAddr::V4(Ipv4Addr::LOCALHOST)
                || listen.port() == 0)
        {
            return Err("canonical stock-lighttpd flags require literal 127.0.0.1 endpoints with nonzero ports".to_owned());
        }
        let path = match &selection {
            Selection::Rules(path) | Selection::Configuration(path) => path,
        };
        let spool_directory = match spool_directory {
            Some(path) if !path.is_empty() => path,
            None => Path::new(path)
                .parent()
                .and_then(Path::to_str)
                .filter(|parent| parent.starts_with('/') && *parent != "/")
                .ok_or("private request spool directory cannot be derived")?
                .to_owned(),
            _ => return Err("private request spool directory cannot be empty".to_owned()),
        };
        Ok(Self {
            listen,
            upstream,
            selection,
            spool_directory,
            spool_capacity: capacity,
            spool_free_reserve: reserve,
            timeout: Duration::from_millis(
                timeout_ms
                    .try_into()
                    .map_err(|_| "stock-lighttpd timeout overflow")?,
            ),
        })
    }
}

fn environment(name: &str) -> Result<Option<String>, String> {
    match env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(env::VarError::NotPresent) => Ok(None),
        Err(_) => Err("stock-lighttpd environment must be valid Unicode".to_owned()),
    }
}

fn address(value: Option<String>) -> Result<SocketAddr, String> {
    value
        .ok_or("stock-lighttpd endpoint is missing")?
        .parse()
        .map_err(|_| "stock-lighttpd endpoint is invalid".to_owned())
}

fn positive(value: &str) -> Result<usize, String> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("stock-lighttpd numeric option must be a positive decimal integer".to_owned());
    }
    value
        .parse()
        .ok()
        .filter(|value| *value != 0)
        .ok_or_else(|| "stock-lighttpd numeric option is zero or out of range".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flags() -> Vec<String> {
        [
            "--config",
            "/private/task/runtime.conf",
            "--listen",
            "127.0.0.1:8081",
            "--upstream",
            "127.0.0.1:8082",
        ]
        .map(str::to_owned)
        .to_vec()
    }
    fn no_environment(_: &str) -> Result<Option<String>, String> {
        panic!("canonical flags must not consult legacy environment selection")
    }

    #[test]
    fn canonical_flags_preserve_defaults_and_private_config_parent() {
        let settings = Settings::from_inputs(&flags(), no_environment).unwrap();
        assert_eq!(settings.listen, "127.0.0.1:8081".parse().unwrap());
        assert_eq!(settings.upstream, "127.0.0.1:8082".parse().unwrap());
        assert!(matches!(settings.selection, Selection::Configuration(_)));
        assert_eq!(settings.spool_directory, "/private/task");
        assert_eq!(settings.spool_capacity, DEFAULT_CAPACITY);
        assert_eq!(settings.spool_free_reserve, DEFAULT_RESERVE);
        assert_eq!(settings.timeout, Duration::from_secs(10));
    }

    #[test]
    fn canonical_resource_flags_override_independently() {
        let mut args = flags();
        args.extend(
            [
                "--spool-directory",
                "/private/spool",
                "--spool-capacity-bytes",
                "8192",
                "--spool-free-reserve-bytes",
                "4096",
                "--timeout-ms",
                "250",
            ]
            .map(str::to_owned),
        );
        let settings = Settings::from_inputs(&args, no_environment).unwrap();
        assert_eq!(settings.spool_directory, "/private/spool");
        assert_eq!(settings.spool_capacity, 8192);
        assert_eq!(settings.spool_free_reserve, 4096);
        assert_eq!(settings.timeout, Duration::from_millis(250));
    }

    #[test]
    fn invalid_or_incomplete_arguments_never_echo_operator_values() {
        for extra in [
            vec!["--unknown", "private-value"],
            vec!["--timeout-ms"],
            vec!["--timeout-ms", "-1"],
            vec!["--timeout-ms", "0"],
            vec!["--spool-capacity-bytes", "+1"],
            vec![
                "--spool-free-reserve-bytes",
                "99999999999999999999999999999999999",
            ],
        ] {
            let mut args = flags();
            args.extend(extra.into_iter().map(str::to_owned));
            let error = Settings::from_inputs(&args, no_environment).err().unwrap();
            assert!(!error.contains("private-value"));
        }
        for (index, value) in [
            (1, ""),
            (3, "0.0.0.0:8081"),
            (3, "127.0.0.1:0"),
            (5, "[::1]:8082"),
            (5, "127.0.0.1:8081"),
        ] {
            let mut args = flags();
            args[index] = value.to_owned();
            assert!(Settings::from_inputs(&args, no_environment).is_err());
        }
    }

    #[test]
    fn explicit_legacy_entry_keeps_ephemeral_loopback_and_rules_selection() {
        let settings = Settings::from_inputs(&[], |name| {
            Ok(match name {
                "LIGHTTPD_STOCK_RULES_FILE" => Some("/private/task/rules.conf".to_owned()),
                "LIGHTTPD_STOCK_LISTEN" => Some("127.0.0.1:0".to_owned()),
                "LIGHTTPD_STOCK_UPSTREAM" => Some("127.0.0.1:8082".to_owned()),
                _ => None,
            })
        })
        .unwrap();
        assert_eq!(settings.listen.port(), 0);
        assert!(matches!(settings.selection, Selection::Rules(_)));
        assert_eq!(settings.spool_directory, "/private/task");
        assert!(Settings::from_inputs(&[], |name| Ok(match name {
            "LIGHTTPD_STOCK_RULES_FILE" | "LIGHTTPD_STOCK_RUNTIME_CONFIG" =>
                Some("/private/input".to_owned()),
            _ => None,
        }))
        .is_err());
    }
}
