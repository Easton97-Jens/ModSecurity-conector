// SPDX-License-Identifier: Apache-2.0
//! Bounded SPOP sessions and the original Core MRC1 context on one native owner.
//! The retained request-only diagnostic executable has a separate explicit role.
#![forbid(unsafe_code)]

use futures_util::{stream::FuturesUnordered, StreamExt};
use modsecurity_connector_native_engine::NativeOps;
use modsecurity_core::{
    error::{Error, ErrorCode},
    profile_registry,
    runtime::{
        connector_runtime::{CompanionRegistry, Runtime},
        private_unix::PrivateListener,
        response_companion_transport::{Config, Connection},
    },
    transaction_contract::{clock_now_ms, ErrorClass},
};
use std::{
    future::Future,
    net::{Ipv4Addr, SocketAddrV4},
    path::PathBuf,
    pin::Pin,
    time::Duration,
};
use tokio::{
    net::TcpListener,
    time::{interval, Instant, MissedTickBehavior},
};
use zeroize::Zeroizing;

mod io;
mod session;

pub(super) fn error(code: ErrorCode, message: &'static str) -> Error {
    Error::with(code, message, "haproxy_spop_agent")
}

/// A configured native Runtime. It and all its futures stay on their owner.
pub struct Backend {
    runtime: Runtime<NativeOps>,
    run_id: Option<Zeroizing<String>>,
}
impl Backend {
    /// Load the canonical sample/companion route, retaining original headers.
    /// The run identity is supplied by the operator, never by SPOP/HTTP input.
    ///
    /// # Errors
    /// Config/rules/native startup, invalid operator identity or an ID override
    /// that would override the original HAProxy transaction/event ID. Core's
    /// separately generated canonical context ID remains unchanged.
    pub fn load(config_path: &str, run_id: Option<String>) -> Result<Self, Error> {
        let run_id = run_id.filter(|value| !value.is_empty()).map(Zeroizing::new);
        if run_id.as_ref().is_some_and(|value| !valid_run_id(value)) {
            return Err(error(
                ErrorCode::InvalidConfig,
                "invalid operator run identity",
            ));
        }
        let mut runtime = Runtime::create("haproxy", config_path, |_| NativeOps::new("haproxy"))
            .map_err(|_| error(ErrorCode::InvalidConfig, "native Runtime startup failed"))?;
        let config = runtime.configuration().config();
        if config.transaction_id.is_some() || config.transaction_id_expr.is_some() {
            return Err(error(
                ErrorCode::InvalidConfig,
                "SPOP requires the original host transaction ID",
            ));
        }
        let profile = *profile_registry::find("haproxy-spoe-spop")
            .ok_or_else(|| error(ErrorCode::Internal, "canonical SPOP profile is missing"))?;
        if !runtime.set_event_integration_mode("spoe-spop-agent")
            || !runtime.set_transaction_profile(profile)
        {
            return Err(error(
                ErrorCode::UnsupportedCapability,
                "canonical SPOP profile setup failed",
            ));
        }
        Ok(Self { runtime, run_id })
    }
}
fn valid_run_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 80
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

/// Explicit single-owner service limits. This bounded entry does not yet
/// implement the retained C agent's worker/cross-identity/default-capacity CLI.
pub struct Options {
    /// Literal 127.0.0.1 and a nonzero TCP port.
    pub listen: SocketAddrV4,
    /// Absolute private MRC1 socket; Core checks its parent/owner/mode/inode.
    pub companion_socket: PathBuf,
    /// Admitted SPOP connections, including health checks and pending I/O, 1..64.
    pub maximum_connections: usize,
    /// Absolute budget per whole SPOP frame/read or ACK/write, 1..300000 ms.
    pub io_timeout_ms: u64,
    /// Accepted SPOP sessions before draining; zero runs until a signal.
    pub maximum_sessions: u64,
}
impl Options {
    fn validate(&self) -> Result<(), Error> {
        if *self.listen.ip() != Ipv4Addr::LOCALHOST
            || self.listen.port() == 0
            || !(1..=64).contains(&self.maximum_connections)
            || !(1..=300_000).contains(&self.io_timeout_ms)
        {
            return Err(error(
                ErrorCode::InvalidConfig,
                "invalid SPOP endpoint or limits",
            ));
        }
        Ok(())
    }
}

/// Payload/capability-free controller counts, without claiming physical HTTP output.
#[derive(Default)]
pub struct Report {
    /// Accepted SPOP sockets, including health checks.
    pub accepted: u64,
    /// Completely served SPOP sessions.
    pub completed: u64,
    /// Failed/closed SPOP sessions.
    pub failed: u64,
    /// Complete original-context MRC1 frame/result transfers.
    pub observer_frames: u64,
    /// Closed/failed MRC1 transports.
    pub observer_errors: u64,
    /// Grace elapsed with pending sockets or native contexts.
    pub forced_shutdown: bool,
}

struct RegistryCleanup<'a, 'r>(&'a CompanionRegistry<'r, NativeOps>);
impl Drop for RegistryCleanup<'_, '_> {
    fn drop(&mut self) {
        let _ = self.0.shutdown_with_error(ErrorClass::Connector);
    }
}

/// Drive SPOP, private MRC1 and pending expiry cooperatively on the native owner.
/// The private listener is ready before any response handle can be published.
/// A signal stops SPOP admission and drains for one I/O budget. Dropped socket
/// futures retain typed connector cleanup; no native callback is preempted.
/// CPU/process workers and hard native-hang isolation remain required work.
///
/// # Errors
/// Endpoint/private socket setup, monotonic clock, stop notification or checked
/// cleanup failure. Operator/native paths and rule text are never returned.
pub async fn serve(
    backend: &Backend,
    options: Options,
    stop: impl Future<Output = Result<(), Error>>,
    ready: impl FnOnce(),
) -> Result<Report, Error> {
    options.validate()?;
    let runtime = &backend.runtime;
    let config = runtime.configuration();
    let registry = CompanionRegistry::new();
    registry.configure(
        config.response_companion_pending_limit(),
        config.response_companion_total_limit(),
    )?;
    let _cleanup = RegistryCleanup(&registry);
    let mut companion = PrivateListener::bind(&options.companion_socket, 32).map_err(|_| {
        error(
            ErrorCode::InvalidConfig,
            "private companion listener setup failed",
        )
    })?;
    let listener = TcpListener::bind(options.listen)
        .await
        .map_err(|_| error(ErrorCode::Io, "SPOP listener setup failed"))?;
    let transport = Config {
        expected_peer: (
            modsecurity_core::os::effective_uid(),
            modsecurity_core::os::effective_gid(),
        ),
        io_timeout_ms: match config.late_intervention_timeout_ms() {
            0 => options.io_timeout_ms,
            value => u64::try_from(value)
                .map_err(|_| error(ErrorCode::InvalidConfig, "observer timeout exceeds bound"))?,
        },
        max_header_count: config.header_count_limit(),
        max_header_bytes: config.total_header_limit(),
    };
    let mut report = Report::default();
    {
        type Task<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;
        let mut sessions: FuturesUnordered<Task<'_, Result<(), Error>>> = FuturesUnordered::new();
        let mut observers: FuturesUnordered<
            Task<'_, Result<Connection<'_, '_, NativeOps, io::UnixIo>, Error>>,
        > = FuturesUnordered::new();
        let mut tick = interval(Duration::from_millis(1));
        tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
        tokio::pin!(stop);
        let mut stop_received = false;
        let mut draining: Option<Instant> = None;
        ready();
        loop {
            let now = clock_now_ms();
            if now == 0 {
                return Err(error(ErrorCode::Io, "monotonic clock is unavailable"));
            }
            registry.expire(now)?;
            if options.maximum_sessions != 0
                && report.accepted >= options.maximum_sessions
                && draining.is_none()
            {
                draining = Some(
                    Instant::now()
                        + Duration::from_millis(
                            options
                                .io_timeout_ms
                                .saturating_add(config.response_companion_ttl_ms()),
                        ),
                );
            }
            if let Some(deadline) = draining {
                if sessions.is_empty() && observers.is_empty() && registry.stats()?.occupied == 0 {
                    break;
                }
                if Instant::now() >= deadline {
                    report.forced_shutdown = true;
                    break;
                }
            }
            if observers.len() < config.response_companion_total_limit() {
                if let Some(socket) = companion
                    .accept()
                    .map_err(|_| error(ErrorCode::Io, "private companion accept failed"))?
                {
                    // PrivateListener and the kernel credential adapter both
                    // enforce the explicitly selected same-identity peer.
                    let connection =
                        Connection::new_async(&registry, io::UnixIo::adopt(socket)?, transport)?;
                    observers.push(Box::pin(connection.serve_next_async()));
                }
            }
            tokio::select! {
                stopped = &mut stop, if !stop_received => {
                    stopped?;
                    stop_received = true;
                    let end = Instant::now() + Duration::from_millis(options.io_timeout_ms);
                    draining = Some(draining.map_or(end, |previous| previous.min(end)));
                },
                accepted = listener.accept(), if draining.is_none() && sessions.len() < options.maximum_connections => {
                    let (stream, peer) = accepted.map_err(|_| error(ErrorCode::Io, "SPOP accept failed"))?;
                    if !peer.ip().is_loopback() { return Err(error(ErrorCode::Protocol, "nonlocal SPOP peer")); }
                    sessions.push(Box::pin(session::serve(backend, &registry, stream, options.io_timeout_ms)));
                    report.accepted += 1;
                },
                completed = sessions.next(), if !sessions.is_empty() => {
                    match completed {
                        Some(Ok(())) => report.completed += 1,
                        Some(Err(_)) => report.failed += 1,
                        None => {},
                    }
                },
                completed = observers.next(), if !observers.is_empty() => {
                    match completed {
                        Some(Ok(connection)) => {
                            report.observer_frames += 1;
                            observers.push(Box::pin(connection.serve_next_async()));
                        },
                        Some(Err(_)) => report.observer_errors += 1,
                        None => {},
                    }
                },
                _ = tick.tick() => {},
            }
        }
        // All partial socket futures and active native leases drop before the
        // pending registry entries, listeners and Runtime below.
    }
    drop(listener);
    companion
        .stop()
        .map_err(|_| error(ErrorCode::Io, "private companion cleanup failed"))?;
    registry.shutdown_with_error(ErrorClass::Connector)?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn operator_identity_and_single_owner_limits_are_explicit() {
        assert!(valid_run_id(&"x".repeat(80)));
        assert!(valid_run_id("operator_run-1.0"));
        for value in ["", "run:other", "run\nother", &"x".repeat(81)] {
            assert!(!valid_run_id(value));
        }
        let mut options = Options {
            listen: "127.0.0.1:12345".parse().unwrap(),
            companion_socket: PathBuf::from("/run/private/mrc1.sock"),
            maximum_connections: 16,
            io_timeout_ms: 2000,
            maximum_sessions: 0,
        };
        assert!(options.validate().is_ok());
        options.maximum_connections = 65;
        assert!(options.validate().is_err());
        options.maximum_connections = 1;
        options.listen = "0.0.0.0:12345".parse().unwrap();
        assert!(options.validate().is_err());
    }
}
