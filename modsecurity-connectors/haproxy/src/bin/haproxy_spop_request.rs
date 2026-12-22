// SPDX-License-Identifier: Apache-2.0
//! Loopback service for the request-only HAProxy SPOE contract.

#![forbid(unsafe_code)]

use std::{
    env, io,
    net::{SocketAddr, TcpListener},
    sync::mpsc::{self, SyncSender},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const CONNECTION_LIMIT: usize = 16;
const RULE_DEADLINE: Duration = Duration::from_secs(1);

use modsecurity_connector_haproxy::spop::diagnostic::{
    serve_connection, DiagnosticDecision, DiagnosticRequest,
};
use modsecurity_connector_native_engine::LoadedEngine;
use modsecurity_core::{
    block_statuses,
    decision::{self, OwnedDecision},
    error::{Error, ErrorCode},
    headers::Header,
    modsecurity_engine::Transaction,
    phase::Phase,
    request::{Endpoint, Request},
    transaction_contract::{Contract, Mode, Profile, Transition, PHASE_MASK_P1, PHASE_MASK_P2},
};

fn main() {
    if let Err(error) = run() {
        eprintln!("haproxy_spop_request: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let address = env::var("HAPROXY_SPOP_REQUEST_LISTEN")?.parse::<SocketAddr>()?;
    let rules = env::var("HAPROXY_SPOP_REQUEST_RULES_FILE")?;
    if !address.ip().is_loopback() {
        return Err("the request-only SPOP service requires a loopback listener".into());
    }
    let jobs = start_owner(rules)?;
    let listener = TcpListener::bind(address)?;
    eprintln!(
        "haproxy_spop_request listening on {}",
        listener.local_addr()?
    );
    let mut connections: Vec<JoinHandle<()>> = Vec::new();
    for connection in listener.incoming() {
        let mut stream = connection?;
        for finished in connections.extract_if(.., |worker| worker.is_finished()) {
            let _ = finished.join();
        }
        if connections.len() >= CONNECTION_LIMIT {
            continue;
        }
        let jobs = jobs.clone();
        let worker = thread::Builder::new().name("haproxy-spop-session".into());
        match worker.spawn(move || {
            if let Err(error) = serve_connection(&mut stream, |request| inspect(&jobs, request)) {
                eprintln!("haproxy_spop_request: session closed ({error})");
            }
        }) {
            Ok(worker) => connections.push(worker),
            Err(error) => eprintln!("haproxy_spop_request: cannot start session ({error})"),
        }
    }
    Ok(())
}

struct Job {
    request: OwnedRequest,
    deadline: Instant,
    reply: SyncSender<io::Result<DiagnosticDecision>>,
}

fn start_owner(rules: String) -> io::Result<SyncSender<Job>> {
    let (send, receive) = mpsc::sync_channel::<Job>(CONNECTION_LIMIT);
    let (ready, wait) = mpsc::sync_channel(0);
    thread::Builder::new()
        .name("haproxy-modsecurity".into())
        .spawn(move || {
            let engine = match LoadedEngine::load("haproxy-spop-request (Rust)", &rules) {
                Ok(engine) => engine,
                Err(error) => {
                    let _ = ready.send(Err(io::Error::other(error)));
                    return;
                }
            };
            if ready.send(Ok(())).is_err() {
                return;
            }
            for job in receive {
                if Instant::now() >= job.deadline {
                    continue;
                }
                let result = evaluate(&engine, &job.request);
                if Instant::now() < job.deadline {
                    let _ = job.reply.send(result);
                }
            }
        })?;
    wait.recv().map_err(io::Error::other)??;
    Ok(send)
}

struct OwnedRequest {
    method: String,
    uri: String,
    http_version: String,
    headers: Vec<(String, Vec<u8>)>,
    client: SocketAddr,
    server: SocketAddr,
    request_id: Option<String>,
    host: Option<String>,
    body: Vec<u8>,
}

impl From<DiagnosticRequest<'_>> for OwnedRequest {
    fn from(request: DiagnosticRequest<'_>) -> Self {
        Self {
            method: request.method.to_owned(),
            uri: request.uri.to_owned(),
            http_version: request.http_version.to_owned(),
            headers: request
                .headers
                .into_iter()
                .map(|header| (header.name.to_owned(), header.value.to_vec()))
                .collect(),
            client: request.client,
            server: request.server,
            request_id: request.request_id.map(str::to_owned),
            host: request.host.map(str::to_owned),
            body: request.body.to_vec(),
        }
    }
}

fn inspect(
    jobs: &SyncSender<Job>,
    request: DiagnosticRequest<'_>,
) -> io::Result<DiagnosticDecision> {
    let (reply, wait) = mpsc::sync_channel(1);
    let deadline = Instant::now() + RULE_DEADLINE;
    jobs.try_send(Job {
        request: request.into(),
        reply,
        deadline,
    })
    .map_err(|_| io::Error::other("SPOP rule queue unavailable"))?;
    let result = wait
        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .map_err(io::Error::other)?;
    if Instant::now() >= deadline {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "SPOP rule deadline",
        ));
    }
    result
}

fn evaluate(engine: &LoadedEngine, input: &OwnedRequest) -> io::Result<DiagnosticDecision> {
    let client = input.client.ip().to_string();
    let server = input.server.ip().to_string();
    let headers: Vec<_> = input
        .headers
        .iter()
        .map(|(name, value)| Header {
            name: name.as_bytes(),
            value: Some(value),
        })
        .collect();
    let view = Request {
        method: Some(&input.method),
        uri: Some(input.uri.as_bytes()),
        http_version: Some(input.http_version.as_bytes()),
        hostname: input.host.as_deref().map(str::as_bytes),
        client: Endpoint {
            address: Some(&client),
            port: input.client.port().into(),
        },
        server: Endpoint {
            address: Some(&server),
            port: input.server.port().into(),
        },
        headers: &headers,
        body: Default::default(),
    };
    let profile = Profile {
        profile_id: 1,
        profile_name: Some("haproxy-spop-request"),
        connector_id: Some("haproxy"),
        host_adapter_id: Some("spoa"),
        direct_phase_mask: PHASE_MASK_P1 | PHASE_MASK_P2,
        ..Profile::default()
    };
    let mut contract = Contract::default();
    let id = input.request_id.as_deref();
    if contract.init(Some(&profile), id, None, None, Mode::Safe, 0) != Transition::Ok {
        return Err(io::Error::other("invalid SPOP transaction id"));
    }
    let mut transaction = Transaction::default();
    let mut error = Error::new(ErrorCode::None);
    let mut decision = OwnedDecision::new();
    checked(
        transaction.init(Some(engine.engine()), id, Some(&mut error)),
        &error,
    )?;
    transaction.bind_contract(Some(contract));
    checked(
        transaction.process_connection(Some(&view), Some(&mut decision), Some(&mut error)),
        &error,
    )?;
    if !decision::is_disruptive(Some(&decision.view())) {
        checked(
            transaction.process_request_headers(Some(&view), Some(&mut decision), Some(&mut error)),
            &error,
        )?;
    }
    if !decision::is_disruptive(Some(&decision.view())) {
        checked(
            transaction.append_request_body(&input.body, Some(&mut error)),
            &error,
        )?;
        checked(
            transaction.finish_request_body(Some(&mut decision), Some(&mut error)),
            &error,
        )?;
    }
    let result = decision.view();
    if !decision::is_disruptive(Some(&result)) {
        if transaction.contract_mut().finish_request_authorization(0) != Transition::Ok {
            return Err(io::Error::other(
                "SPOP request authorization did not complete",
            ));
        }
        return Ok(DiagnosticDecision::Allow);
    }
    if let Err(error) = checked(transaction.process_logging(Some(&mut error)), &error) {
        eprintln!("haproxy_spop_request: {error}");
    }
    let phase = if result.phase == Phase::RequestBody {
        2
    } else {
        1
    };
    let rule_id = result
        .rule_id
        .and_then(|id| id.parse().ok())
        .unwrap_or_default();
    Ok(DiagnosticDecision::Deny {
        status: if result.redirect_url.is_some() {
            403
        } else {
            block_statuses::normalize(result.http_status) as u16
        },
        phase,
        rule_id,
    })
}

fn checked(success: bool, error: &Error) -> io::Result<()> {
    if success {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "SPOP ModSecurity phase failed ({:?})",
            error.code
        )))
    }
}
