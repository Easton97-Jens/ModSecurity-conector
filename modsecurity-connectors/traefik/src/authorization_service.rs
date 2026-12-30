// SPDX-License-Identifier: Apache-2.0
//! Single native owner with bounded local socket futures. CPU/process workers
//! and complete host/reload/load qualification remain separate migration work.

use crate::{
    authorization_io::{TcpIo, UnixIo},
    provenance::Provenance,
};
use modsecurity_connector_native_engine::NativeOps;
use modsecurity_core::{
    error::{Error, ErrorCode},
    profile_registry,
    runtime::{
        connector_runtime::{CompanionRegistry, Runtime},
        http_authorization_service::{tcp, Service, TrustedBinding},
        private_unix::PrivateListener,
        response_companion_transport::{Config, Connection},
    },
    transaction_contract::{clock_now_ms, Profile},
};
use std::{
    future::Future,
    net::{Ipv4Addr, SocketAddrV4},
    path::PathBuf,
    time::Duration,
};
use tokio::time::{interval, Instant, MissedTickBehavior};

mod pool;
use pool::Pool;
const URI_HEADERS: &[&str] = &["X-Forwarded-Uri", "X-Original-Uri"];

/// Explicit operator-selected service endpoints and admission. No HTTP field
/// selects a profile, socket path, deadline or connection limit.
pub struct Options {
    /// Literal loopback IPv4 address with a nonzero port.
    pub listen: SocketAddrV4,
    /// Accepted HTTP sockets, including queued/in-progress I/O and cleanup.
    pub maximum_connections: usize,
    /// Absolute HTTP read budget, fresh reply write budget and signal grace.
    pub connection_timeout_ms: u64,
    /// Accepted HTTP requests before draining; zero means unlimited.
    pub maximum_requests: u64,
    /// Required private MRC1 endpoint; bound before readiness/any handle output.
    pub companion_socket: PathBuf,
    /// Optional MTP1 private provenance binding, retaining the existing contract.
    pub provenance_socket: Option<PathBuf>,
}
impl Options {
    fn validate(&self) -> Result<(), Error> {
        if *self.listen.ip() != Ipv4Addr::LOCALHOST
            || self.listen.port() == 0
            || !(1..=64).contains(&self.maximum_connections)
            || !(1..=tcp::MAX_TIMEOUT_MS).contains(&self.connection_timeout_ms)
        {
            return Err(error(
                ErrorCode::InvalidConfig,
                "invalid forwardAuth service limits",
            ));
        }
        Ok(())
    }
}
/// Payload/capability-free controller accounting, not an end-client host proof.
#[derive(Debug, Default, Clone, Copy)]
pub struct Report {
    /// Accepted authorization sockets.
    pub accepted: u64,
    /// Whole authorization replies actually written.
    pub completed: u64,
    /// Failed authorization transports.
    pub failed: u64,
    /// Accepted private observer sockets.
    pub observers: u64,
    /// Complete MRC1 frame/result exchanges.
    pub observer_frames: u64,
    /// Closed/failed private observer transports.
    pub observer_errors: u64,
    /// Grace elapsed while connections, native leases or private reservations remained.
    pub forced_shutdown: bool,
}
fn error(code: ErrorCode, message: &'static str) -> Error {
    Error::with(code, message, "traefik_forwardauth_service")
}

fn classic_profile() -> Result<Profile<'static>, Error> {
    let mut profile = *profile_registry::find("traefik-forwardauth").ok_or_else(|| {
        error(
            ErrorCode::Internal,
            "canonical forwardAuth profile is missing",
        )
    })?;
    // The retained classic observer only acknowledges log-only after commit.
    profile.strict_post_commit_action = 0;
    Ok(profile)
}

/// Load the actual configured engine and canonical classic observer route.
/// Startup diagnostics stay fixed: native config/rule paths/text are not logged.
///
/// # Errors
/// Configuration/engine startup, integration identity or unsupported route mode.
pub fn load_runtime(config_path: &str) -> Result<Runtime<NativeOps>, Error> {
    let mut runtime = Runtime::create("traefik", config_path, |_| NativeOps::new("traefik"))
        .map_err(|_| error(ErrorCode::InvalidConfig, "config/start failed"))?;
    // Same retained classic MRC1 observer route: its late acknowledgement is
    // log-only, so it cannot advertise a Strict postcommit transport action.
    if !runtime.set_event_integration_mode("forwardAuth")
        || !runtime.set_transaction_profile(classic_profile()?)
    {
        return Err(error(
            ErrorCode::UnsupportedCapability,
            "forwardAuth profile setup failed",
        ));
    }
    Ok(runtime)
}

/// Drive HTTP, MRC1, MTP1 and expiry cooperatively on one Runtime owner. No
/// native future is detached, leaked or moved to an I/O/CPU worker. Socket waits
/// are async; native callbacks retain their existing non-preemptive budgets.
/// Both private listeners are checked before readiness. CPU worker processes,
/// reload and full retained-C/host parity remain separate required work.
///
/// # Errors
/// Endpoint/config/profile setup, private control failure or checked cleanup.
/// stop requests bounded draining; at grace, queued futures are dropped before
/// registry shutdown/engine release. This cannot interrupt a native callback.
pub async fn serve(
    runtime: &Runtime<NativeOps>,
    options: Options,
    stop: impl Future<Output = Result<(), Error>>,
    ready: impl FnOnce(),
) -> Result<Report, Error> {
    options.validate()?;
    if runtime.profile() != Some(&classic_profile()?) || runtime.integration_mode() != "forwardAuth"
    {
        return Err(error(
            ErrorCode::InvalidConfig,
            "controller requires the explicit classic forwardAuth route",
        ));
    }
    let config = runtime.configuration();
    let registry = CompanionRegistry::new();
    registry.configure(
        config.response_companion_pending_limit(),
        config.response_companion_total_limit(),
    )?;
    let mut companion = PrivateListener::bind(&options.companion_socket, 32).map_err(|_| {
        error(
            ErrorCode::InvalidConfig,
            "private companion listener setup failed",
        )
    })?;
    let mut provenance = options
        .provenance_socket
        .as_ref()
        .map(|path| Provenance::bind(&registry, path))
        .transpose()?;
    let mut listener = tcp::Listener::bind(
        options.listen,
        tcp::Options {
            maximum_connections: options.maximum_connections,
            timeout_ms: options.connection_timeout_ms,
        },
    )?;
    let transport = Config {
        expected_peer: (
            modsecurity_core::os::effective_uid(),
            modsecurity_core::os::effective_gid(),
        ),
        io_timeout_ms: match config.late_intervention_timeout_ms() {
            0 => 5000,
            value => u64::try_from(value).map_err(|_| {
                error(
                    ErrorCode::InvalidConfig,
                    "observer timeout exceeds its bound",
                )
            })?,
        },
        max_header_count: config.header_count_limit(),
        max_header_bytes: config.total_header_limit(),
    };
    let maximum_observers = config.response_companion_total_limit();
    let mut report = Report::default();
    {
        let service = Service::new(
            runtime,
            &registry,
            provenance
                .as_ref()
                .map(|binding| binding as &dyn TrustedBinding),
            None,
        )?;
        let mut http = Pool::new(options.maximum_connections);
        let mut observers = Pool::new(maximum_observers);
        let mut tick = interval(Duration::from_millis(1));
        tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
        tokio::pin!(stop);
        let mut stop_received = false;
        let mut draining: Option<Instant> = None;
        // Quota draining covers admitted reads, their fresh writes and the
        // configured original companion leases. One read budget alone could
        // expire just before its 408 reply. Individual I/O deadlines stay fixed;
        // signals retain the separately configured shorter grace below.
        let quota_grace_ms = options
            .connection_timeout_ms
            .saturating_mul(2)
            .saturating_add(config.response_companion_ttl_ms());
        ready();
        loop {
            let now = clock_now_ms();
            if now == 0 {
                return Err(error(ErrorCode::Io, "monotonic clock is unavailable"));
            }
            registry.expire(now)?;
            let binding_sessions = if let Some(binding) = provenance.as_ref() {
                binding.poll()?.occupied
            } else {
                0
            };
            if options.maximum_requests != 0
                && report.accepted >= options.maximum_requests
                && draining.is_none()
            {
                listener.stop_accepting();
                draining = Some(Instant::now() + Duration::from_millis(quota_grace_ms));
            }
            if let Some(deadline) = draining {
                if http.is_empty()
                    && observers.is_empty()
                    && registry.stats()?.occupied == 0
                    && binding_sessions == 0
                {
                    break;
                }
                if Instant::now() >= deadline {
                    report.forced_shutdown = true;
                    break;
                }
            }
            if draining.is_none() && http.len() < options.maximum_connections {
                if let Some(accepted) = listener.accept()? {
                    http.push(accepted.serve_async(&service, URI_HEADERS, TcpIo::adopt))?;
                    report.accepted += 1;
                }
            }
            if observers.len() < maximum_observers {
                if let Some(socket) = companion
                    .accept()
                    .map_err(|_| error(ErrorCode::Io, "private companion accept failed"))?
                {
                    let connection =
                        Connection::new_async(&registry, UnixIo::adopt(socket)?, transport)?;
                    observers.push(connection.serve_next_async())?;
                    report.observers += 1;
                }
            }
            tokio::select! {
                stopped=&mut stop,if !stop_received=>{
                    stopped?;
                    stop_received=true;
                    listener.stop_accepting();
                    let signal_deadline=Instant::now()+Duration::from_millis(options.connection_timeout_ms);
                    draining=Some(draining.map_or(signal_deadline,|deadline|deadline.min(signal_deadline)));
                },
                completed=http.next(),if !http.is_empty()=>{
                    match completed {Ok(_)=>report.completed+=1,Err(_)=>report.failed+=1}
                },
                completed=observers.next(),if !observers.is_empty()=>{
                    match completed {
                        Ok(connection)=>{report.observer_frames+=1;observers.push(connection.serve_next_async())?;},
                        Err(_)=>report.observer_errors+=1,
                    }
                },
                _=tick.tick()=>{},
            }
        }
        // The scopes drop pinned owner futures/native leases before mutable
        // listener teardown and before registry/runtime destruction below.
    }
    listener.stop_accepting();
    if listener.active_connections() != 0 {
        return Err(error(ErrorCode::Internal, "HTTP admission did not drain"));
    }
    if let Some(binding) = provenance.as_mut() {
        binding.stop()?;
    }
    companion
        .stop()
        .map_err(|_| error(ErrorCode::Io, "private companion cleanup failed"))?;
    registry.shutdown()?;
    Ok(report)
}
