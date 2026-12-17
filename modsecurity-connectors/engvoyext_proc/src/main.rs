//! `engvoyext_proc` binary: serves the Envoy ext_proc gRPC service.
//!
//! Configuration: `ENGVOYEXT_PROC_LISTEN` (default `0.0.0.0:9903`).

use std::sync::Arc;

use envoy_types::pb::envoy::service::ext_proc::v3::external_processor_server::ExternalProcessorServer;
use tonic::transport::Server;

use modsecurity_connector_envoy_ext_proc::decision::ModSecurityInspector;
use modsecurity_connector_envoy_ext_proc::server::ExtProcProcessor;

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

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    log::set_logger(&LOGGER).map_err(|_| "logger already installed")?;
    log::set_max_level(log::LevelFilter::Info);

    let listen =
        std::env::var("ENGVOYEXT_PROC_LISTEN").unwrap_or_else(|_| "0.0.0.0:9903".to_string());
    let addr: std::net::SocketAddr = listen
        .parse()
        .map_err(|_| format!("invalid ENGVOYEXT_PROC_LISTEN: {listen}"))?;

    let processor = ExtProcProcessor::new(Arc::new(ModSecurityInspector::new()));

    log::info!("engvoyext_proc serving ext_proc on {addr}");
    Server::builder()
        .add_service(ExternalProcessorServer::new(processor))
        .serve(addr)
        .await?;
    Ok(())
}
