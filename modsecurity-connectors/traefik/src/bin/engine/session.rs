// SPDX-License-Identifier: Apache-2.0
//! MSE1 wire state over the one shared Runtime transaction implementation.

use super::payload::{self, PayloadError, ResultCode, ResultFlags, ResultPayload};
use modsecurity_connector_native_engine::NativeOps;
use modsecurity_connector_traefik::engine_wire::Frame;
use modsecurity_core::{
    body_policy::BodyMode,
    decision::{self, Decision, DecisionKind, OwnedDecision},
    decision_action::DecisionAction,
    error::{Error, ErrorCode},
    options::Phase4Mode,
    phase::Phase,
    request::{Bytes, Endpoint, Request},
    response::Response,
    runtime::connector_runtime::{HostAction, Runtime, RuntimeTransaction},
    transaction_contract::ErrorClass,
};
use std::net::IpAddr;
use zeroize::Zeroizing;

const BEGIN: u8 = 1;
const REQUEST_CHUNK: u8 = 2;
const REQUEST_EOS: u8 = 3;
const RESPONSE_HEADERS: u8 = 4;
const RESPONSE_CHUNK: u8 = 5;
const RESPONSE_EOS: u8 = 6;
const COMMIT: u8 = 7;
const FINISH: u8 = 8;
const DESTROY: u8 = 9;
const OUTCOME: u8 = 10;
const RESULT: u8 = 128;
const MAX_CHUNK: usize = 32768;
const APPLIED: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Start,
    Request,
    AwaitResponse,
    Response,
    Complete,
    Intervened,
    Finished,
    Destroyed,
}

pub(super) struct Session<'a> {
    runtime: &'a Runtime<NativeOps>,
    run_id: Option<&'a str>,
    transaction: Option<RuntimeTransaction<'a, NativeOps>>,
    stage: Stage,
    flags: ResultFlags,
    id: Option<Zeroizing<String>>,
    http1: bool,
    commit: [bool; 2],
    visible_status: u16,
    pending: Option<OwnedDecision>,
    transport_ended: bool,
}

impl<'a> Session<'a> {
    pub(super) fn new(runtime: &'a Runtime<NativeOps>, run_id: Option<&'a str>) -> Self {
        Self {
            runtime,
            run_id,
            transaction: None,
            stage: Stage::Start,
            flags: ResultFlags::default(),
            id: None,
            http1: false,
            commit: [false, false],
            visible_status: 0,
            pending: None,
            transport_ended: false,
        }
    }

    pub(super) fn handle(&mut self, frame: Frame) -> Result<(Frame, bool), PayloadError> {
        let command = frame.opcode;
        let (code, decision) = match self.dispatch(command, &frame.payload) {
            Ok(value)
                if !matches!(
                    value.view().kind,
                    DecisionKind::Error | DecisionKind::Unsupported
                ) =>
            {
                (ResultCode::Ok, value)
            }
            Ok(_) => {
                self.fail(ErrorClass::Connector);
                (ResultCode::Runtime, allow(Phase::Connection))
            }
            Err(code) => {
                self.fail(
                    if matches!(code, ResultCode::Protocol | ResultCode::State) {
                        ErrorClass::Protocol
                    } else {
                        ErrorClass::Connector
                    },
                );
                (code, allow(Phase::Connection))
            }
        };
        let view = decision.view();
        let flags = ResultFlags {
            disruptive: decision::is_disruptive(Some(&view)),
            late: view.late_intervention != 0,
            ..self.flags
        };
        let result = payload::encode_result(ResultPayload {
            command,
            code,
            action: view.kind as u8,
            phase: view.phase as u8,
            status: view.http_status,
            flags,
            transaction_id: self.id.as_ref().map(|value| value.as_str()),
            rule_id: view.rule_id,
            redirect_url: view.redirect_url,
        })?;
        Ok((
            Frame {
                opcode: RESULT,
                payload: result,
            },
            code != ResultCode::Ok || self.stage == Stage::Destroyed,
        ))
    }

    fn dispatch(&mut self, command: u8, data: &[u8]) -> Result<OwnedDecision, ResultCode> {
        match (command, self.stage) {
            (BEGIN, Stage::Start) => self.begin(data),
            (REQUEST_CHUNK, Stage::Request) => self.append(false, data),
            (REQUEST_EOS, Stage::Request) if data.is_empty() => self.body_eos(false),
            (REQUEST_EOS, Stage::Intervened)
                if data.is_empty()
                    && !self.flags.request_eos
                    && self.runtime.configuration().request_body_mode() == BodyMode::None =>
            {
                self.flags.request_eos = true;
                Ok(allow(Phase::RequestBody))
            }
            (RESPONSE_HEADERS, Stage::AwaitResponse) => self.response_headers(data),
            (RESPONSE_CHUNK, Stage::Response) => self.append(true, data),
            (RESPONSE_EOS, Stage::Response) if data.is_empty() => self.body_eos(true),
            (COMMIT, Stage::Response | Stage::Complete | Stage::Intervened) => self.commit(data),
            (OUTCOME, Stage::Intervened) => self.outcome(data),
            (FINISH, Stage::Complete | Stage::Intervened) if data.is_empty() => self.finish(),
            (FINISH, Stage::AwaitResponse) if data.is_empty() => self.finish(),
            (DESTROY, Stage::Finished) if data.is_empty() => {
                let transaction = self.transaction.take().ok_or(ResultCode::State)?;
                let snapshot = transaction.finalize_and_snapshot().map_err(runtime_error)?;
                if !snapshot.contract.cleanup_complete {
                    return Err(ResultCode::Internal);
                }
                self.id = None;
                self.stage = Stage::Destroyed;
                self.flags.destroyed = true;
                Ok(allow(Phase::Logging))
            }
            (BEGIN, _) | (0 | 11..=255, _) => Err(ResultCode::Protocol),
            _ => Err(ResultCode::State),
        }
    }

    fn begin(&mut self, data: &[u8]) -> Result<OwnedDecision, ResultCode> {
        let input = payload::parse_begin(data).map_err(|_| ResultCode::Protocol)?;
        let request = Request {
            method: Some(input.method),
            uri: Some(input.uri.as_bytes()),
            http_version: Some(input.http_version.as_bytes()),
            hostname: (!input.hostname.is_empty()).then_some(input.hostname.as_bytes()),
            client: endpoint(input.client_address, input.client_port, false)?,
            server: endpoint(input.server_address, input.server_port, true)?,
            headers: &input.headers,
            body: Bytes::EMPTY,
        };
        let host_id = (!input.host_request_id.is_empty()).then_some(input.host_request_id);
        let mut decision = OwnedDecision::new();
        let transaction = if let Some(run_id) = self.run_id {
            self.runtime
                .transaction_begin_request_stream_with_trusted_run_id(
                    &request,
                    host_id,
                    run_id,
                    &mut decision,
                )
        } else {
            self.runtime
                .transaction_begin_request_stream(&request, host_id, &mut decision)
        }
        .map_err(runtime_error)?;
        self.id = Some(Zeroizing::new(transaction.transaction_id().to_owned()));
        self.transaction = Some(transaction);
        self.http1 = matches!(input.http_version, "HTTP/1.0" | "HTTP/1.1");
        self.stage = Stage::Request;
        self.remember(decision)
    }

    fn transaction(&mut self) -> Result<&mut RuntimeTransaction<'a, NativeOps>, ResultCode> {
        self.transaction.as_mut().ok_or(ResultCode::State)
    }

    fn response_headers(&mut self, data: &[u8]) -> Result<OwnedDecision, ResultCode> {
        let input = payload::parse_response_headers(data).map_err(|_| ResultCode::State)?;
        let response = Response {
            status: input.status.into(),
            http_version: Some(input.http_version.as_bytes()),
            headers: &input.headers,
            body: Bytes::EMPTY,
        };
        let mut decision = OwnedDecision::new();
        self.transaction()?
            .process_response_headers(&response, &mut decision)
            .map_err(runtime_error)?;
        self.stage = Stage::Response;
        self.flags.response_headers = true;
        self.visible_status = input.status;
        self.remember(decision)
    }

    fn append(&mut self, response: bool, data: &[u8]) -> Result<OwnedDecision, ResultCode> {
        let mode = if response {
            self.runtime.configuration().response_body_mode()
        } else {
            self.runtime.configuration().request_body_mode()
        };
        if data.len() > MAX_CHUNK || mode == BodyMode::None {
            return Err(ResultCode::State);
        }
        if response {
            self.transaction()?.append_response_body_chunk(data)
        } else {
            self.transaction()?.append_request_body_chunk(data)
        }
        .map_err(runtime_error)?;
        Ok(allow(body_phase(response)))
    }

    fn body_eos(&mut self, response: bool) -> Result<OwnedDecision, ResultCode> {
        let mut decision = allow(body_phase(response));
        if response {
            self.transaction()?
                .finish_response_body(&mut decision)
                .map_err(runtime_error)?;
            // MSE1 v1 has no body-limit bit. Never let a native committed
            // Reject be acknowledged as an ordinary Safe rule continuation.
            if self.commit[0] && decision.view().body_limit != 0 {
                return Err(ResultCode::Runtime);
            }
            self.flags.response_eos = true;
            self.stage = Stage::Complete;
        } else {
            if self.runtime.configuration().request_body_mode() != BodyMode::None {
                self.transaction()?
                    .finish_request_body(&mut decision)
                    .map_err(runtime_error)?;
            }
            self.flags.request_eos = true;
            self.stage = Stage::AwaitResponse;
        }
        self.remember(decision)
    }

    fn remember(&mut self, decision: OwnedDecision) -> Result<OwnedDecision, ResultCode> {
        let view = decision.view();
        if decision::is_disruptive(Some(&view)) {
            if !matches!(view.kind, DecisionKind::Deny | DecisionKind::Redirect) {
                return Err(ResultCode::Runtime);
            }
            self.pending = Some(decision.clone());
            self.stage = Stage::Intervened;
        }
        Ok(decision)
    }

    fn commit(&mut self, data: &[u8]) -> Result<OwnedDecision, ResultCode> {
        let [headers @ (0 | 1), body @ (0 | 1)] = data else {
            return Err(ResultCode::State);
        };
        let next = [*headers != 0, *body != 0];
        if (next[1] && !next[0])
            || self
                .commit
                .iter()
                .zip(next)
                .any(|(&old, next)| old && !next)
        {
            return Err(ResultCode::State);
        }
        self.transaction()?
            .set_response_commit_state(next[0], next[1])
            .map_err(runtime_error)?;
        self.commit = next;
        Ok(allow(Phase::ResponseHeaders))
    }

    fn outcome(&mut self, data: &[u8]) -> Result<OwnedDecision, ResultCode> {
        let [action, flags, hi, lo] = data else {
            return Err(ResultCode::State);
        };
        let visible = u16::from_be_bytes([*hi, *lo]);
        let pending = self.pending.clone().ok_or(ResultCode::State)?;
        let mut view = pending.view();
        let late = view.phase == Phase::ResponseBody && (self.commit[0] || self.commit[1]);
        let host = if late {
            if visible != self.visible_status {
                return Err(ResultCode::State);
            }
            let strict = self.runtime.configuration().phase4_mode() == Phase4Mode::Strict;
            if strict {
                if !self.http1
                    || *action != DecisionKind::ConnectionAbort as u8
                    || *flags != APPLIED
                {
                    return Err(ResultCode::State);
                }
            } else if *action != DecisionKind::LogOnly as u8 || *flags != 0 {
                return Err(ResultCode::State);
            }
            view.late_intervention = 1;
            HostAction {
                actual_action: if strict {
                    DecisionAction::AbortConnection
                } else {
                    DecisionAction::LogOnly
                },
                visible_http_status: i32::from(visible),
                transport_result: if strict {
                    "connection_aborted"
                } else {
                    "log_only"
                },
                connection_aborted: strict,
            }
        } else {
            if *action != view.kind as u8
                || *flags != APPLIED
                || i32::from(visible) != view.http_status
            {
                return Err(ResultCode::State);
            }
            let actual_action = match view.kind {
                DecisionKind::Deny => DecisionAction::Deny,
                DecisionKind::Redirect => DecisionAction::Redirect,
                _ => return Err(ResultCode::State),
            };
            HostAction {
                actual_action,
                visible_http_status: i32::from(visible),
                transport_result: "http_status",
                connection_aborted: false,
            }
        };
        self.transaction()?
            .record_host_action(&view, host)
            .map_err(runtime_error)?;
        let result = if late && host.actual_action == DecisionAction::LogOnly {
            OwnedDecision::from(Decision {
                phase: Phase::ResponseBody,
                late_intervention: 1,
                ..Decision::log_only(None)
            })
        } else {
            if late {
                view.kind = DecisionKind::ConnectionAbort;
                view.http_status = i32::from(visible);
            }
            OwnedDecision::from(view)
        };
        self.pending = None;
        Ok(result)
    }

    fn finish(&mut self) -> Result<OwnedDecision, ResultCode> {
        self.transaction()?.finish().map_err(runtime_error)?;
        self.flags.finished = true;
        self.stage = Stage::Finished;
        Ok(allow(Phase::Logging))
    }

    pub(super) fn peer_closed(&mut self) {
        if self.transport_ended {
            return;
        }
        self.transport_ended = true;
        if !matches!(self.stage, Stage::Finished | Stage::Destroyed) {
            if let Some(transaction) = self.transaction.as_mut() {
                let _ = transaction.cancel(false);
            }
        }
    }
    pub(super) fn timed_out(&mut self) {
        if self.transport_ended {
            return;
        }
        self.transport_ended = true;
        if !matches!(self.stage, Stage::Finished | Stage::Destroyed) {
            if let Some(transaction) = self.transaction.as_mut() {
                let _ = transaction.timeout();
            }
        }
    }
    pub(super) fn fail(&mut self, cause: ErrorClass) {
        if self.transport_ended {
            return;
        }
        self.transport_ended = true;
        if !matches!(self.stage, Stage::Finished | Stage::Destroyed) {
            if let Some(transaction) = self.transaction.as_mut() {
                let _ = transaction.fail(cause);
            }
        }
    }
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        // The owner can cancel this local future during shutdown. Preserve an
        // already observed EOF/timeout/protocol error; otherwise this is local
        // connector abandonment, not a malformed peer or frontend disconnect.
        self.fail(ErrorClass::Connector);
    }
}

fn endpoint(address: &str, port: u16, allow_hostname: bool) -> Result<Endpoint<'_>, ResultCode> {
    let hostname = allow_hostname
        && !address.is_empty()
        && address
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_'));
    if !hostname && address.parse::<IpAddr>().is_err() {
        return Err(ResultCode::Protocol);
    }
    Ok(Endpoint {
        address: Some(address),
        port: port.into(),
    })
}
fn allow(phase: Phase) -> OwnedDecision {
    OwnedDecision::from(Decision {
        phase,
        ..Decision::new()
    })
}
fn body_phase(response: bool) -> Phase {
    if response {
        Phase::ResponseBody
    } else {
        Phase::RequestBody
    }
}
fn runtime_error(error: Error) -> ResultCode {
    match error.code {
        ErrorCode::BodyTooLarge
        | ErrorCode::HeaderTooLarge
        | ErrorCode::EventTooLarge
        | ErrorCode::LogMessageTooLarge => ResultCode::Limit,
        _ => ResultCode::Runtime,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abandoning_an_active_owner_records_local_connector_failure_and_cleanup() {
        use std::{fs, os::unix::fs::DirBuilderExt, path::PathBuf};
        struct Scratch(PathBuf);
        impl Drop for Scratch {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let scratch =
            Scratch(std::env::temp_dir().join(format!("mse1-drop-{}", std::process::id())));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&scratch.0)
            .unwrap();
        let rules = scratch.0.join("rules.conf");
        let events = scratch.0.join("events.jsonl");
        let config = scratch.0.join("runtime.conf");
        fs::write(&rules, "SecRuleEngine On\n").unwrap();
        fs::write(
            &config,
            format!(
                "enabled=on\nrules_file={}\nevent_path={}\n",
                rules.display(),
                events.display()
            ),
        )
        .unwrap();
        let args = crate::cli::Args::parse([
            "--check-config".to_owned(),
            "--config".to_owned(),
            config.to_str().unwrap().to_owned(),
        ])
        .unwrap();
        let runtime = crate::runtime::load(&args).unwrap();
        {
            let mut session = Session::new(&runtime, Some("mse1-drop-fixture"));
            let mut data = Vec::new();
            let text = |data: &mut Vec<u8>, value: &str| {
                data.extend_from_slice(&u16::try_from(value.len()).unwrap().to_be_bytes());
                data.extend_from_slice(value.as_bytes());
            };
            for value in ["GET", "/drop", "HTTP/1.1", "example.test", "127.0.0.1"] {
                text(&mut data, value);
            }
            data.extend_from_slice(&12345u16.to_be_bytes());
            text(&mut data, "127.0.0.1");
            data.extend_from_slice(&80u16.to_be_bytes());
            text(&mut data, "owner-cancel");
            data.extend_from_slice(&0u16.to_be_bytes());
            let (result, terminal) = session
                .handle(Frame {
                    opcode: BEGIN,
                    payload: data,
                })
                .unwrap();
            assert!(!terminal);
            assert_eq!(result.payload[1], ResultCode::Ok as u8);
        }
        drop(runtime);
        let rows = fs::read_to_string(events).unwrap();
        assert_eq!(rows.lines().count(), 3);
        assert_eq!(rows.matches("\"event\":\"connector_error\"").count(), 1);
        assert_eq!(rows.matches("\"event\":\"transaction_cleanup\"").count(), 1);
        assert!(rows.contains("\"cleanup_reason\":\"transaction_error\""));
        assert!(!rows.contains("\"event\":\"protocol_error\""));
        assert!(!rows.contains("\"client_disconnected\":true"));
        assert!(!rows.contains("\"upstream_disconnected\":true"));
    }

    #[test]
    fn keeps_traefik_authority_in_server_endpoint() {
        assert_eq!(
            endpoint("probe.test", 443, true).unwrap(),
            Endpoint {
                address: Some("probe.test"),
                port: 443
            }
        );
        assert!(endpoint("probe.test", 443, false).is_err());
        assert!(endpoint("127.0.0.1", 443, false).is_ok());
        assert!(endpoint("bad address", 443, true).is_err());
    }
}
