// SPDX-License-Identifier: Apache-2.0
//! Traffic-owning request spool/replay and observed response delivery.

use super::{
    http_io::{self, Body, Failure, Reader},
    runtime::{Backend, Session},
    spool::{Budget, RequestSpool},
    wire::{self, Framing, Limits, IO_CHUNK},
};
use modsecurity_connector_native_engine::NativeOps;
use modsecurity_core::{
    decision::{self, OwnedDecision},
    decision_action::{self, DecisionAction},
    error::Error,
    headers::Header,
    options::Phase4Mode,
    request::{Endpoint, Request},
    response::Response,
    runtime::connector_runtime::{HostAction, RuntimeTransaction, TransactionSnapshot},
    transaction_contract::ErrorClass,
};
use std::{cell::Cell, net::SocketAddr, rc::Rc};
use tokio::{net::TcpStream, time::Instant};
use zeroize::{Zeroize, Zeroizing};

const OUTPUT_HEAD_LIMIT: usize = modsecurity_core::limits::MAX_TOTAL_HEADER_BYTES
    + modsecurity_core::transaction_contract::URI_SIZE
    + 2048;

pub(super) struct Outcome {
    pub(super) snapshot: Option<TransactionSnapshot>,
    pub(super) message_complete: bool,
    pub(super) visible_status: u16,
}

struct Fault {
    cause: Failure,
    status: u16,
}
impl Fault {
    fn io(cause: Failure, protocol_status: u16) -> Self {
        Self {
            cause,
            status: match cause {
                Failure::Timeout => 504,
                Failure::Resource => 503,
                Failure::Protocol => protocol_status,
                _ => 502,
            },
        }
    }
    fn resource() -> Self {
        Self {
            cause: Failure::Resource,
            status: 503,
        }
    }
    fn file(error: std::io::Error, otherwise: Failure) -> Self {
        Self::io(
            if error.kind() == std::io::ErrorKind::TimedOut {
                Failure::Timeout
            } else {
                otherwise
            },
            502,
        )
    }
}

#[derive(Clone, Copy)]
enum Output {
    Interim,
    Headers,
    Body,
    Decision,
    Terminal,
}

struct Exchange<'r, 'c> {
    client: &'c mut TcpStream,
    backend: &'r Backend,
    session: Option<Session<'r>>,
    spool: RequestSpool,
    limits: Limits,
    upstream: SocketAddr,
    deadline: Instant,
    stopping: &'c Cell<bool>,
    stream_started: bool,
    body_started: bool,
    stopped: Option<bool>,
    host_action_attempted: bool,
    request_phase: bool,
    message_complete: bool,
    visible_status: u16,
}

pub(super) async fn exchange(
    client: &mut TcpStream,
    backend: &Backend,
    budget: &Rc<Budget>,
    upstream: SocketAddr,
    limits: Limits,
    deadline: Instant,
    stopping: &Cell<bool>,
) -> Result<Outcome, ()> {
    let mut state = Exchange {
        client,
        backend,
        session: None,
        spool: budget.request(),
        upstream,
        limits,
        deadline,
        stopping,
        stream_started: false,
        body_started: false,
        stopped: None,
        host_action_attempted: false,
        request_phase: true,
        message_complete: false,
        visible_status: 0,
    };
    if let Err(fault) = state.execute().await {
        state.error(fault).await;
    }
    let snapshot = match state.session.take() {
        Some(mut session) => session.finish().map_err(|error| {
            let _ = state.backend.error_status(&error);
        })?,
        None => None,
    };
    Ok(Outcome {
        snapshot,
        message_complete: state.message_complete,
        visible_status: state.visible_status,
    })
}

impl<'r> Exchange<'r, '_> {
    fn tx(&mut self) -> &mut RuntimeTransaction<'r, NativeOps> {
        self.session
            .as_mut()
            .expect("exchange has an active Runtime session")
            .transaction()
    }
    fn native(&self, result: Result<(), Error>) -> Result<(), Fault> {
        result.map_err(|error| Fault {
            cause: Failure::Connector,
            status: self.backend.error_status(&error),
        })
    }

    async fn execute(&mut self) -> Result<(), Fault> {
        let mut reader = Reader::new();
        let bytes = reader
            .head(
                self.client,
                self.limits,
                self.deadline,
                None,
                Failure::Client,
            )
            .await
            .map_err(|cause| Fault { cause, status: 400 })?;
        let head =
            wire::request(&bytes, self.limits).map_err(|_| Fault::io(Failure::Protocol, 400))?;
        if wire::has(&head.headers, b"expect") {
            return Err(Fault {
                cause: Failure::Protocol,
                status: 417,
            });
        }
        let peer = self
            .client
            .peer_addr()
            .map_err(|_| Fault::io(Failure::Connector, 400))?;
        let local = self
            .client
            .local_addr()
            .map_err(|_| Fault::io(Failure::Connector, 400))?;
        let client_ip = peer.ip().to_string();
        let server_ip = local.ip().to_string();
        let request = Request {
            method: Some(head.method),
            uri: Some(head.target),
            http_version: Some(b"HTTP/1.1"),
            hostname: Some(head.hostname),
            client: Endpoint {
                address: Some(&client_ip),
                port: peer.port().into(),
            },
            server: Endpoint {
                address: Some(&server_ip),
                port: local.port().into(),
            },
            headers: &head.headers,
            body: Default::default(),
        };
        let mut decision = OwnedDecision::new();
        http_io::check_deadline(self.deadline).map_err(|cause| Fault::io(cause, 400))?;
        let backend = self.backend;
        self.session = Some(
            backend
                .begin(&request, &mut decision, self.deadline)
                .map_err(|error| Fault {
                    cause: Failure::Connector,
                    status: backend.error_status(&error),
                })?,
        );
        if decision::is_disruptive(Some(&decision.view())) {
            return self.decision(&decision).await;
        }

        if let Framing::Length(length) = head.framing {
            self.spool
                .reserve(length, self.deadline)
                .map_err(|error| Fault::file(error, Failure::Resource))?;
        }
        let mut body = Body::new(head.framing);
        let mut chunk = Zeroizing::new([0; IO_CHUNK]);
        loop {
            let count = body
                .next(
                    &mut reader,
                    self.client,
                    &mut chunk,
                    self.deadline,
                    None,
                    Failure::Client,
                )
                .await
                .map_err(|cause| Fault::io(cause, 400))?;
            if count == 0 {
                break;
            }
            let needed = self
                .spool
                .len()
                .checked_add(count)
                .ok_or_else(Fault::resource)?;
            self.spool
                .reserve(needed, self.deadline)
                .map_err(|error| Fault::file(error, Failure::Resource))?;
            let appended = self.tx().append_request_body_chunk(&chunk[..count]);
            self.native(appended)?;
            self.spool
                .write_chunk(&chunk[..count], self.deadline)
                .map_err(|error| Fault::file(error, Failure::Resource))?;
            chunk.zeroize();
        }
        http_io::check_deadline(self.deadline).map_err(|cause| Fault::io(cause, 400))?;
        let finished = self.tx().finish_request_body(&mut decision);
        self.native(finished)?;
        if decision::is_disruptive(Some(&decision.view())) {
            return self.decision(&decision).await;
        }
        self.request_phase = false;

        let mut upstream = http_io::connect(self.upstream, self.client, self.deadline)
            .await
            .map_err(|cause| Fault::io(cause, 502))?;
        let outgoing = request_head(&head, self.spool.len())?;
        let mut written = 0;
        http_io::write(
            &mut upstream,
            &outgoing,
            self.deadline,
            Some(self.client),
            Failure::Upstream,
            &mut written,
        )
        .await
        .map_err(|cause| Fault::io(cause, 502))?;
        self.spool
            .rewind(self.deadline)
            .map_err(|error| Fault::file(error, Failure::Connector))?;
        loop {
            let count = self
                .spool
                .read_chunk(&mut chunk[..], self.deadline)
                .map_err(|error| Fault::file(error, Failure::Connector))?;
            if count == 0 {
                break;
            }
            http_io::write(
                &mut upstream,
                &chunk[..count],
                self.deadline,
                Some(self.client),
                Failure::Upstream,
                &mut written,
            )
            .await
            .map_err(|cause| Fault::io(cause, 502))?;
            chunk.zeroize();
        }
        let mut response_reader = Reader::new();
        let response_bytes = loop {
            let bytes = response_reader
                .head(
                    &mut upstream,
                    self.limits,
                    self.deadline,
                    Some(self.client),
                    Failure::Upstream,
                )
                .await
                .map_err(|cause| Fault::io(cause, 502))?;
            let response = wire::response(&bytes, self.limits, head.method == "HEAD")
                .map_err(|_| Fault::io(Failure::Protocol, 502))?;
            if response.status >= 200 {
                break bytes;
            }
            let encoded = response_head(&response, true)?;
            self.write(&encoded, Output::Interim).await?;
        };
        let head = wire::response(&response_bytes, self.limits, head.method == "HEAD")
            .map_err(|_| Fault::io(Failure::Protocol, 502))?;
        let response = Response {
            status: head.status.into(),
            http_version: Some(b"HTTP/1.1"),
            headers: &head.headers,
            body: Default::default(),
        };
        http_io::check_deadline(self.deadline).map_err(|cause| Fault::io(cause, 502))?;
        let processed = self.tx().process_response_headers(&response, &mut decision);
        self.native(processed)?;
        if decision::is_disruptive(Some(&decision.view())) {
            return self.decision(&decision).await;
        }
        self.visible_status = head.status;
        self.write(&response_head(&head, false)?, Output::Headers)
            .await?;
        let mut body = Body::new(head.framing);
        loop {
            let count = body
                .next(
                    &mut response_reader,
                    &mut upstream,
                    &mut chunk,
                    self.deadline,
                    Some(self.client),
                    Failure::Upstream,
                )
                .await
                .map_err(|cause| Fault::io(cause, 502))?;
            if count == 0 {
                break;
            }
            http_io::check_deadline(self.deadline).map_err(|cause| Fault::io(cause, 502))?;
            let appended = self.tx().append_response_body_chunk(&chunk[..count]);
            self.native(appended)?;
            if head.chunked_header {
                let mut encoded = Zeroizing::new(format!("{count:x}\r\n").into_bytes());
                encoded.extend_from_slice(&chunk[..count]);
                encoded.extend_from_slice(b"\r\n");
                self.write(&encoded, Output::Body).await?;
            } else {
                self.write(&chunk[..count], Output::Body).await?;
            }
            chunk.zeroize();
        }
        http_io::check_deadline(self.deadline).map_err(|cause| Fault::io(cause, 502))?;
        let finished = self.tx().finish_response_body(&mut decision);
        self.native(finished)?;
        if decision::is_disruptive(Some(&decision.view())) {
            let view = decision.view();
            if decision::is_body_limit(Some(&view)) {
                return Err(Fault {
                    cause: Failure::Connector,
                    status: decision::http_status(Some(&view)).try_into().unwrap_or(502),
                });
            }
            if self.tx().snapshot().contract.error_class != ErrorClass::None {
                return Err(Fault::io(Failure::Connector, 502));
            }
            match self.backend.configuration().phase4_mode() {
                Phase4Mode::Unset => return Err(Fault::io(Failure::Connector, 502)),
                Phase4Mode::Strict => {
                    if !self.stop_owned() {
                        return Err(Fault::io(Failure::Connector, 502));
                    }
                    self.host_action_attempted = true;
                    let recorded = self.tx().record_host_action(
                        &view,
                        HostAction {
                            actual_action: DecisionAction::AbortConnection,
                            visible_http_status: 0,
                            transport_result: "connection_aborted",
                            connection_aborted: true,
                        },
                    );
                    return self.native(recorded);
                }
                Phase4Mode::Safe => {
                    self.host_action_attempted = true;
                    let visible = self.visible_status.into();
                    let started = self.body_started;
                    let recorded = self
                        .tx()
                        .record_safe_response_continuation(&view, visible, started);
                    self.native(recorded)?;
                }
                Phase4Mode::Off => {
                    self.host_action_attempted = true;
                    let visible = self.visible_status.into();
                    let recorded = self.tx().record_host_action(
                        &view,
                        HostAction {
                            actual_action: DecisionAction::LogOnly,
                            visible_http_status: visible,
                            transport_result: "log_only",
                            connection_aborted: false,
                        },
                    );
                    self.native(recorded)?;
                }
            }
        }
        if head.chunked_header && !head.no_body {
            self.write(b"0\r\n\r\n", Output::Terminal).await?;
        }
        self.message_complete = true;
        Ok(())
    }

    async fn write(&mut self, data: &[u8], output: Output) -> Result<(), Fault> {
        let mut written = 0;
        let delivered = http_io::write(
            self.client,
            data,
            self.deadline,
            None,
            Failure::Client,
            &mut written,
        )
        .await;
        if written > 0 {
            if !matches!(output, Output::Interim) || delivered.is_err() {
                self.stream_started = true;
            }
            let commitment = match output {
                Output::Headers => self.tx().set_response_commit_state(true, false),
                Output::Body => {
                    self.body_started = true;
                    self.tx().set_response_commit_state(true, true)
                }
                _ => Ok(()),
            };
            if delivered.is_ok() {
                self.native(commitment)?;
            }
        }
        delivered.map_err(|cause| Fault::io(cause, 502))
    }

    async fn decision(&mut self, decision: &OwnedDecision) -> Result<(), Fault> {
        let view = decision.view();
        let action = decision_action::from_decision(Some(&view));
        let stopped = matches!(
            action,
            DecisionAction::Drop | DecisionAction::AbortConnection
        );
        let status = if stopped {
            0
        } else {
            decision::http_status(Some(&view)).try_into().unwrap_or(502)
        };
        if stopped {
            if !self.stop_owned() {
                return Err(Fault::io(Failure::Connector, 502));
            }
        } else {
            let mut encoded = Zeroizing::new(
                format!(
                    "HTTP/1.1 {status} {}\r\n",
                    if action == DecisionAction::Redirect {
                        "Redirect"
                    } else {
                        "Decision"
                    }
                )
                .into_bytes(),
            );
            if action == DecisionAction::Redirect {
                let target = view
                    .redirect_url
                    .filter(|target| {
                        !target.is_empty()
                            && target.len() <= 700
                            && !target
                                .chars()
                                .any(|byte| byte.is_control() || byte.is_whitespace())
                    })
                    .ok_or_else(|| Fault::io(Failure::Connector, 502))?;
                bounded(&mut encoded, b"Location: ")?;
                bounded(&mut encoded, target.as_bytes())?;
                bounded(&mut encoded, b"\r\n")?;
            }
            bounded(
                &mut encoded,
                b"Connection: close\r\nContent-Length: 0\r\n\r\n",
            )?;
            self.write(&encoded, Output::Decision).await?;
            self.visible_status = status;
            self.message_complete = true;
        }
        self.host_action_attempted = true;
        let recorded = self.tx().record_host_action(
            &view,
            HostAction {
                actual_action: action,
                visible_http_status: status.into(),
                transport_result: if stopped {
                    "connection_aborted"
                } else {
                    "http_status"
                },
                connection_aborted: stopped,
            },
        );
        self.native(recorded)
    }

    fn fail(&mut self, cause: Failure) {
        if let Some(session) = self.session.as_mut() {
            match cause {
                Failure::Client => session.cancel(false),
                Failure::Upstream => session.cancel(true),
                Failure::Timeout => session.timeout(),
                Failure::Protocol => session.fail(ErrorClass::Protocol),
                Failure::Resource | Failure::Connector => session.fail(ErrorClass::Connector),
            }
        }
    }

    async fn error(&mut self, fault: Fault) {
        self.fail(fault.cause);
        let mut response_written = false;
        if !self.stream_started {
            let encoded = format!(
                "HTTP/1.1 {} Error\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
                fault.status
            );
            response_written = self
                .write(encoded.as_bytes(), Output::Decision)
                .await
                .is_ok();
            if response_written {
                self.visible_status = fault.status;
                self.message_complete = true;
            }
        }
        let stopped = if response_written {
            false
        } else {
            self.stop_owned()
        };
        if !self.host_action_attempted && (response_written || stopped) {
            if let Some(session) = self.session.as_mut() {
                self.host_action_attempted = true;
                let _ = session.transaction().record_failure_host_action(
                    if response_written {
                        fault.status.into()
                    } else {
                        0
                    },
                    stopped,
                );
            }
        }
        if self.request_phase {
            if let Some(session) = self.session.as_mut() {
                let snapshot = session.transaction().snapshot();
                if !snapshot.request_body.finished && !snapshot.response_headers_processed {
                    let _ = session.transaction().finish_host_rejected_request_body();
                }
            }
        }
    }

    fn stop_owned(&mut self) -> bool {
        *self
            .stopped
            .get_or_insert_with(|| http_io::stop(self.client))
    }
}

impl Drop for Exchange<'_, '_> {
    fn drop(&mut self) {
        if self.session.is_some() {
            let cause = if !self.stopping.get() && Instant::now() >= self.deadline {
                Failure::Timeout
            } else {
                Failure::Connector
            };
            self.fail(cause);
            let stopped = self.stop_owned();
            if !self.host_action_attempted && stopped {
                let _ = self.tx().record_failure_host_action(0, true);
            }
            if let Some(mut session) = self.session.take() {
                let _ = session.finish();
            }
        } else {
            self.stop_owned();
        }
    }
}

fn bounded(output: &mut Vec<u8>, data: &[u8]) -> Result<(), Fault> {
    if data.len() > OUTPUT_HEAD_LIMIT.saturating_sub(output.len()) {
        return Err(Fault::resource());
    }
    output.extend_from_slice(data);
    Ok(())
}

fn header(output: &mut Vec<u8>, field: &Header<'_>) -> Result<(), Fault> {
    bounded(output, field.name)?;
    bounded(output, b": ")?;
    bounded(output, field.value.unwrap_or_default())?;
    bounded(output, b"\r\n")
}

fn request_head(head: &wire::RequestHead<'_>, length: usize) -> Result<Zeroizing<Vec<u8>>, Fault> {
    let mut output = Zeroizing::new(Vec::new());
    bounded(&mut output, head.method.as_bytes())?;
    bounded(&mut output, b" ")?;
    bounded(&mut output, head.target)?;
    bounded(&mut output, b" HTTP/1.1\r\n")?;
    for field in &head.headers {
        if [
            b"connection".as_slice(),
            b"keep-alive",
            b"transfer-encoding",
            b"proxy-authenticate",
            b"proxy-authorization",
        ]
        .iter()
        .any(|name| field.name.eq_ignore_ascii_case(name))
        {
            continue;
        }
        header(&mut output, field)?;
    }
    if head.framing == Framing::Chunked {
        bounded(
            &mut output,
            format!("Content-Length: {length}\r\n").as_bytes(),
        )?;
    }
    bounded(&mut output, b"Connection: close\r\n\r\n")?;
    Ok(output)
}

fn response_head(
    head: &wire::ResponseHead<'_>,
    interim: bool,
) -> Result<Zeroizing<Vec<u8>>, Fault> {
    let mut output = Zeroizing::new(
        format!(
            "HTTP/1.1 {} {}\r\n",
            head.status,
            if interim { "Informational" } else { "Proxied" }
        )
        .into_bytes(),
    );
    for field in &head.headers {
        if [
            b"connection".as_slice(),
            b"keep-alive",
            b"transfer-encoding",
            b"proxy-authenticate",
            b"proxy-authorization",
        ]
        .iter()
        .any(|name| field.name.eq_ignore_ascii_case(name))
            || ((interim || head.status == 204)
                && field.name.eq_ignore_ascii_case(b"content-length"))
        {
            continue;
        }
        header(&mut output, field)?;
    }
    if !interim {
        if head.chunked_header {
            bounded(&mut output, b"Transfer-Encoding: chunked\r\n")?;
        }
        bounded(&mut output, b"Connection: close\r\n")?;
    }
    bounded(&mut output, b"\r\n")?;
    Ok(output)
}
