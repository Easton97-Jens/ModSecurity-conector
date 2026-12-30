// SPDX-License-Identifier: Apache-2.0
//! Direct-profile state. Core owns the native phases, policy and audit chain.
#![forbid(unsafe_code)]

use super::peer::Action;
use crate::direct_engine::{DirectEngine, DirectSession};
use modsecurity_core::{
    block_statuses,
    decision::{self, DecisionKind, OwnedDecision},
    decision_action::DecisionAction,
    late_intervention::{self, LateInterventionAction},
    options::Phase4Mode,
    request::Request,
    response::Response,
    runtime::{
        connector_runtime::{valid_trusted_provenance_text, HostAction, RuntimeConfig},
        response_companion_protocol::CancelCause,
    },
    transaction_contract::ErrorClass,
};
use std::sync::Arc;
use zeroize::Zeroizing;

pub(super) struct Config {
    pub(super) runtime: RuntimeConfig,
    run_id: Option<String>,
}

impl Config {
    pub(super) fn parse(options: &[(&str, &str)]) -> Result<Self, &'static [u8]> {
        let mut rules = None;
        let mut events = None;
        let mut mode = "off";
        for &(name, value) in options {
            if value.is_empty() {
                return Err(b"modsecurity-htx: direct option requires a value\0");
            }
            match name {
                "rules-file" if rules.is_none() => rules = Some(value),
                "events-file" if events.is_none() => events = Some(value),
                // Preserve the established direct filter's last explicit
                // phase-4 setting; every individual value must be valid.
                "phase4-mode" if matches!(value, "off" | "safe" | "strict") => mode = value,
                _ => return Err(b"modsecurity-htx: unsupported or duplicate direct option\0"),
            }
        }
        let rules = rules.ok_or(b"modsecurity-htx: direct rules-file is required\0".as_slice())?;
        if mode == "strict" {
            return Err(b"modsecurity-htx: canonical direct profile cannot enforce Strict\0");
        }
        let mut pairs = vec![
            ("enabled", "on"),
            ("rules_file", rules),
            ("request_body_mode", "streaming"),
            ("response_body_mode", "streaming"),
            ("phase4_mode", mode),
        ];
        if let Some(events) = events {
            pairs.push(("event_path", events));
        }
        let runtime = RuntimeConfig::from_pairs("haproxy", &pairs)
            .map_err(|_| b"modsecurity-htx: invalid direct runtime configuration\0".as_slice())?;
        let run_id = match std::env::var("MSCONNECTOR_HAPROXY_HTX_RUN_ID") {
            Ok(value) if valid_trusted_provenance_text(&value) => Some(value),
            Err(std::env::VarError::NotPresent) => None,
            _ => return Err(b"modsecurity-htx: invalid trusted direct run identity\0"),
        };
        Ok(Self { runtime, run_id })
    }
}

pub(super) struct Context {
    config: Arc<Config>,
    engine: DirectEngine,
    session: Option<DirectSession>,
    decision: OwnedDecision,
    pub(super) disabled: bool,
    pub(super) failed: bool,
    pub(super) status: u16,
    request_eos: bool,
    committed: bool,
    body_started: bool,
}

pub(super) struct Terminal {
    session: DirectSession,
    decision: OwnedDecision,
    pub(super) action: Action,
    status: u16,
    body_started: bool,
    mode: Phase4Mode,
}

impl Context {
    pub(super) fn new(config: Arc<Config>, engine: DirectEngine) -> Self {
        Self {
            config,
            engine,
            session: None,
            decision: OwnedDecision::new(),
            disabled: false,
            failed: false,
            status: 0,
            request_eos: false,
            committed: false,
            body_started: false,
        }
    }

    pub(super) fn before_final_response(&self) -> bool {
        !self.disabled && !self.failed && self.status == 0
    }

    pub(super) fn request_headers(
        &mut self,
        request: &Request<'_>,
        identity: &str,
    ) -> Result<Option<Terminal>, ()> {
        if self.disabled || self.failed || self.session.is_some() {
            return Err(());
        }
        self.session = Some(
            self.engine
                .begin(
                    request,
                    identity,
                    self.config.run_id.as_deref(),
                    &mut self.decision,
                )
                .map_err(|_| ())?,
        );
        self.take_if_terminal()
    }

    pub(super) fn request_body(&mut self, data: &[u8]) -> Result<(), ()> {
        if self.disabled || self.failed || self.request_eos {
            return Err(());
        }
        self.session
            .as_mut()
            .ok_or(())?
            .with_transaction_mut(|tx| tx.append_request_body_chunk(data))
            .map_err(|_| ())
    }

    pub(super) fn request_end(&mut self) -> Result<Option<Terminal>, ()> {
        if self.disabled || self.failed || self.request_eos {
            return Err(());
        }
        self.request_eos = true;
        self.session
            .as_mut()
            .ok_or(())?
            .with_transaction_mut(|tx| tx.finish_request_body(&mut self.decision))
            .map_err(|_| ())?;
        self.take_if_terminal()
    }

    pub(super) fn response_headers(
        &mut self,
        response: &Response<'_>,
    ) -> Result<Option<Terminal>, ()> {
        if self.disabled || self.failed || !self.request_eos || self.status != 0 {
            return Err(());
        }
        self.session
            .as_mut()
            .ok_or(())?
            .with_transaction_mut(|tx| tx.process_response_headers(response, &mut self.decision))
            .map_err(|_| ())?;
        self.status = u16::try_from(response.status).map_err(|_| ())?;
        self.take_if_terminal()
    }

    fn commit(&mut self, body: bool) -> Result<(), ()> {
        let body = self.body_started || body;
        if !self.committed || body != self.body_started {
            self.session
                .as_mut()
                .ok_or(())?
                .with_transaction_mut(|tx| tx.set_response_commit_state(true, body))
                .map_err(|_| ())?;
            self.committed = true;
            self.body_started = body;
        }
        Ok(())
    }

    pub(super) fn response_body(&mut self, data: &[u8]) -> Result<(), ()> {
        if self.disabled || self.failed || self.status == 0 {
            return Err(());
        }
        self.commit(!data.is_empty())?;
        self.session
            .as_mut()
            .ok_or(())?
            .with_transaction_mut(|tx| tx.append_response_body_chunk(data))
            .map_err(|_| ())
    }

    pub(super) fn response_end(&mut self) -> Result<Terminal, ()> {
        if self.disabled || self.failed || self.status == 0 {
            return Err(());
        }
        self.commit(false)?;
        self.session
            .as_mut()
            .ok_or(())?
            .with_transaction_mut(|tx| tx.finish_response_body(&mut self.decision))
            .map_err(|_| ())?;
        let action = self.action()?;
        self.take(action)
    }

    fn take_if_terminal(&mut self) -> Result<Option<Terminal>, ()> {
        let action = self.action()?;
        if matches!(action, Action::Continue) {
            Ok(None)
        } else {
            self.take(action).map(Some)
        }
    }

    fn action(&self) -> Result<Action, ()> {
        let decision = self.decision.view();
        if !decision::is_disruptive(Some(&decision)) {
            return Ok(Action::Continue);
        }
        if decision.body_limit != 0 {
            return if self.committed {
                Ok(Action::Stop)
            } else if block_statuses::is_allowed(decision.http_status) {
                Ok(Action::Deny(decision.http_status as u16))
            } else {
                Err(())
            };
        }
        if self.committed
            && self
                .session
                .as_ref()
                .ok_or(())?
                .with_transaction(|tx| tx.can_continue_committed_safe_response(&decision))
        {
            return Ok(Action::LogOnly);
        }
        match decision.kind {
            DecisionKind::Deny | DecisionKind::Redirect if self.committed => {
                match late_intervention::resolve(
                    None,
                    true,
                    self.body_started,
                    self.config.runtime.phase4_mode() == Phase4Mode::Strict,
                ) {
                    LateInterventionAction::LogOnly => Ok(Action::LogOnly),
                    _ => Ok(Action::Stop),
                }
            }
            DecisionKind::Deny if block_statuses::is_allowed(decision.http_status) => {
                Ok(Action::Deny(decision.http_status as u16))
            }
            DecisionKind::Redirect => {
                let url = decision.redirect_url.ok_or(())?;
                if !matches!(decision.http_status, 301 | 302 | 303 | 307 | 308)
                    || url.is_empty()
                    || url.len() > 4096
                    || url.bytes().any(|b| b <= 32 || b == 127)
                {
                    return Err(());
                }
                Ok(Action::Redirect(
                    decision.http_status as u16,
                    Zeroizing::new(url.as_bytes().to_vec()),
                ))
            }
            DecisionKind::Drop | DecisionKind::ConnectionAbort => Ok(Action::Stop),
            _ => Err(()),
        }
    }

    fn take(&mut self, action: Action) -> Result<Terminal, ()> {
        let session = self.session.take().ok_or(())?;
        self.disabled = true;
        Ok(Terminal {
            session,
            decision: std::mem::replace(&mut self.decision, OwnedDecision::new()),
            action,
            status: self.status,
            body_started: self.body_started,
            mode: self.config.runtime.phase4_mode(),
        })
    }

    pub(super) fn cancel(&mut self, cause: CancelCause) {
        if self.disabled {
            return;
        }
        self.disabled = true;
        if let Some(mut session) = self.session.take() {
            let _ = session.with_transaction_mut(|tx| match cause {
                CancelCause::ClientCancel => tx.cancel(false),
                CancelCause::UpstreamDisconnect => tx.cancel(true),
                CancelCause::EngineTimeout => tx.timeout(),
                CancelCause::ConnectorError => tx.fail(ErrorClass::Connector),
                CancelCause::ProtocolError => tx.fail(ErrorClass::Protocol),
                CancelCause::EngineUnavailable => tx.fail(ErrorClass::EngineUnavailable),
                CancelCause::InvalidEngineResponse => tx.fail(ErrorClass::InvalidEngineResponse),
            });
        }
    }

    /// Move the original owner out before any possibly reentrant host failure
    /// operation. Core preserves an already recorded native failure.
    pub(super) fn failure(&mut self) -> (Option<DirectSession>, bool) {
        self.disabled = true;
        self.failed = true;
        let mut session = self.session.take();
        if let Some(session) = session.as_mut() {
            let _ = session.with_transaction_mut(|tx| {
                if tx.snapshot().contract.error_class == ErrorClass::None {
                    tx.fail(ErrorClass::Connector)
                } else {
                    Ok(())
                }
            });
        }
        (session, self.committed)
    }
}

impl Terminal {
    /// Called only after the actual host operation, with no live context or
    /// HTX references. Continuation acknowledges accepted forwarding only.
    pub(super) fn finish(mut self, applied: bool) -> bool {
        if !applied {
            return false;
        }
        let decision = self.decision.view();
        let outcome = match self.action {
            Action::Continue => Ok(()),
            Action::LogOnly if self.mode == Phase4Mode::Safe => {
                self.session.with_transaction_mut(|tx| {
                    tx.record_safe_response_continuation(
                        &decision,
                        i32::from(self.status),
                        self.body_started,
                    )
                })
            }
            Action::LogOnly => self.session.with_transaction_mut(|tx| {
                tx.record_host_action(
                    &decision,
                    HostAction {
                        actual_action: DecisionAction::LogOnly,
                        visible_http_status: i32::from(self.status),
                        transport_result: "http_status",
                        connection_aborted: false,
                    },
                )
            }),
            Action::Deny(status) => self.session.with_transaction_mut(|tx| {
                tx.record_host_action(
                    &decision,
                    HostAction {
                        actual_action: DecisionAction::Deny,
                        visible_http_status: i32::from(status),
                        transport_result: "http_status",
                        connection_aborted: false,
                    },
                )
            }),
            Action::Redirect(status, _) => self.session.with_transaction_mut(|tx| {
                tx.record_host_action(
                    &decision,
                    HostAction {
                        actual_action: DecisionAction::Redirect,
                        visible_http_status: i32::from(status),
                        transport_result: "http_status",
                        connection_aborted: false,
                    },
                )
            }),
            Action::Stop => self.session.with_transaction_mut(|tx| {
                tx.record_host_action(
                    &decision,
                    HostAction {
                        actual_action: DecisionAction::AbortConnection,
                        visible_http_status: 0,
                        transport_result: "connection_aborted",
                        connection_aborted: true,
                    },
                )
            }),
        };
        outcome.is_ok() && self.session.with_transaction_mut(|tx| tx.finish()).is_ok()
    }
}
