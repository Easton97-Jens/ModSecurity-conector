// SPDX-License-Identifier: Apache-2.0
//! Complete sample -> shared P1/P2 -> original pending context -> actual ACK.

use super::{error, Backend, CompanionRegistry, Error, ErrorClass, ErrorCode, NativeOps};
use crate::spop::{
    diagnostic::{self, DiagnosticRequest},
    encode, Frame, FIN, MAX_FRAME_LEN, MIN_FRAME_LEN,
};
use modsecurity_core::{
    decision::{self, Decision, DecisionKind, OwnedDecision},
    headers::Header,
    phase::Phase,
    request::{Endpoint, Request},
    runtime::connector_runtime::{error_http_status, ResponseHandle, RuntimeTransaction},
};
use std::{io::ErrorKind, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
    time::{timeout_at, Instant},
};
use zeroize::Zeroizing;

#[cfg(test)]
mod tests;

fn protocol() -> Error {
    error(ErrorCode::Protocol, "invalid SPOP session or sample")
}
fn io_error(err: std::io::Error) -> Error {
    error(
        if err.kind() == ErrorKind::TimedOut {
            ErrorCode::Timeout
        } else {
            ErrorCode::Io
        },
        "SPOP transport failed",
    )
}
fn end(budget: u64) -> Instant {
    Instant::now() + Duration::from_millis(budget)
}
fn check_deadline(deadline: Instant) -> Result<(), Error> {
    if Instant::now() >= deadline {
        Err(error(ErrorCode::Timeout, "SPOP operation deadline"))
    } else {
        Ok(())
    }
}
async fn receive(
    stream: &mut TcpStream,
    limit: usize,
    budget: u64,
) -> Result<Option<Zeroizing<Vec<u8>>>, Error> {
    let deadline = end(budget);
    let mut prefix = [0; 4];
    let mut offset = 0;
    while offset < prefix.len() {
        let count = timeout_at(deadline, stream.read(&mut prefix[offset..]))
            .await
            .map_err(|_| error(ErrorCode::Timeout, "SPOP read deadline"))?
            .map_err(io_error)?;
        if count == 0 {
            return if offset == 0 {
                Ok(None)
            } else {
                Err(protocol())
            };
        }
        offset += count;
    }
    let len = u32::from_be_bytes(prefix) as usize;
    if !(MIN_FRAME_LEN..=limit).contains(&len) {
        return Err(protocol());
    }
    let mut wire = Zeroizing::new(vec![0; 4 + len]);
    wire[..4].copy_from_slice(&prefix);
    timeout_at(deadline, stream.read_exact(&mut wire[4..]))
        .await
        .map_err(|_| error(ErrorCode::Timeout, "SPOP frame deadline"))?
        .map_err(io_error)?;
    check_deadline(deadline)?;
    Ok(Some(wire))
}
async fn send<W: AsyncWrite + Unpin>(
    stream: &mut W,
    frame: Frame<'_>,
    limit: usize,
    deadline: Instant,
) -> Result<(), Error> {
    let wire = Zeroizing::new(encode(&frame).map_err(|_| protocol())?);
    if wire.len() - 4 > limit {
        return Err(protocol());
    }
    timeout_at(deadline, stream.write_all(&wire))
        .await
        .map_err(|_| error(ErrorCode::Timeout, "SPOP ACK deadline"))?
        .map_err(io_error)?;
    check_deadline(deadline)
}
fn frame(kind: u8, payload: &[u8]) -> Frame<'_> {
    Frame {
        kind,
        flags: FIN,
        stream_id: 0,
        frame_id: 0,
        payload,
    }
}

pub(super) async fn serve<'r>(
    backend: &'r Backend,
    registry: &CompanionRegistry<'r, NativeOps>,
    mut stream: TcpStream,
    budget: u64,
) -> Result<(), Error> {
    let Some(wire) = receive(&mut stream, MAX_FRAME_LEN, budget).await? else {
        return Ok(());
    };
    let hello = diagnostic::parse_frame(&wire).map_err(|_| protocol())?;
    if (hello.kind, hello.flags, hello.stream_id, hello.frame_id) != (1, FIN, 0, 0) {
        return Err(protocol());
    }
    let (limit, healthcheck) = diagnostic::parse_hello(hello.payload).map_err(|_| protocol())?;
    let mut payload = Zeroizing::new(Vec::new());
    diagnostic::push_key(&mut payload, b"version");
    diagnostic::push_typed_string(&mut payload, b"2.0");
    diagnostic::push_key(&mut payload, b"max-frame-size");
    diagnostic::push_typed_uint(&mut payload, limit as u32);
    diagnostic::push_key(&mut payload, b"capabilities");
    diagnostic::push_typed_string(&mut payload, b"");
    send(&mut stream, frame(101, &payload), limit, end(budget)).await?;
    drop(payload);
    drop(wire);
    if healthcheck {
        return Ok(());
    }
    while let Some(wire) = receive(&mut stream, limit, budget).await? {
        let incoming = diagnostic::parse_frame(&wire).map_err(|_| protocol())?;
        match (
            incoming.kind,
            incoming.flags,
            incoming.stream_id,
            incoming.frame_id,
        ) {
            (2, FIN, 0, 0) => {
                let mut payload = Zeroizing::new(Vec::new());
                diagnostic::push_key(&mut payload, b"status-code");
                diagnostic::push_typed_uint(&mut payload, 0);
                diagnostic::push_key(&mut payload, b"message");
                diagnostic::push_typed_string(&mut payload, b"");
                return send(&mut stream, frame(102, &payload), limit, end(budget)).await;
            }
            (3, FIN, stream_id, frame_id) if stream_id != 0 && frame_id != 0 => {
                let deadline = end(budget);
                let sample = diagnostic::parse_production_sample(incoming.payload);
                let prepared = match sample {
                    Ok(sample) => prepare(backend, registry, sample, deadline)?,
                    Err(_) => Prepared::admission(backend, registry),
                };
                deliver(&mut stream, prepared, stream_id, frame_id, limit, deadline).await?;
            }
            _ => return Err(protocol()),
        }
    }
    Ok(())
}

async fn deliver<W: AsyncWrite + Unpin>(
    stream: &mut W,
    mut prepared: Prepared<'_, '_>,
    stream_id: u64,
    frame_id: u64,
    limit: usize,
    deadline: Instant,
) -> Result<(), Error> {
    let reply = Frame {
        kind: 103,
        flags: FIN,
        stream_id,
        frame_id,
        payload: &prepared.payload,
    };
    if let Err(err) = send(stream, reply, limit, deadline).await {
        prepared.failure = if err.code == ErrorCode::Timeout {
            ErrorClass::EngineTimeout
        } else if err.code == ErrorCode::Protocol {
            ErrorClass::Protocol
        } else {
            ErrorClass::Connector
        };
        return Err(err);
    }
    prepared.delivered()
}

struct Prepared<'s, 'r> {
    registry: &'s CompanionRegistry<'r, NativeOps>,
    transaction: Option<RuntimeTransaction<'r, NativeOps>>,
    handle: Option<ResponseHandle>,
    payload: Zeroizing<Vec<u8>>,
    failure: ErrorClass,
    delivered: bool,
}
impl<'s, 'r> Prepared<'s, 'r> {
    fn empty(registry: &'s CompanionRegistry<'r, NativeOps>) -> Self {
        Self {
            registry,
            transaction: None,
            handle: None,
            payload: Zeroizing::new(Vec::new()),
            failure: ErrorClass::Connector,
            delivered: false,
        }
    }
    fn admission(backend: &Backend, registry: &'s CompanionRegistry<'r, NativeOps>) -> Self {
        let mut prepared = Self::empty(registry);
        let status = error_http_status(Some(backend.runtime.configuration()), ErrorCode::Protocol);
        prepared.payload = ack(
            &Decision::error(status, None),
            None,
            b"incomplete or invalid SPOP sample",
        );
        prepared
    }
    fn delivered(mut self) -> Result<(), Error> {
        // A whole ACK write transfers only SPOP ownership. HAProxy must report
        // physical HTTP decisions through the trusted MRC1 OUTCOME boundary.
        self.delivered = true;
        self.handle.take();
        if let Some(mut tx) = self.transaction.take() {
            tx.finish()?;
        }
        Ok(())
    }
}
impl Drop for Prepared<'_, '_> {
    fn drop(&mut self) {
        if self.delivered {
            return;
        }
        if let Some(handle) = self.handle.take() {
            // A live observer cannot be stolen even if the complete capability
            // reached it while the ACK writer was still awaiting completion.
            let _ = self
                .registry
                .revoke_handle_with_error(&handle, self.failure);
        }
        if let Some(mut tx) = self.transaction.take() {
            let _ = tx.fail(self.failure);
        }
    }
}

fn prepare<'s, 'r>(
    backend: &'r Backend,
    registry: &'s CompanionRegistry<'r, NativeOps>,
    sample: DiagnosticRequest<'_>,
    deadline: Instant,
) -> Result<Prepared<'s, 'r>, Error> {
    check_deadline(deadline)?;
    let client = Zeroizing::new(sample.client.ip().to_string());
    let server = Zeroizing::new(sample.server.ip().to_string());
    let headers: Vec<_> = sample
        .headers
        .iter()
        .map(|header| Header {
            name: header.name.as_bytes(),
            value: Some(header.value),
        })
        .collect();
    let request = Request {
        method: Some(sample.method),
        uri: Some(sample.uri.as_bytes()),
        http_version: Some(sample.http_version.as_bytes()),
        hostname: sample.host.map(str::as_bytes),
        client: Endpoint {
            address: Some(&client),
            port: sample.client.port().into(),
        },
        server: Endpoint {
            address: Some(&server),
            port: sample.server.port().into(),
        },
        headers: &headers,
        body: Default::default(),
    };
    let mut decision = OwnedDecision::new();
    let mut prepared = Prepared::empty(registry);
    let started = if let Some(run_id) = backend.run_id.as_ref() {
        backend
            .runtime
            .transaction_begin_request_stream_with_trusted_run_id(
                &request,
                sample.request_id,
                run_id,
                &mut decision,
            )
    } else {
        backend
            .runtime
            .transaction_begin_request_stream(&request, sample.request_id, &mut decision)
    };
    let operation = started.and_then(|tx| {
        prepared.transaction = Some(tx);
        let tx = prepared
            .transaction
            .as_mut()
            .expect("owned native transaction");
        if Some(tx.transaction_id()) != sample.request_id {
            return Err(protocol());
        }
        check_deadline(deadline)?;
        if !decision::is_disruptive(Some(&decision.view())) {
            tx.append_request_body_chunk(sample.body)?;
            tx.finish_request_body(&mut decision)?;
        }
        check_deadline(deadline)?;
        if !decision::is_disruptive(Some(&decision.view())) {
            prepared.handle = Some(registry.handoff(
                prepared.transaction.take().expect("owned P2 transaction"),
                backend.runtime.configuration().response_companion_ttl_ms(),
            )?);
        }
        Ok(())
    });
    let text = if let Err(err) = operation {
        prepared.failure = match err.code {
            ErrorCode::Timeout => ErrorClass::EngineTimeout,
            ErrorCode::RuntimeUnavailable => ErrorClass::EngineUnavailable,
            ErrorCode::Protocol => ErrorClass::Protocol,
            ErrorCode::ModsecurityFailure => ErrorClass::InvalidEngineResponse,
            _ => ErrorClass::Connector,
        };
        if let Some(tx) = prepared.transaction.as_mut() {
            let _ = tx.fail(prepared.failure);
        }
        decision = OwnedDecision::from(Decision::error(
            error_http_status(Some(backend.runtime.configuration()), err.code),
            None,
        ));
        b"native request processing failed".as_slice()
    } else {
        b"".as_slice()
    };
    prepared.payload = ack(&decision.view(), prepared.handle.as_ref(), text);
    Ok(prepared)
}

fn ack(
    decision: &Decision<'_>,
    handle: Option<&ResponseHandle>,
    error_text: &[u8],
) -> Zeroizing<Vec<u8>> {
    let blocked = decision::is_disruptive(Some(decision));
    let action: &[u8] = if !blocked {
        b"pass"
    } else {
        match decision.kind {
            DecisionKind::Redirect => b"redirect",
            DecisionKind::Drop => b"drop",
            DecisionKind::ConnectionAbort => b"abort",
            DecisionKind::Deny => b"deny",
            _ => b"error",
        }
    };
    let mut out = Zeroizing::new(Vec::new());
    diagnostic::push_set_txn(&mut out, b"blocked");
    out.push(if blocked { 0x11 } else { 1 });
    diagnostic::push_set_txn(&mut out, b"action");
    diagnostic::push_typed_string(&mut out, action);
    let phase = match decision.phase {
        Phase::RequestHeaders => 1,
        Phase::RequestBody => 2,
        Phase::ResponseHeaders => 3,
        Phase::ResponseBody => 4,
        _ => 0,
    };
    for (name, value) in [
        (
            b"status".as_slice(),
            u32::try_from(decision.http_status).unwrap_or_default(),
        ),
        (b"phase", phase),
        (
            b"rule_id",
            decision
                .rule_id
                .and_then(|id| id.parse().ok())
                .unwrap_or_default(),
        ),
    ] {
        diagnostic::push_set_txn(&mut out, name);
        diagnostic::push_typed_uint(&mut out, value);
    }
    for (name, value) in [
        (
            b"redirect_url".as_slice(),
            decision.redirect_url.unwrap_or_default().as_bytes(),
        ),
        (b"error", error_text),
    ] {
        diagnostic::push_set_txn(&mut out, name);
        diagnostic::push_typed_string(&mut out, value);
    }
    if let Some(handle) = handle {
        diagnostic::push_set_txn(&mut out, b"response_handle");
        diagnostic::push_typed_string(&mut out, handle.as_str().as_bytes());
    }
    out
}
