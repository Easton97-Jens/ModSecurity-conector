// SPDX-License-Identifier: Apache-2.0
//! Operator-selected MSE1 service commands, retaining the legacy environment entry.

use modsecurity_core::runtime::connector_runtime::valid_trusted_provenance_text;

pub(super) const DEFAULT_WORKERS: usize = 64;
pub(super) const MAX_WORKERS: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Legacy,
    Check,
    Serve,
}
pub(super) struct Args {
    pub(super) mode: Mode,
    pub(super) config: Option<String>,
    pub(super) socket: Option<String>,
    pub(super) run_id: Option<String>,
    pub(super) maximum_connections: usize,
    pub(super) maximum_workers: usize,
}

impl Args {
    pub(super) fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, ()> {
        let mut args = args.into_iter().peekable();
        let mut parsed = Self {
            mode: Mode::Legacy,
            config: None,
            socket: None,
            run_id: None,
            maximum_connections: 0,
            maximum_workers: DEFAULT_WORKERS,
        };
        if args.peek().is_none() {
            return Ok(parsed);
        }
        let mut check = false;
        let mut serve = false;
        while let Some(argument) = args.next() {
            match argument.as_str() {
                "--check-config" => check = true,
                "--serve" => serve = true,
                "--config" => parsed.config = Some(args.next().ok_or(())?),
                "--socket" => parsed.socket = Some(args.next().ok_or(())?),
                "--run-id" => {
                    let value = args.next().ok_or(())?;
                    if parsed.run_id.is_some() || !valid_trusted_provenance_text(&value) {
                        return Err(());
                    }
                    parsed.run_id = Some(value);
                }
                "--max-connections" => {
                    parsed.maximum_connections = positive(&args.next().ok_or(())?)?;
                }
                "--max-workers" => {
                    parsed.maximum_workers = positive(&args.next().ok_or(())?)?;
                    if parsed.maximum_workers > MAX_WORKERS {
                        return Err(());
                    }
                }
                _ => return Err(()),
            }
        }
        if check == serve || parsed.config.is_none() {
            return Err(());
        }
        parsed.mode = if check { Mode::Check } else { Mode::Serve };
        if (check && (parsed.socket.is_some() || parsed.run_id.is_some()))
            || (serve && parsed.socket.is_none())
        {
            return Err(());
        }
        Ok(parsed)
    }
}

fn positive(value: &str) -> Result<usize, ()> {
    let value = value.parse::<usize>().map_err(|_| ())?;
    (value != 0).then_some(value).ok_or(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Args, ()> {
        Args::parse(args.iter().map(|value| (*value).to_owned()))
    }

    #[test]
    fn legacy_entry_and_explicit_service_commands_keep_their_distinct_limits() {
        let legacy = parse(&[]).unwrap();
        assert!(legacy.mode == Mode::Legacy);
        assert_eq!(legacy.maximum_workers, 64);
        assert_eq!(legacy.maximum_connections, 0);
        let checked = parse(&["--check-config", "--config", "config"]).unwrap();
        assert!(checked.mode == Mode::Check);
        let served = parse(&[
            "--serve",
            "--config",
            "config",
            "--socket",
            "/private/engine.sock",
            "--max-connections",
            "5",
            "--max-workers",
            "2",
            "--run-id",
            "operator-run",
        ])
        .unwrap();
        assert!(served.mode == Mode::Serve);
        assert_eq!(served.maximum_connections, 5);
        assert_eq!(served.maximum_workers, 2);
        assert_eq!(served.run_id.as_deref(), Some("operator-run"));
    }

    #[test]
    fn ambiguous_modes_untrusted_run_text_and_invalid_bounds_are_rejected() {
        for args in [
            vec!["--config", "config"],
            vec![
                "--check-config",
                "--serve",
                "--config",
                "config",
                "--socket",
                "/socket",
            ],
            vec!["--check-config", "--config", "config", "--run-id", "run"],
            vec![
                "--check-config",
                "--config",
                "config",
                "--socket",
                "/socket",
            ],
            vec!["--serve", "--config", "config"],
            vec![
                "--serve",
                "--config",
                "config",
                "--socket",
                "/socket",
                "--unknown",
            ],
            vec![
                "--serve",
                "--config",
                "config",
                "--socket",
                "/socket",
                "--max-workers",
                "0",
            ],
            vec![
                "--serve",
                "--config",
                "config",
                "--socket",
                "/socket",
                "--max-workers",
                "257",
            ],
            vec![
                "--serve",
                "--config",
                "config",
                "--socket",
                "/socket",
                "--max-connections",
                "0",
            ],
            vec![
                "--serve",
                "--config",
                "config",
                "--socket",
                "/socket",
                "--max-connections",
                "-1",
            ],
            vec![
                "--serve",
                "--config",
                "config",
                "--socket",
                "/socket",
                "--run-id",
                "run\nother",
            ],
            vec![
                "--serve", "--config", "config", "--socket", "/socket", "--run-id", "one",
                "--run-id", "two",
            ],
        ] {
            assert!(parse(&args).is_err());
        }
        let run = "a".repeat(129);
        assert!(
            parse(&["--serve", "--config", "config", "--socket", "/socket", "--run-id", &run])
                .is_err()
        );
    }
}
