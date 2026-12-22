// SPDX-License-Identifier: Apache-2.0
//! Bounded single-owner forwardAuth authorization/controller executable.
#![forbid(unsafe_code)]

#[path = "forwardauth/cli.rs"]
mod cli;
use cli::{Args, Mode};
use modsecurity_connector_traefik::authorization_service::{self, Options};
use modsecurity_core::error::{Error, ErrorCode};
use std::{env, net::SocketAddrV4, path::PathBuf, process::ExitCode};

fn failure(code: ErrorCode, message: &'static str) -> Error {
    Error::with(code, message, "traefik_forwardauth_service")
}
fn path_env(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let args = match Args::parse(env::args().skip(1)) {
        Ok(args) => args,
        Err(()) => {
            eprintln!("usage: traefik_forwardauth_service --check-config --config PATH\n       traefik_forwardauth_service --serve --config PATH --listen HOST:PORT [--max-requests N] [--connection-timeout-ms N] [--max-connections N]");
            return ExitCode::from(2);
        }
    };
    match run(args).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // Native rule/config errors can contain private paths/text. Keep
            // diagnostics classified and fixed, as in the retained service.
            eprintln!(
                "connector=traefik integration_mode=forwardAuth status=failed error={:?}",
                error.code
            );
            ExitCode::FAILURE
        }
    }
}

async fn run(args: Args) -> Result<(), Error> {
    let runtime = authorization_service::load_runtime(&args.config)?;
    if args.mode == Mode::Check {
        println!("connector=traefik integration_mode=forwardAuth config_status=valid");
        return Ok(());
    }
    let listen = args
        .listen
        .as_deref()
        .ok_or_else(|| failure(ErrorCode::InvalidConfig, "listen endpoint is missing"))?
        .parse::<SocketAddrV4>()
        .map_err(|_| failure(ErrorCode::InvalidConfig, "invalid listen endpoint"))?;
    let options = Options {
        listen,
        maximum_connections: args.maximum_connections,
        connection_timeout_ms: args.timeout_ms,
        maximum_requests: args.maximum_requests,
        companion_socket: path_env("MSCONNECTOR_TRAEFIK_FORWARDAUTH_COMPANION_SOCKET")
            .unwrap_or_else(|| {
                PathBuf::from("/run/modsecurity/traefik-forwardauth-companion.sock")
            }),
        provenance_socket: path_env("MSCONNECTOR_TRAEFIK_PROVENANCE_SOCKET"),
    };
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .map_err(|_| failure(ErrorCode::Io, "termination signal setup failed"))?;
    let stop = async move {
        tokio::select! {
            signal=terminate.recv()=>signal.ok_or_else(||failure(ErrorCode::Io,"termination signal is unavailable")),
            signal=tokio::signal::ctrl_c()=>signal.map_err(|_|failure(ErrorCode::Io,"interrupt signal failed")),
        }
    };
    let report = authorization_service::serve(&runtime, options, stop, || {
        println!("connector=traefik integration_mode=forwardAuth listen={listen} status=ready");
    })
    .await?;
    println!("connector=traefik integration_mode=forwardAuth status=stopped accepted={} completed={} failed={} observers={} observer_frames={} observer_errors={} forced_shutdown={}",
        report.accepted,report.completed,report.failed,report.observers,report.observer_frames,report.observer_errors,u8::from(report.forced_shutdown));
    Ok(())
}
