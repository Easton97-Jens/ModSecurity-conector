// SPDX-License-Identifier: Apache-2.0
//! Explicit retained authorization CLI; no request-controlled configuration.

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Check,
    Serve,
}
pub(super) struct Args {
    pub(super) mode: Mode,
    pub(super) config: String,
    pub(super) listen: Option<String>,
    pub(super) maximum_requests: u64,
    pub(super) maximum_connections: usize,
    pub(super) timeout_ms: u64,
}
impl Args {
    pub(super) fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, ()> {
        let mut args = args.into_iter();
        let mut check = false;
        let mut serve = false;
        let mut config = None;
        let mut listen = None;
        let mut maximum_requests = 0;
        let mut maximum_connections = 8;
        let mut timeout_ms = 5000;
        while let Some(argument) = args.next() {
            match argument.as_str() {
                "--check-config" => check = true,
                "--serve" => serve = true,
                "--config" => config = Some(args.next().ok_or(())?),
                "--listen" => listen = Some(args.next().ok_or(())?),
                "--max-requests" => {
                    maximum_requests = args.next().ok_or(())?.parse().map_err(|_| ())?
                }
                "--max-connections" => {
                    maximum_connections = args.next().ok_or(())?.parse().map_err(|_| ())?;
                    if !(1..=64).contains(&maximum_connections) {
                        return Err(());
                    }
                }
                "--connection-timeout-ms" => {
                    timeout_ms = args.next().ok_or(())?.parse().map_err(|_| ())?;
                    if !(1..=600_000).contains(&timeout_ms) {
                        return Err(());
                    }
                }
                _ => return Err(()),
            }
        }
        if check == serve || (serve && listen.is_none()) {
            return Err(());
        }
        Ok(Self {
            mode: if check { Mode::Check } else { Mode::Serve },
            config: config.ok_or(())?,
            listen,
            maximum_requests,
            maximum_connections,
            timeout_ms,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(args: &[&str]) -> Result<Args, ()> {
        Args::parse(args.iter().map(|arg| (*arg).to_owned()))
    }
    #[test]
    fn missing_ambiguous_unknown_and_out_of_bound_options_fail() {
        for args in [
            vec![],
            vec!["--config", "file"],
            vec!["--serve", "--config", "file"],
            vec![
                "--serve",
                "--check-config",
                "--config",
                "file",
                "--listen",
                "127.0.0.1:9192",
            ],
            vec!["--check-config", "--config"],
            vec!["--check-config", "--config", "file", "--unknown"],
            vec![
                "--check-config",
                "--config",
                "file",
                "--max-connections",
                "0",
            ],
            vec![
                "--check-config",
                "--config",
                "file",
                "--max-connections",
                "65",
            ],
            vec![
                "--check-config",
                "--config",
                "file",
                "--connection-timeout-ms",
                "0",
            ],
            vec![
                "--check-config",
                "--config",
                "file",
                "--connection-timeout-ms",
                "600001",
            ],
            vec!["--check-config", "--config", "file", "--max-requests", "-1"],
            vec![
                "--check-config",
                "--config",
                "file",
                "--max-requests",
                "18446744073709551616",
            ],
        ] {
            assert!(parse(&args).is_err());
        }
    }
    #[test]
    fn explicit_modes_keep_defaults_and_limit_boundaries() {
        let checked = parse(&["--check-config", "--config", "file"]).unwrap();
        assert!(checked.mode == Mode::Check);
        assert_eq!(checked.maximum_connections, 8);
        assert_eq!(checked.timeout_ms, 5000);
        assert_eq!(checked.maximum_requests, 0);
        let served = parse(&[
            "--serve",
            "--config",
            "file",
            "--listen",
            "127.0.0.1:9192",
            "--max-requests",
            "4",
            "--max-connections",
            "64",
            "--connection-timeout-ms",
            "600000",
        ])
        .unwrap();
        assert!(served.mode == Mode::Serve);
        assert_eq!(served.maximum_connections, 64);
        assert_eq!(served.maximum_requests, 4);
        assert_eq!(served.timeout_ms, 600_000);
    }
}
