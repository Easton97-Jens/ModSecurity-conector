// SPDX-License-Identifier: Apache-2.0
//! Shared bootstrap for native Envoy ext_proc and canonical composite ext_authz.
//!
//! Configuration (environment):
//! - `ENGVOYEXT_PROC_RUNTIME_CONFIG`: operator shared Runtime configuration.
//! - `ENGVOYEXT_PROC_RULES_FILE`: legacy libModSecurity rules file; select
//!   exactly one of these two nonempty inputs.
//! - `MSCONNECTOR_ENVOY_NATIVE_RUN_ID`: optional operator-owned provenance,
//!   at most 80 ASCII alphanumeric/._- bytes, never supplied by a request.
//! - `ENGVOYEXT_PROC_LISTEN`: listen address, default `127.0.0.1:9903`
//!   (loopback; bind another address explicitly). The service is plaintext
//!   and unauthenticated, like a local ext_proc sidecar.
//! - `ENGVOYEXT_PROC_MAX_MESSAGE_BYTES`: largest decoded `ProcessingRequest`
//!   or authorization `CheckRequest`, default 4194304. Process workers also
//!   bound encoded replies and private RPC messages to this size; an oversized
//!   message ends its RPC with an error.
//! - `ENGVOYEXT_PROC_MAX_ACTIVE_STREAMS`: aggregate limit, default 64, capped at 128.
//! - `ENGVOYEXT_PROC_STREAM_IDLE_TIMEOUT_MS`: receive idle timeout, default 30000.
//! - `ENGVOYEXT_PROC_STREAM_MAX_LIFETIME_MS`: stream deadline, default 300000.
//! - `ENGVOYEXT_PROC_COMPOSITE`: `1` for the Envoy ext_authz and response-only
//!   ext_proc profile. The composite service requires a loopback listener.
//! - `ENGVOYEXT_PROC_AUTHZ_TRANSPORT`: `grpc` (default) or explicit `http` in
//!   composite mode. HTTP still requires the gRPC response observer.
//! - `ENGVOYEXT_PROC_AUTHZ_HTTP_SOCKET`: mandatory unused absolute HTTP socket
//!   path in an owned canonical mode-0700 directory. Linux kernel peer UID/GID
//!   must match the service; the socket is mode0600, with no TCP fallback.
//! - `ENGVOYEXT_PROC_ENGINE_WORKERS`: explicit `auto` or 1..=128, also bounded
//!   by active-stream capacity. Unset retains the in-process native owner.
//!   Composite gRPC requires a resolved count of exactly one. HTTP pools and
//!   composite counts above one remain unsupported; direct ext_proc supports
//!   the configured count.
//! - `ENGVOYEXT_PROC_ENGINE_SOCKET_DIR`: mandatory unused absolute directory
//!   for a pool; created mode0700 under protected canonical ancestors. Each
//!   child endpoint is mode0600 and checks the exact parent/child kernel PID.
//! - `ENGVOYEXT_PROC_WORKER_BUFFER_BYTES`: aggregate wire/relay reservations.
//!   Direct RPCs reserve `8 * max_message`; composite RPCs reserve
//!   `8 * (max_message + 5 + 32768 + 1048576)` for codec/H2 floors and framing.
//!   The default funds one reservation per active RPC. Child shares never
//!   round the aggregate up. Decoded protobuf/native heaps, other protocol
//!   allocations and total RSS are outside this wire/relay counter.
//! - `ENGVOYEXT_PROC_WORKER_SHUTDOWN_MS`: grace per frontend/relay/child drain stage,
//!   default10000, range1..=300000, followed by bounded kill/reap on failure.
//! - `ENGVOYEXT_PROC_WORKER_STALL_MS`: native-owner health deadline, default30000,
//!   range1..=300000. A stuck isolated owner exits abnormally; no P5 is invented.
//!
//! In process-pool mode each configured Core event destination becomes
//! `<event_path>.worker-<slot>-<pid>`, preserving an independent integrity chain.
//! The operator's base event path and configuration file are not rewritten.
//!
//! SIGTERM and SIGINT start a graceful shutdown: the listener stops and
//! streams in flight are allowed to finish. TCP keepalive and HTTP/2 pings
//! detect peers that vanished without closing the connection.

#![forbid(unsafe_code)]

use std::time::Duration;

use envoy_types::pb::envoy::service::auth::v3::authorization_server::AuthorizationServer;
use envoy_types::pb::envoy::service::ext_proc::v3::external_processor_server::ExternalProcessorServer;
use tokio_stream::wrappers::TcpListenerStream;
use tonic::transport::Server;

use crate::server::{ExtProcProcessor, StreamLimits};
use crate::{
    authz::CompositeAuthorization,
    native::{CompositeEngine, Engine},
};

/// Public binary identity and its compatible default rule selection.
#[derive(Clone, Copy, Debug)]
pub enum Invocation {
    /// The production ext_proc binary; composite mode remains operator-selected.
    ExtProc,
    /// The standalone ext_authz binary, always using the canonical composite.
    ExtAuthz {
        /// Existing demonstration rules used only when both operator inputs are absent.
        default_rules: &'static str,
    },
}

impl Invocation {
    fn default_listen(self) -> &'static str {
        match self {
            Self::ExtProc => "127.0.0.1:9903",
            Self::ExtAuthz { .. } => "127.0.0.1:50051",
        }
    }

    fn composite_required(self) -> bool {
        matches!(self, Self::ExtAuthz { .. })
    }

    fn default_rules(self) -> Option<String> {
        match self {
            Self::ExtProc => None,
            Self::ExtAuthz { default_rules } => Some(default_rules.to_owned()),
        }
    }
}

const DEFAULT_MAX_MESSAGE_BYTES: usize = 4 * 1024 * 1024;

/// Minimal stderr logger so the binary has no extra dependencies.
struct StderrLogger;

fn write_log_record(
    writer: &mut impl std::io::Write,
    record: &log::Record<'_>,
) -> std::io::Result<()> {
    // A formatted write can emit several fragments. Worker processes share
    // stderr, so materialize the complete record before the I/O boundary.
    let line = format!(
        "{} [{}] {}\n",
        record.level(),
        record.target(),
        record.args()
    );
    writer.write_all(line.as_bytes())
}

impl log::Log for StderrLogger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            write_log_record(&mut std::io::stderr().lock(), record)
                .expect("failed writing service log");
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

fn stream_limit<T: std::str::FromStr>(name: &str, default: T) -> Result<T, String> {
    match env_text(name)? {
        Some(value) => value
            .parse()
            .map_err(|_| format!("invalid {name}: expected a positive integer in range")),
        None => Ok(default),
    }
}

/// Resolves when SIGTERM or SIGINT arrives.
pub(crate) async fn shutdown_signal() {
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

pub(crate) async fn wait_for_shutdown(mut receiver: tokio::sync::watch::Receiver<bool>) {
    loop {
        if *receiver.borrow() {
            return;
        }
        if receiver.changed().await.is_err() {
            return;
        }
    }
}

/// Run the selected native service with shared limits, owner and shutdown.
///
/// # Errors
/// Invalid operator configuration, native SDK/rules initialization, listener,
/// gRPC serving and native-worker failures are returned before successful exit.
pub async fn serve(invocation: Invocation) -> Result<(), Box<dyn std::error::Error>> {
    log::set_logger(&LOGGER).map_err(|_| "logger already installed")?;
    log::set_max_level(log::LevelFilter::Info);

    let runtime_config = env_text("ENGVOYEXT_PROC_RUNTIME_CONFIG")?;
    let mut rules_file = env_text("ENGVOYEXT_PROC_RULES_FILE")?;
    if runtime_config.is_none() && rules_file.is_none() {
        rules_file = invocation.default_rules();
    }
    if !matches!((&runtime_config, &rules_file), (Some(path), None) | (None, Some(path)) if !path.is_empty())
    {
        return Err("select exactly one nonempty ENGVOYEXT_PROC_RUNTIME_CONFIG or ENGVOYEXT_PROC_RULES_FILE".into());
    }
    let listen = env_text("ENGVOYEXT_PROC_LISTEN")?
        .unwrap_or_else(|| invocation.default_listen().to_owned());
    let addr: std::net::SocketAddr = listen
        .parse()
        .map_err(|_| format!("invalid ENGVOYEXT_PROC_LISTEN: {listen}"))?;
    let composite = match env_text("ENGVOYEXT_PROC_COMPOSITE")?.as_deref() {
        Some("1") if addr.ip().is_loopback() => true,
        Some("1") => return Err("the Envoy composite service requires a loopback listener".into()),
        Some("0") if invocation.composite_required() => {
            return Err("envoy-ext-authz requires canonical composite mode".into());
        }
        None if invocation.composite_required() && addr.ip().is_loopback() => true,
        None if invocation.composite_required() => {
            return Err("the Envoy composite service requires a loopback listener".into());
        }
        Some("0") | None => false,
        Some(_) => return Err("ENGVOYEXT_PROC_COMPOSITE must be 0 or 1".into()),
    };
    let http = match env_text("ENGVOYEXT_PROC_AUTHZ_TRANSPORT")?.as_deref() {
        None | Some("grpc") => false,
        Some("http") if composite => true,
        Some("http") => return Err("HTTP authorization requires canonical composite mode".into()),
        Some(_) => return Err("ENGVOYEXT_PROC_AUTHZ_TRANSPORT must be grpc or http".into()),
    };
    let http_socket = env_text("ENGVOYEXT_PROC_AUTHZ_HTTP_SOCKET")?;
    let http_socket = match (http, http_socket) {
        (true, Some(path)) if !path.is_empty() => Some(path),
        (true, _) => {
            return Err("HTTP authorization requires ENGVOYEXT_PROC_AUTHZ_HTTP_SOCKET".into())
        }
        (false, None) => None,
        (false, Some(_)) => {
            return Err("ENGVOYEXT_PROC_AUTHZ_HTTP_SOCKET requires HTTP authorization".into())
        }
    };
    let max_message_bytes = match env_text("ENGVOYEXT_PROC_MAX_MESSAGE_BYTES")? {
        Some(value) => value
            .parse::<usize>()
            .ok()
            .filter(|bytes| *bytes > 0)
            .ok_or_else(|| format!("invalid ENGVOYEXT_PROC_MAX_MESSAGE_BYTES: {value}"))?,
        None => DEFAULT_MAX_MESSAGE_BYTES,
    };

    let defaults = StreamLimits::default();
    let limits = StreamLimits {
        max_active_streams: stream_limit(
            "ENGVOYEXT_PROC_MAX_ACTIVE_STREAMS",
            defaults.max_active_streams,
        )?,
        idle_timeout_ms: stream_limit(
            "ENGVOYEXT_PROC_STREAM_IDLE_TIMEOUT_MS",
            defaults.idle_timeout_ms,
        )?,
        max_lifetime_ms: stream_limit(
            "ENGVOYEXT_PROC_STREAM_MAX_LIFETIME_MS",
            defaults.max_lifetime_ms,
        )?,
    };
    if crate::worker_pool::serve_if_configured(
        addr,
        composite,
        http,
        runtime_config.clone(),
        rules_file.clone(),
        limits,
        max_message_bytes,
    )
    .await?
    {
        return Ok(());
    }
    let http_listener = http_socket
        .as_deref()
        .map(|path| crate::http_authz::Listener::bind(std::path::Path::new(path)))
        .transpose()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let bound = listener.local_addr()?;
    let (processor, authorization, http_authorization, worker) = if composite {
        let (engine, worker) = if let Some(path) = runtime_config {
            CompositeEngine::start_with_configuration(path, limits)?
        } else {
            CompositeEngine::start(rules_file.ok_or("rules selection is missing")?, limits)?
        };
        let authorization = if http {
            CompositeAuthorization::new_http(engine, limits)
        } else {
            CompositeAuthorization::new(engine, limits)
        };
        let processor = ExtProcProcessor::with_composite(authorization.clone(), limits);
        let (grpc, http) = if http {
            (None, Some(authorization))
        } else {
            (
                Some(
                    AuthorizationServer::new(authorization)
                        .max_decoding_message_size(max_message_bytes),
                ),
                None,
            )
        };
        (processor, grpc, http, worker)
    } else {
        let (engine, worker) = if let Some(path) = runtime_config {
            Engine::start_with_configuration(path)?
        } else {
            Engine::start(rules_file.ok_or("rules selection is missing")?)?
        };
        (
            ExtProcProcessor::with_native_engine(engine, limits),
            None,
            None,
            worker,
        )
    };
    let service =
        ExternalProcessorServer::new(processor).max_decoding_message_size(max_message_bytes);

    log::info!(
        "engvoyext_proc serving ext_proc on {bound} (max message {max_message_bytes} bytes)"
    );
    let (shutdown, receiver) = tokio::sync::watch::channel(false);
    let signal_sender = shutdown.clone();
    let signal_task = tokio::spawn(async move {
        shutdown_signal().await;
        let _ = signal_sender.send(true);
    });
    let served = {
        let grpc = Server::builder()
            .tcp_keepalive(Some(Duration::from_secs(60)))
            .http2_keepalive_interval(Some(Duration::from_secs(30)))
            .http2_keepalive_timeout(Some(Duration::from_secs(10)))
            .add_service(service)
            .add_optional_service(authorization)
            .serve_with_incoming_shutdown(
                TcpListenerStream::new(listener),
                wait_for_shutdown(receiver.clone()),
            );
        let grpc = async move { grpc.await.map_err(|error| error.to_string()) };
        match (http_listener, http_authorization) {
            (Some(listener), Some(authorization)) => {
                log::info!("Envoy private HTTP authorization is active");
                let http = async move {
                    listener
                        .serve(authorization, limits, receiver)
                        .await
                        .map_err(|error| error.to_string())
                };
                tokio::pin!(grpc, http);
                tokio::select! {
                    result = &mut grpc => {
                        let _ = shutdown.send(true);
                        let other = http.await;
                        result.and(other)
                    }
                    result = &mut http => {
                        let _ = shutdown.send(true);
                        let other = grpc.await;
                        result.and(other)
                    }
                }
            }
            (None, None) => grpc.await,
            _ => Err("inconsistent HTTP authorization startup".to_owned()),
        }
    };
    signal_task.abort();
    let _ = signal_task.await;
    worker.join().map_err(|_| "ModSecurity worker panicked")?;
    served?;
    log::info!("engvoyext_proc stopped");
    Ok(())
}

#[cfg(test)]
mod log_tests {
    use super::write_log_record;
    use std::io::{self, Write};

    #[test]
    fn formatted_startup_record_crosses_the_writer_as_one_complete_buffer() {
        #[derive(Default)]
        struct RecordWriter(Vec<u8>);
        impl Write for RecordWriter {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                assert!(self.0.is_empty(), "a process log record was fragmented");
                self.0.extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let version = "3.0.19";
        let mut output = RecordWriter::default();
        write_log_record(
            &mut output,
            &log::Record::builder()
                .level(log::Level::Info)
                .target("native-worker")
                .args(format_args!("loaded ModSecurity v{version} (Linux)"))
                .build(),
        )
        .unwrap();
        assert_eq!(
            output.0,
            b"INFO [native-worker] loaded ModSecurity v3.0.19 (Linux)\n"
        );
    }
}
