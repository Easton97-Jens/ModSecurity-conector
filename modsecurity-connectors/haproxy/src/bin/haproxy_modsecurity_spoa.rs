// SPDX-License-Identifier: Apache-2.0
//! Explicit bounded single-owner SPOP/MRC1 service entry.
#![forbid(unsafe_code)]

use modsecurity_connector_haproxy::spop::agent::{self, Backend, Options};
use modsecurity_core::error::{Error, ErrorCode};
use std::{env, net::SocketAddrV4, path::PathBuf, process::ExitCode};

struct Args {
    config: String,
    check: bool,
    listen: Option<SocketAddrV4>,
    companion: Option<PathBuf>,
    connections: usize,
    timeout: u64,
    sessions: u64,
}
impl Args {
    fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, ()> {
        let mut args = args.into_iter();
        let mut result = Self {
            config: String::new(),
            check: false,
            listen: None,
            companion: None,
            connections: 16,
            timeout: 2000,
            sessions: 0,
        };
        while let Some(key) = args.next() {
            if key == "--check-config" {
                result.check = true;
                continue;
            }
            let value = args.next().filter(|value| !value.is_empty()).ok_or(())?;
            match key.as_str() {
                "--config" => result.config = value,
                "--listen" => result.listen = Some(value.parse().map_err(|_| ())?),
                "--companion-socket" => result.companion = Some(value.into()),
                "--max-connections" => {
                    result.connections = usize::try_from(number(&value)?).map_err(|_| ())?
                }
                "--io-timeout-ms" => result.timeout = number(&value)?,
                "--max-sessions" => result.sessions = number(&value)?,
                _ => return Err(()),
            }
        }
        if result.config.is_empty()
            || !(1..=64).contains(&result.connections)
            || !(1..=300_000).contains(&result.timeout)
            || (!result.check && (result.listen.is_none() || result.companion.is_none()))
        {
            return Err(());
        }
        if result
            .listen
            .is_some_and(|listen| !listen.ip().is_loopback() || listen.port() == 0)
            || result
                .companion
                .as_ref()
                .is_some_and(|path| !path.is_absolute())
        {
            return Err(());
        }
        Ok(result)
    }
}
fn number(value: &str) -> Result<u64, ()> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(());
    }
    value.parse().map_err(|_| ())
}
fn error(code: ErrorCode, message: &'static str) -> Error {
    Error::with(code, message, "haproxy_modsecurity_spoa")
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let args = match Args::parse(env::args().skip(1)) {
        Ok(args) => args,
        Err(()) => {
            eprintln!("usage: haproxy_modsecurity_spoa --config PATH --listen 127.0.0.1:PORT --companion-socket PATH [--max-connections N] [--io-timeout-ms N] [--max-sessions N]\n       haproxy_modsecurity_spoa --check-config --config PATH");
            return ExitCode::from(2);
        }
    };
    match run(args).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!(
                "connector=haproxy integration_mode=spoe-spop-agent status=failed error={:?}",
                err.code
            );
            ExitCode::FAILURE
        }
    }
}
async fn run(args: Args) -> Result<(), Error> {
    let run_id = match env::var("MSCONNECTOR_HAPROXY_SPOP_RUN_ID") {
        Ok(value) => Some(value),
        Err(env::VarError::NotPresent) => None,
        Err(_) => {
            return Err(error(
                ErrorCode::InvalidConfig,
                "invalid operator run identity",
            ))
        }
    };
    let backend = Backend::load(&args.config, run_id)?;
    if args.check {
        println!("connector=haproxy integration_mode=spoe-spop-agent config_status=valid");
        return Ok(());
    }
    let listen = args
        .listen
        .ok_or_else(|| error(ErrorCode::InvalidConfig, "listen endpoint is missing"))?;
    let options = Options {
        listen,
        companion_socket: args
            .companion
            .ok_or_else(|| error(ErrorCode::InvalidConfig, "private endpoint is missing"))?,
        maximum_connections: args.connections,
        io_timeout_ms: args.timeout,
        maximum_sessions: args.sessions,
    };
    // Install both handlers before readiness, including before the first poll
    // of the signal branch in the service controller.
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .map_err(|_| error(ErrorCode::Io, "termination signal setup failed"))?;
    let mut interrupt = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())
        .map_err(|_| error(ErrorCode::Io, "interrupt signal setup failed"))?;
    let stop = async move {
        tokio::select! {
            signal = terminate.recv() => signal.ok_or_else(|| error(ErrorCode::Io, "termination signal is unavailable")),
            signal = interrupt.recv() => signal.ok_or_else(|| error(ErrorCode::Io, "interrupt signal is unavailable")),
        }
    };
    let report = agent::serve(&backend, options, stop, || {
        println!("connector=haproxy integration_mode=spoe-spop-agent listen={listen} status=ready");
    })
    .await?;
    println!("connector=haproxy integration_mode=spoe-spop-agent status=stopped accepted={} completed={} failed={} observer_frames={} observer_errors={} forced_shutdown={}",
        report.accepted, report.completed, report.failed, report.observer_frames, report.observer_errors, u8::from(report.forced_shutdown));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(values: &[&str]) -> Result<Args, ()> {
        Args::parse(values.iter().map(|value| (*value).to_owned()))
    }
    #[test]
    fn missing_private_route_or_unbounded_or_public_endpoint_cannot_start() {
        assert!(parse(&["--check-config", "--config", "runtime.conf"]).is_ok());
        assert!(parse(&[
            "--config",
            "runtime.conf",
            "--listen",
            "127.0.0.1:12345",
            "--companion-socket",
            "/run/private/mrc1.sock"
        ])
        .is_ok());
        for values in [
            vec!["--config", "runtime.conf"],
            vec![
                "--check-config",
                "--config",
                "runtime.conf",
                "--max-connections",
                "65",
            ],
            vec![
                "--check-config",
                "--config",
                "runtime.conf",
                "--max-connections",
                "0",
            ],
            vec![
                "--check-config",
                "--config",
                "runtime.conf",
                "--io-timeout-ms",
                "+1",
            ],
            vec![
                "--check-config",
                "--config",
                "runtime.conf",
                "--listen",
                "0.0.0.0:12345",
            ],
            vec![
                "--check-config",
                "--config",
                "runtime.conf",
                "--listen",
                "127.0.0.1:0",
            ],
            vec![
                "--check-config",
                "--config",
                "runtime.conf",
                "--companion-socket",
                "relative.sock",
            ],
        ] {
            assert!(parse(&values).is_err());
        }
    }
}
