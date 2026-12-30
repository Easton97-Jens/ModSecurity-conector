// SPDX-License-Identifier: Apache-2.0
//! Direct response phases and host outcomes from msconnector_runtime.c (E2d2).

use super::*;
use crate::decision_action::DecisionAction;
use crate::response::Response;

/// A host-observed outcome, separate from the engine's requested action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostAction<'a> {
    /// The action the host actually took.
    pub actual_action: DecisionAction,
    /// The client-visible status, or zero for a transport-only outcome.
    pub visible_http_status: i32,
    /// A bounded canonical transport-result token, never raw transport data.
    pub transport_result: &'a str,
    /// Whether the host observed a connection abort.
    pub connection_aborted: bool,
}

impl<O: RuntimeOps> RuntimeTransaction<'_, O> {
    /// Whether this exact completed P4 rule decision permits Safe-mode
    /// continuation after commitment. This reuses the event/contract guard;
    /// a mode flag alone cannot authorize ignoring a technical error, a
    /// body-limit rejection, missing rule identity or an incomplete phase.
    #[must_use]
    pub fn can_continue_committed_safe_response(&self, decision: &Decision<'_>) -> bool {
        self.optional_safe_rule_decision(decision)
    }

    /// Process P3 after the request phases, validating metadata and limits.
    ///
    /// # Errors
    /// Invalid metadata, repeated/out-of-order phases, a terminal transaction,
    /// engine failures, or event failures.
    pub fn process_response_headers(
        &mut self,
        response: &Response<'_>,
        decision: &mut OwnedDecision,
    ) -> Result<(), Error> {
        self.response_headers_for_route(response, decision, false)
    }

    pub(super) fn response_headers_for_route(
        &mut self,
        response: &Response<'_>,
        decision: &mut OwnedDecision,
        companion: bool,
    ) -> Result<(), Error> {
        *decision = OwnedDecision::new();
        if self.completion.finish_attempted
            || self.progress.response_headers_processed
            || companion != self.completion.response_companion_handed_off
        {
            return Err(runtime_error(
                ErrorCode::Internal,
                "response headers use an invalid response-companion route",
            ));
        }
        if self.request_blocked {
            return Err(transition_error(
                Transition::AfterTerminal,
                "response headers after a terminal decision are not allowed",
            ));
        }
        if let Err(error) = validate_response(response).and_then(|()| {
            let headers_only = Response {
                body: Bytes::EMPTY,
                ..*response
            };
            dos_guard::check_response(
                Some(&headers_only),
                Some(&self.runtime.configuration.limits),
            )
        }) {
            *decision = OwnedDecision::from(Decision::error(
                error_http_status(Some(&self.runtime.configuration), error.code),
                error.message.as_deref(),
            ));
            self.contract_mut()
                .fail(ErrorClass::Connector, clock_now_ms());
            return Err(error);
        }
        self.progress.response_original_status = response.status;
        let content_type = response
            .headers
            .iter()
            .find(|header| header.name.eq_ignore_ascii_case(b"content-type"))
            .and_then(|header| header.value)
            .map(String::from_utf8_lossy);
        let (text, truncated) = bounded_event_text(content_type.as_deref(), 256);
        self.metadata.response_content_type = text;
        self.metadata.truncated |= truncated;
        let header_bytes = response.headers.iter().fold(0usize, |total, header| {
            total
                .saturating_add(header.name.len())
                .saturating_add(header.value.map_or(0, <[u8]>::len))
        });
        if self.contract_mut().record_response_metadata(
            response.status,
            None,
            response.headers.len(),
            header_bytes,
        ) != Transition::Ok
        {
            return Err(transition_error(
                Transition::Invalid,
                "response metadata violates the shared transaction contract",
            ));
        }
        let mut error = Error::new(ErrorCode::None);
        let processed = if self.runtime.enabled() {
            if companion {
                self.modsecurity.process_response_headers_companion(
                    Some(response),
                    Some(decision),
                    Some(&mut error),
                )
            } else {
                self.modsecurity.process_response_headers(
                    Some(response),
                    Some(decision),
                    Some(&mut error),
                )
            }
        } else {
            self.begin_response_phase(Phase::ResponseHeaders, companion, &mut error)
                && self.complete_contract_phase(Phase::ResponseHeaders, &mut error)
        };
        if !processed || !self.mark_flow(Phase::ResponseHeaders, &mut error) {
            return Err(error);
        }
        self.progress.response_headers_processed = true;
        result(
            self.handle_decision(&decision.view(), &mut error) != Handled::Failed,
            error,
        )
    }

    /// Deliver the complete borrowed chunk to P4 without an inspection-prefix cap.
    ///
    /// # Errors
    /// Missing P3, completed/terminal P4, disabled body mode or engine failures.
    pub fn append_response_body_chunk(&mut self, data: &[u8]) -> Result<(), Error> {
        self.append_response_for_route(data, false)
    }

    pub(super) fn append_response_for_route(
        &mut self,
        data: &[u8],
        companion: bool,
    ) -> Result<(), Error> {
        if self.completion.finish_attempted
            || self.progress.response_body.finished
            || companion != self.completion.response_companion_handed_off
        {
            return Err(runtime_error(
                ErrorCode::Internal,
                "response body append uses an invalid response-companion route",
            ));
        }
        if !self.progress.response_headers_processed {
            return Err(runtime_error(
                ErrorCode::Internal,
                "response headers must be processed before response body chunks",
            ));
        }
        if self.request_blocked {
            return Err(transition_error(
                Transition::AfterTerminal,
                "response body append after a terminal decision is not allowed",
            ));
        }
        if self.runtime.configuration.body_policy.response_body_mode == BodyMode::None && !companion
        {
            return Err(runtime_error(
                ErrorCode::UnsupportedPhase,
                "response body is disabled",
            ));
        }
        if !self.contract().can_append_body(true) {
            return Err(transition_error(
                Transition::LatePhase,
                "response body append is outside P4",
            ));
        }
        let size = u64::try_from(data.len()).unwrap_or(u64::MAX);
        self.progress.response_body.bytes_seen =
            self.progress.response_body.bytes_seen.saturating_add(size);
        if data.is_empty() {
            return Ok(());
        }
        let mut error = Error::new(ErrorCode::None);
        if self.contract().active_phase != Some(Phase::ResponseBody)
            && !self.begin_response_phase(Phase::ResponseBody, companion, &mut error)
        {
            return Err(error);
        }
        if self.contract_mut().record_body(true, data.len()) != Transition::Ok {
            return Err(transition_error(
                Transition::Invalid,
                "response body metadata update failed",
            ));
        }
        if self.runtime.enabled() {
            let appended = if companion {
                self.modsecurity
                    .append_response_body_companion(data, Some(&mut error))
            } else {
                self.modsecurity
                    .append_response_body(data, Some(&mut error))
            };
            if !appended {
                return Err(error);
            }
            self.progress.response_body.bytes_inspected = self
                .progress
                .response_body
                .bytes_inspected
                .saturating_add(size);
        }
        Ok(())
    }

    pub(super) fn finish_response_body_inner(
        &mut self,
        decision: &mut OwnedDecision,
        error: &mut Error,
    ) -> bool {
        self.finish_response_for_route(decision, error, false)
    }

    pub(super) fn finish_response_for_route(
        &mut self,
        decision: &mut OwnedDecision,
        error: &mut Error,
        companion: bool,
    ) -> bool {
        *decision = OwnedDecision::new();
        if self.completion.finish_attempted
            || self.progress.response_body.finished
            || companion != self.completion.response_companion_handed_off
        {
            return fail(
                error,
                ErrorCode::Internal,
                "response body finalization uses an invalid response-companion route",
                SOURCE,
            );
        }
        if !self.progress.response_headers_processed {
            return fail(
                error,
                ErrorCode::Internal,
                "response headers must be processed before response body finalization",
                SOURCE,
            );
        }
        if self.request_blocked {
            return contract_error(
                error,
                Transition::AfterTerminal,
                Some("response body finalization after a terminal decision is not allowed"),
            );
        }
        if self.runtime.configuration.body_policy.response_body_mode == BodyMode::None && !companion
        {
            return self.close_unobserved_body(error);
        }
        if self.runtime.enabled() {
            let finished = if companion {
                self.modsecurity
                    .finish_response_body_companion(Some(decision), Some(error))
            } else {
                self.modsecurity
                    .finish_response_body(Some(decision), Some(error))
            };
            if !finished {
                return false;
            }
        } else if (self.contract().active_phase != Some(Phase::ResponseBody)
            && !self.begin_response_phase(Phase::ResponseBody, companion, error))
            || !self.complete_contract_phase(Phase::ResponseBody, error)
        {
            return false;
        }
        self.progress.response_body.finished = true;
        if !self.mark_flow(Phase::ResponseBody, error) {
            return false;
        }
        self.handle_decision(&decision.view(), error) != Handled::Failed
    }

    fn begin_response_phase(&mut self, phase: Phase, companion: bool, error: &mut Error) -> bool {
        if !companion {
            return self.begin_contract_phase(phase, error);
        }
        let transition = self
            .contract_mut()
            .begin_companion_phase(phase, clock_now_ms());
        transition == Transition::Ok || contract_error(error, transition, None)
    }

    /// Close an explicitly unobserved body without inventing engine inspection.
    ///
    /// # Errors
    /// The body mode is not `none`, P3 is missing, or the transaction is terminal
    /// or already finalized.
    pub fn finish_unobserved_response_body(&mut self) -> Result<(), Error> {
        if self.completion.finish_attempted || self.progress.response_body.finished {
            return Err(runtime_error(
                ErrorCode::Internal,
                "unobserved response body may only be finalized once",
            ));
        }
        if !self.progress.response_headers_processed {
            return Err(runtime_error(
                ErrorCode::Internal,
                "response headers must be processed before unobserved response completion",
            ));
        }
        if self.runtime.configuration.body_policy.response_body_mode != BodyMode::None {
            return Err(runtime_error(
                ErrorCode::UnsupportedPhase,
                "unobserved response completion requires response_body_mode=none",
            ));
        }
        if self.request_blocked {
            return Err(transition_error(
                Transition::AfterTerminal,
                "unobserved response completion after a terminal decision is not allowed",
            ));
        }
        let mut error = Error::new(ErrorCode::None);
        result(self.close_unobserved_body(&mut error), error)
    }

    fn close_unobserved_body(&mut self, error: &mut Error) -> bool {
        if !self.begin_contract_phase(Phase::ResponseBody, error)
            || !self.complete_contract_phase(Phase::ResponseBody, error)
        {
            return false;
        }
        self.progress.response_body.finished = true;
        self.mark_flow(Phase::ResponseBody, error)
    }

    /// Process a complete response through P3/P4; logging remains a separate finish.
    ///
    /// # Errors
    /// Repeated response processing, invalid input, body-mode, engine or event errors.
    pub fn process_response(
        &mut self,
        response: &Response<'_>,
        decision: &mut OwnedDecision,
    ) -> Result<(), Error> {
        if self.chain.write_failed != ErrorCode::None {
            let mut error = Error::new(ErrorCode::None);
            self.replay_event_write_failure(&mut error);
            return Err(error);
        }
        *decision = OwnedDecision::new();
        if self.completion.finish_attempted || self.progress.response_headers_processed {
            return Err(runtime_error(
                ErrorCode::Internal,
                "response processing may only be attempted once",
            ));
        }
        if self.request_blocked {
            return Ok(());
        }
        self.process_response_headers(response, decision)?;
        if self.request_blocked {
            return Ok(());
        }
        if self.runtime.configuration.body_policy.response_body_mode == BodyMode::None {
            if response.body.size() != 0 {
                return Err(runtime_error(
                    ErrorCode::UnsupportedPhase,
                    "response body is disabled",
                ));
            }
        } else {
            self.append_response_body_chunk(response.body.data().unwrap_or_default())?;
        }
        self.finish_response_body(decision)
    }

    /// Record monotonic host commitment after P3.
    ///
    /// # Errors
    /// Commitment before P3, after finish, or reversal of an observed state.
    pub fn set_response_commit_state(
        &mut self,
        headers_sent: bool,
        body_started: bool,
    ) -> Result<(), Error> {
        if self.completion.finish_attempted || self.completion.finished {
            return Err(transition_error(
                Transition::AfterTerminal,
                "response commit after transaction finish is not allowed",
            ));
        }
        if (self.progress.response_headers_sent && !headers_sent)
            || (self.progress.response_body_started && !body_started)
        {
            return Err(runtime_error(
                ErrorCode::HostApiFailure,
                "response commitment state must be monotonic",
            ));
        }
        let transition = self
            .contract_mut()
            .set_response_committed(headers_sent || body_started);
        if transition != Transition::Ok {
            return Err(transition_error(
                transition,
                "response commit must follow a completed P3",
            ));
        }
        self.progress.response_headers_sent = headers_sent;
        self.progress.response_body_started = body_started;
        self.modsecurity.state.response_headers_committed = headers_sent;
        self.modsecurity.state.response_body_started = body_started;
        Ok(())
    }

    /// Record the host's actual outcome once, without rewriting engine history.
    ///
    /// # Errors
    /// Missing disruptive decision, invalid/inconsistent metadata, unsupported
    /// body-limit evidence, a repeated outcome, or a sealed/failed event chain.
    pub fn record_host_action(
        &mut self,
        decision: &Decision<'_>,
        action: HostAction<'_>,
    ) -> Result<(), Error> {
        if self.chain.write_failed != ErrorCode::None {
            let mut error = Error::new(ErrorCode::None);
            self.replay_event_write_failure(&mut error);
            return Err(error);
        }
        if self.completion.finish_attempted || self.completion.finished {
            return Err(transition_error(
                Transition::AfterTerminal,
                "host action after transaction finish is not allowed",
            ));
        }
        if !decision::is_disruptive(Some(decision)) {
            return Err(runtime_error(
                ErrorCode::HostApiFailure,
                "a host outcome requires a disruptive engine decision",
            ));
        }
        if self.completion.host_action_event_emitted {
            return Err(runtime_error(
                ErrorCode::Internal,
                "host action may only be recorded once",
            ));
        }
        validate_host_action(action)?;
        if decision::is_body_limit(Some(decision)) {
            let denied = action.actual_action == DecisionAction::Deny
                && action.visible_http_status == decision.http_status
                && !action.connection_aborted
                && action.transport_result == "http_status";
            if decision.phase == Phase::RequestBody && !denied {
                return Err(runtime_error(
                    ErrorCode::HostApiFailure,
                    "a request body-limit decision requires the native HTTP status and deny action",
                ));
            }
            let stopped = match action.actual_action {
                DecisionAction::AbortConnection | DecisionAction::Drop => {
                    action.connection_aborted && action.transport_result == "connection_aborted"
                }
                DecisionAction::StreamReset => {
                    !action.connection_aborted && action.transport_result == "stream_reset"
                }
                _ => false,
            };
            if decision.phase == Phase::ResponseBody
                && !((!self.contract().response_committed && denied)
                    || (self.contract().response_committed && stopped))
            {
                return Err(runtime_error(ErrorCode::HostApiFailure,
                    "a response body-limit decision requires native denial or an observed transport stop"));
            }
        }
        let mut error = Error::new(ErrorCode::None);
        if !self.emit_decision_with_host_action(decision, Some(&action), &mut error) {
            return Err(error);
        }
        self.completion.host_action_event_emitted = true;
        Ok(())
    }

    /// Record a Safe-mode continuation after the host accepted the output.
    ///
    /// The exact completed, committed P4 rule decision must qualify for Safe
    /// continuation. Only the observed body flag advances; the terminal engine
    /// contract and its phase history remain frozen. This does not claim client
    /// delivery or acknowledgement.
    ///
    /// # Errors
    /// A technical/limit/Strict decision, unfinished phase, invalid metadata,
    /// reversed body state, repeated outcome, or transaction already finishing.
    pub fn record_safe_response_continuation(
        &mut self,
        decision: &Decision<'_>,
        visible_http_status: i32,
        body_started: bool,
    ) -> Result<(), Error> {
        if self.completion.finish_attempted
            || self.completion.finished
            || self.completion.host_action_event_emitted
            || !self.optional_safe_rule_decision(decision)
            || (self.progress.response_body_started && !body_started)
        {
            return Err(runtime_error(
                ErrorCode::HostApiFailure,
                "host continuation requires the unrecorded committed Safe P4 rule decision",
            ));
        }
        let action = HostAction {
            actual_action: DecisionAction::LogOnly,
            visible_http_status,
            transport_result: "log_only",
            connection_aborted: false,
        };
        validate_host_action(action)?;
        self.progress.response_body_started = body_started;
        self.modsecurity.state.response_body_started = body_started;
        self.record_host_action(decision, action)
    }

    /// Record a host outcome for a typed technical failure.
    ///
    /// # Errors
    /// There is no terminal failure/observed outcome, or host-action validation fails.
    pub fn record_failure_host_action(
        &mut self,
        visible_http_status: i32,
        connection_aborted: bool,
    ) -> Result<(), Error> {
        if self.contract().error_class == ErrorClass::None
            || (visible_http_status == 0 && !connection_aborted)
        {
            return Err(runtime_error(
                ErrorCode::HostApiFailure,
                "a typed terminal failure and an observed host action are required",
            ));
        }
        let reason = transaction_contract::error_class_name(self.contract().error_class);
        let decision = Decision {
            phase: contract_terminal_phase(self.contract()),
            ..Decision::error(
                if connection_aborted {
                    self.runtime.configuration.settings.default_error_status
                } else {
                    visible_http_status
                },
                Some(reason),
            )
        };
        self.record_host_action(
            &decision,
            HostAction {
                actual_action: if connection_aborted {
                    DecisionAction::AbortConnection
                } else {
                    DecisionAction::Deny
                },
                visible_http_status: if connection_aborted {
                    0
                } else {
                    visible_http_status
                },
                transport_result: if connection_aborted {
                    "connection_aborted"
                } else {
                    "http_status"
                },
                connection_aborted,
            },
        )
    }

    /// Cancel from the client or upstream and emit its typed terminal event.
    ///
    /// # Errors
    /// Cancellation violates the lifecycle, or the terminal event cannot be written.
    pub fn cancel(&mut self, upstream_disconnect: bool) -> Result<(), Error> {
        let transition = self
            .contract_mut()
            .cancel(upstream_disconnect, clock_now_ms());
        self.terminal_transition(
            transition,
            "transaction cancel violates the shared contract",
        )
    }

    /// Record a timeout and its terminal event.
    ///
    /// # Errors
    /// The lifecycle rejects the timeout or writing the event fails.
    pub fn timeout(&mut self) -> Result<(), Error> {
        let transition = self.contract_mut().timeout(clock_now_ms());
        self.terminal_transition(
            transition,
            "transaction timeout violates the shared contract",
        )
    }

    /// Record a typed failure, preserving a prior engine decision as history.
    ///
    /// # Errors
    /// An existing event failure, a sealed host outcome, or an invalid transition.
    pub fn fail(&mut self, cause: ErrorClass) -> Result<(), Error> {
        if self.chain.write_failed != ErrorCode::None {
            let mut error = Error::new(ErrorCode::None);
            self.replay_event_write_failure(&mut error);
            return Err(error);
        }
        let terminal_rule = self.contract().status == ContractStatus::Terminal
            && self.contract().error_class == ErrorClass::None
            && !self.contract().rule_id.is_empty();
        if terminal_rule
            && (self.completion.host_action_event_emitted
                || self.completion.finish_attempted
                || self.completion.finished)
        {
            return Err(transition_error(
                Transition::AfterTerminal,
                "failure after an accepted host action or finish is not allowed",
            ));
        }
        let transition = self.contract_mut().fail(cause, clock_now_ms());
        if transition != Transition::Ok && self.contract().error_class == ErrorClass::None {
            return Err(transition_error(
                transition,
                "transaction failure violates the shared contract",
            ));
        }
        if transition == Transition::Ok && terminal_rule {
            self.terminal_event_emitted = false;
        }
        self.terminal_transition(
            Transition::Ok,
            "transaction failure violates the shared contract",
        )
    }

    fn terminal_transition(&mut self, transition: Transition, message: &str) -> Result<(), Error> {
        if transition != Transition::Ok {
            return Err(transition_error(transition, message));
        }
        self.request_blocked = true;
        let mut error = Error::new(ErrorCode::None);
        result(self.emit_contract_terminal_event(&mut error), error)
    }
}

fn validate_response(response: &Response<'_>) -> Result<(), Error> {
    if !http_status::is_valid(response.status)
        || !bounded_bytes(response.http_version, HTTP_VERSION_SIZE, false)
    {
        return Err(runtime_error(
            ErrorCode::HostApiFailure,
            "response status or HTTP version is invalid",
        ));
    }
    if response.body.size() > 0 && response.body.data().is_none() {
        return Err(runtime_error(
            ErrorCode::HostApiFailure,
            "response body data is required when body size is nonzero",
        ));
    }
    Ok(())
}

fn transition_error(transition: Transition, message: &str) -> Error {
    let mut error = Error::new(ErrorCode::None);
    contract_error(&mut error, transition, Some(message));
    error
}

fn validate_host_action(action: HostAction<'_>) -> Result<(), Error> {
    let bad = |message| runtime_error(ErrorCode::HostApiFailure, message);
    if action.actual_action == DecisionAction::Allow
        || !matches!(
            action.transport_result,
            "completed"
                | "http_status"
                | "log_only"
                | "connection_aborted"
                | "stream_reset"
                | "client_cancelled"
                | "client_disconnected"
                | "upstream_reset"
                | "upstream_disconnected"
                | "timeout"
                | "short_write"
                | "write_would_block"
                | "engine_error"
                | "host_error"
                | "not_observable"
        )
    {
        return Err(bad("host action metadata is invalid or not bounded"));
    }
    if action.visible_http_status != 0 && !http_status::is_valid(action.visible_http_status) {
        return Err(bad("visible HTTP status is invalid"));
    }
    if action.visible_http_status == 0
        && !action.connection_aborted
        && action.actual_action != DecisionAction::StreamReset
    {
        return Err(bad(
            "a non-abort host action requires a visible HTTP status",
        ));
    }
    if action.connection_aborted
        && !matches!(
            action.actual_action,
            DecisionAction::AbortConnection | DecisionAction::Drop
        )
    {
        return Err(bad(
            "a connection abort requires an abort or drop host action",
        ));
    }
    if action.actual_action == DecisionAction::StreamReset
        && action.transport_result != "stream_reset"
    {
        return Err(bad("a stream reset requires transport_result=stream_reset"));
    }
    if action.transport_result == "stream_reset"
        && action.actual_action != DecisionAction::StreamReset
    {
        return Err(bad(
            "transport_result=stream_reset requires a stream-reset action",
        ));
    }
    Ok(())
}
