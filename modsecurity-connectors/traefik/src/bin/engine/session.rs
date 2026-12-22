// SPDX-License-Identifier: Apache-2.0
//! One ordered MSE1 transaction and its host acknowledgement.

use std::net::IpAddr;
use std::sync::atomic::{AtomicU64, Ordering};

use modsecurity_connector_native_engine::{LoadedEngine, NativeOps};
use modsecurity_connector_traefik::engine_wire::Frame;
use modsecurity_core::{
    block_statuses,
    decision::{self, Decision, DecisionKind, OwnedDecision},
    error::{Error, ErrorCode},
    modsecurity_engine::Transaction,
    phase::Phase,
    request::{Endpoint, Request},
    response::Response,
    transaction_contract::Transition,
    transaction_id::{self, TransactionIdContext},
};

use super::payload::{self, PayloadError, ResultCode, ResultFlags, ResultPayload};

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
const MAX_CHUNK: usize = 32_768;
const APPLIED: u8 = 1;
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum LatePolicy {
    Off,
    Safe,
    Strict,
}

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
    engine: &'a LoadedEngine,
    transaction: Transaction<'a, NativeOps>,
    stage: Stage,
    flags: ResultFlags,
    policy: LatePolicy,
    id: Option<String>,
    http1: bool,
    commit: [bool; 2],
    visible_status: u16,
    pending: Option<OwnedDecision>,
}

impl<'a> Session<'a> {
    pub(super) fn new(engine: &'a LoadedEngine, policy: LatePolicy) -> Self {
        Self {
            engine,
            transaction: Transaction::default(),
            stage: Stage::Start,
            flags: ResultFlags::default(),
            policy,
            id: None,
            http1: false,
            commit: [false, false],
            visible_status: 0,
            pending: None,
        }
    }

    pub(super) fn handle(&mut self, frame: Frame) -> Result<(Frame, bool), PayloadError> {
        let command = frame.opcode;
        let decision = self.dispatch(command, &frame.payload);
        let (code, decision) = match decision {
            Ok(decision) => (ResultCode::Ok, decision),
            Err(code) => {
                eprintln!(
                    "traefik_engine_service rejected command {command} in {:?} ({code:?})",
                    self.stage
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
            transaction_id: self.id.as_deref(),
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

    fn dispatch(&mut self, command: u8, payload: &[u8]) -> Result<OwnedDecision, ResultCode> {
        match (command, self.stage) {
            (BEGIN, Stage::Start) => self.begin(payload),
            (REQUEST_CHUNK, Stage::Request) => self.append(false, payload),
            (REQUEST_EOS, Stage::Request) if payload.is_empty() => self.body_eos(false),
            (RESPONSE_HEADERS, Stage::AwaitResponse) => self.response_headers(payload),
            (RESPONSE_CHUNK, Stage::Response) => self.append(true, payload),
            (RESPONSE_EOS, Stage::Response) if payload.is_empty() => self.body_eos(true),
            (COMMIT, Stage::Response | Stage::Complete | Stage::Intervened) => self.commit(payload),
            (OUTCOME, Stage::Intervened) => self.outcome(payload),
            (FINISH, Stage::Complete | Stage::Intervened) if payload.is_empty() => self.finish(),
            (DESTROY, Stage::Finished) if payload.is_empty() => {
                self.transaction.cleanup();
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
        let fallback_id = format!(
            "traefik-{}-{}",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        );
        let resolved = transaction_id::resolve(&TransactionIdContext {
            host_request_id: (!input.host_request_id.is_empty()).then_some(input.host_request_id),
            fallback_id: Some(&fallback_id),
            ..TransactionIdContext::default()
        })
        .map_err(|_| ResultCode::Protocol)?;
        let id = resolved.value_str().ok_or(ResultCode::Protocol)?;
        let request = Request {
            method: Some(input.method),
            uri: Some(input.uri.as_bytes()),
            http_version: Some(input.http_version.as_bytes()),
            hostname: (!input.hostname.is_empty()).then_some(input.hostname.as_bytes()),
            client: endpoint(input.client_address, input.client_port, false)?,
            server: endpoint(input.server_address, input.server_port, true)?,
            headers: &input.headers,
            body: Default::default(),
        };
        self.http1 = matches!(input.http_version, "HTTP/1.0" | "HTTP/1.1");
        let mut error = Error::new(ErrorCode::None);
        checked(
            self.transaction
                .init(Some(self.engine.engine()), Some(id), Some(&mut error)),
            &error,
        )?;
        self.id = Some(id.to_owned());
        let mut decision = allow(Phase::Connection);
        checked(
            self.transaction.process_connection(
                Some(&request),
                Some(&mut decision),
                Some(&mut error),
            ),
            &error,
        )?;
        if !decision::is_disruptive(Some(&decision.view())) {
            checked(
                self.transaction.process_request_headers(
                    Some(&request),
                    Some(&mut decision),
                    Some(&mut error),
                ),
                &error,
            )?;
        }
        self.stage = Stage::Request;
        self.remember(decision)
    }

    fn response_headers(&mut self, data: &[u8]) -> Result<OwnedDecision, ResultCode> {
        let input = payload::parse_response_headers(data).map_err(|_| ResultCode::State)?;
        let response = Response {
            status: input.status.into(),
            http_version: Some(input.http_version.as_bytes()),
            headers: &input.headers,
            body: Default::default(),
        };
        let mut error = Error::new(ErrorCode::None);
        let mut decision = allow(Phase::ResponseHeaders);
        checked(
            self.transaction.process_response_headers(
                Some(&response),
                Some(&mut decision),
                Some(&mut error),
            ),
            &error,
        )?;
        self.stage = Stage::Response;
        self.flags.response_headers = true;
        self.visible_status = input.status;
        self.remember(decision)
    }

    fn append(&mut self, response: bool, data: &[u8]) -> Result<OwnedDecision, ResultCode> {
        if data.len() > MAX_CHUNK {
            return Err(ResultCode::Limit);
        }
        if self
            .transaction
            .engine_and_native()
            .is_some_and(|(_, native)| native.has_pending_append_decision())
        {
            return Err(ResultCode::Limit);
        }
        let mut error = Error::new(ErrorCode::None);
        let accepted = if response {
            self.transaction
                .append_response_body(data, Some(&mut error))
        } else {
            self.transaction.append_request_body(data, Some(&mut error))
        };
        checked(accepted, &error)?;
        // The Go middleware passes on successful chunk replies and applies
        // decisions from EOS. Fail closed if append itself hit a native limit.
        if self
            .transaction
            .engine_and_native()
            .is_some_and(|(_, native)| native.has_pending_append_decision())
        {
            return Err(ResultCode::Limit);
        }
        Ok(allow(body_phase(response)))
    }

    fn body_eos(&mut self, response: bool) -> Result<OwnedDecision, ResultCode> {
        let mut error = Error::new(ErrorCode::None);
        let phase = body_phase(response);
        let mut decision = allow(phase);
        let success = if response {
            self.transaction
                .finish_response_body(Some(&mut decision), Some(&mut error))
        } else {
            self.transaction
                .finish_request_body(Some(&mut decision), Some(&mut error))
        };
        checked(success, &error)?;
        if response {
            if self.commit[0] && decision.view().body_limit != 0 {
                return Err(ResultCode::Runtime);
            }
            self.flags.response_eos = true;
            self.stage = Stage::Complete;
        } else {
            self.flags.request_eos = true;
            self.stage = Stage::AwaitResponse;
        }
        self.remember(decision)
    }

    fn remember(&mut self, decision: OwnedDecision) -> Result<OwnedDecision, ResultCode> {
        let mut view = decision.view();
        if !decision::is_disruptive(Some(&view)) {
            return Ok(decision);
        }
        match view.kind {
            DecisionKind::Deny => view.http_status = block_statuses::normalize(view.http_status),
            DecisionKind::Redirect if view.redirect_url.is_some() => {}
            _ => return Err(ResultCode::Runtime),
        }
        let result = OwnedDecision::from(view);
        self.pending = Some(result.clone());
        self.stage = Stage::Intervened;
        Ok(result)
    }

    fn commit(&mut self, payload: &[u8]) -> Result<OwnedDecision, ResultCode> {
        let [headers @ (0 | 1), body @ (0 | 1)] = payload else {
            return Err(ResultCode::State);
        };
        let next = [*headers != 0, *body != 0];
        if (*body != 0 && *headers == 0)
            || self
                .commit
                .iter()
                .zip(next)
                .any(|(&old, next)| old && !next)
        {
            return Err(ResultCode::State);
        }
        if self.stage != Stage::Intervened
            && next[0] != self.commit[0]
            && self
                .transaction
                .contract_mut()
                .set_response_committed(next[0])
                != Transition::Ok
        {
            return Err(ResultCode::State);
        }
        self.commit = next;
        Ok(allow(Phase::ResponseHeaders))
    }

    fn outcome(&mut self, payload: &[u8]) -> Result<OwnedDecision, ResultCode> {
        let [action, flags, hi, lo] = payload else {
            return Err(ResultCode::State);
        };
        let visible = u16::from_be_bytes([*hi, *lo]);
        let pending = self.pending.as_ref().ok_or(ResultCode::State)?;
        let mut view = pending.view();
        let late = view.phase == Phase::ResponseBody && self.commit[0];
        if late {
            if visible != self.visible_status {
                return Err(ResultCode::State);
            }
            let permitted = if self.policy == LatePolicy::Strict {
                self.http1 && *action == DecisionKind::ConnectionAbort as u8 && *flags == APPLIED
            } else {
                *action == DecisionKind::LogOnly as u8 && *flags == 0
            };
            if !permitted {
                return Err(ResultCode::State);
            }
            if self.policy == LatePolicy::Strict {
                view.kind = DecisionKind::ConnectionAbort;
                view.http_status = visible.into();
            } else {
                view = Decision::log_only(None);
                view.phase = Phase::ResponseBody;
            }
            view.late_intervention = 1;
        } else if *action != view.kind as u8
            || *flags != APPLIED
            || i32::from(visible) != view.http_status
        {
            return Err(ResultCode::State);
        }
        eprintln!(
            "traefik_engine_service host outcome transaction={} phase={} action={action} status={visible}",
            self.id.as_deref().unwrap_or("-"), view.phase as u8,
        );
        let reported = OwnedDecision::from(view);
        self.pending = None;
        Ok(reported)
    }

    fn finish(&mut self) -> Result<OwnedDecision, ResultCode> {
        let mut error = Error::new(ErrorCode::None);
        checked(self.transaction.process_logging(Some(&mut error)), &error)?;
        self.flags.finished = true;
        self.stage = Stage::Finished;
        Ok(allow(Phase::Logging))
    }
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        self.transaction.cleanup();
    }
}

fn endpoint(address: &str, port: u16, allow_hostname: bool) -> Result<Endpoint<'_>, ResultCode> {
    let hostname = allow_hostname
        && !address.is_empty()
        && address
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_'));
    // The existing Go host sends the HTTP authority host as ServerAddress.
    // It may be a DNS name. Preserve it without resolving it over the network.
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

fn checked(success: bool, error: &Error) -> Result<(), ResultCode> {
    if success {
        return Ok(());
    }
    eprintln!(
        "traefik_engine_service native phase failed ({:?})",
        error.code
    );
    Err(if error.code == ErrorCode::Internal {
        ResultCode::Internal
    } else {
        ResultCode::Runtime
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
