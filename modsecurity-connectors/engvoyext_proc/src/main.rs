//! `engvoyext_proc` binary: serves the Envoy ext_proc gRPC service.
//!
//! Configuration (environment):
//! - `ENGVOYEXT_PROC_LISTEN`: listen address, default `127.0.0.1:9903`
//!   (loopback; bind another address explicitly). The service is plaintext
//!   and unauthenticated, like a local ext_proc sidecar.
//! - `ENGVOYEXT_PROC_MAX_MESSAGE_BYTES`: largest accepted `ProcessingRequest`,
//!   default 4194304 (tonic's default). Raise it when Envoy buffers bodies
//!   larger than that; an oversized message ends the stream with an error.
//!
//! SIGTERM and SIGINT start a graceful shutdown: the listener stops and
//! streams in flight are allowed to finish. TCP keepalive and HTTP/2 pings
//! detect peers that vanished without closing the connection.

use std::sync::Arc;
use std::time::Duration;

use envoy_types::pb::envoy::service::ext_proc::v3::external_processor_server::ExternalProcessorServer;
use tonic::transport::Server;

use modsecurity_connector_envoy_ext_proc::decision::ModSecurityInspector;
use modsecurity_connector_envoy_ext_proc::server::ExtProcProcessor;

const DEFAULT_LISTEN: &str = "127.0.0.1:9903";
const DEFAULT_MAX_MESSAGE_BYTES: usize = 4 * 1024 * 1024;

/// Minimal stderr logger so the binary has no extra dependencies.
struct StderrLogger;

impl log::Log for StderrLogger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            eprintln!("{} [{}] {}", record.level(), record.target(), record.args());
        }
    }

    fn flush(&self) {}
}

/// The static logger instance required by `log::set_logger`.
static LOGGER: StderrLogger = StderrLogger;

/// Read an environment variable; a value that is not valid UTF-8 is an
/// error, never a silent fallback to the default.
fn env_text(name: &str) -> Result<Option<String>, String> {
    match std::env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(_)) => Err(format!("{name} is not valid UTF-8")),
    }
}

/// Resolves when SIGTERM or SIGINT arrives.
async fn shutdown_signal() {
    use tokio::signal::unix::{signal, SignalKind};

    let mut terminate = match signal(SignalKind::terminate()) {
        Ok(stream) => stream,
        Err(error) => {
            log::warn!("engvoyext_proc: cannot install the SIGTERM handler: {error}");
            // Keep serving; Ctrl-C (SIGINT) still shuts down.
            let _ = tokio::signal::ctrl_c().await;
            return;
        }
    };
    tokio::select! {
        _ = terminate.recv() => log::info!("engvoyext_proc: SIGTERM, shutting down"),
        _ = tokio::signal::ctrl_c() => log::info!("engvoyext_proc: SIGINT, shutting down"),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    log::set_logger(&LOGGER).map_err(|_| "logger already installed")?;
    log::set_max_level(log::LevelFilter::Info);

    let listen = env_text("ENGVOYEXT_PROC_LISTEN")?.unwrap_or_else(|| DEFAULT_LISTEN.to_string());
    let addr: std::net::SocketAddr = listen
        .parse()
        .map_err(|_| format!("invalid ENGVOYEXT_PROC_LISTEN: {listen}"))?;
    let max_message_bytes = match env_text("ENGVOYEXT_PROC_MAX_MESSAGE_BYTES")? {
        Some(value) => value
            .parse::<usize>()
            .ok()
            .filter(|bytes| *bytes > 0)
            .ok_or_else(|| format!("invalid ENGVOYEXT_PROC_MAX_MESSAGE_BYTES: {value}"))?,
        None => DEFAULT_MAX_MESSAGE_BYTES,
    };

    let processor = ExtProcProcessor::new(Arc::new(ModSecurityInspector::new()));
    let service =
        ExternalProcessorServer::new(processor).max_decoding_message_size(max_message_bytes);

    log::info!("engvoyext_proc serving ext_proc on {addr} (max message {max_message_bytes} bytes)");
    Server::builder()
        .tcp_keepalive(Some(Duration::from_secs(60)))
        .http2_keepalive_interval(Some(Duration::from_secs(30)))
        .http2_keepalive_timeout(Some(Duration::from_secs(10)))
        .add_service(service)
        .serve_with_shutdown(addr, shutdown_signal())
        .await?;
    log::info!("engvoyext_proc stopped");
    Ok(())
}
