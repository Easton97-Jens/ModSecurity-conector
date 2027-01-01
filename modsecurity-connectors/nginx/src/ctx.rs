// SPDX-License-Identifier: Apache-2.0
//! One request owns its native transaction and a reference-counted worker runtime.
//! self_cell binds their lifetimes without a transmute, leaked engine or raw
//! native transaction pointer. NGINX pool cleanup drops this context once.
#![forbid(unsafe_code)]

use modsecurity_connector_native_engine::NativeOps;
use modsecurity_core::{
    decision::OwnedDecision,
    error::{Error, ErrorCode},
    request::Request,
    runtime::connector_runtime::{Runtime, RuntimeTransaction},
};
use std::{
    rc::Rc,
    time::{Duration, Instant},
};

type NativeTransaction<'a> = RuntimeTransaction<'a, NativeOps>;
self_cell::self_cell!(
    pub(crate) struct Session {
        owner: Rc<Runtime<NativeOps>>,
        #[not_covariant]
        dependent: NativeTransaction,
    }
);

/// Async request-body state; a synchronous body callback does not recursively
/// resume the phase runner while its initiating handler is still on the stack.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum BodyState {
    Starting,
    Waiting,
    Ready,
}

pub struct NgxRequestCtx {
    pub(crate) request: usize,
    pub(crate) session: Session,
    pub(crate) body: BodyState,
    pub(crate) terminal: Option<OwnedDecision>,
    pub(crate) decision_applied: bool,
    pub(crate) response_headers: bool,
    pub(crate) response_eos: bool,
    pub(crate) response_capture: Option<crate::buffered::ResponseCapture>,
    pub(crate) response_header_deferred: bool,
    pub(crate) generated_deny: crate::response_output::GeneratedDeny,
    pub(crate) headers_committed: bool,
    pub(crate) body_committed: bool,
    pub(crate) finished: bool,
    pub(crate) failed: bool,
    pub(crate) failure_status: i32,
    budget: Duration,
}

impl NgxRequestCtx {
    pub(crate) fn begin(
        request_pointer: usize,
        runtime: Rc<Runtime<NativeOps>>,
        request: &Request<'_>,
        host_id: &str,
        budget_ms: u32,
        run_id: Option<&str>,
    ) -> Result<Self, Error> {
        let started = Instant::now();
        let mut decision = OwnedDecision::new();
        let session = Session::try_new(runtime, |runtime| match run_id {
            Some(run_id) => runtime.transaction_begin_request_stream_with_trusted_run_id(
                request,
                Some(host_id),
                run_id,
                &mut decision,
            ),
            None => runtime.transaction_begin_request_stream(request, Some(host_id), &mut decision),
        })?;
        let terminal =
            modsecurity_core::decision::is_disruptive(Some(&decision.view())).then_some(decision);
        let mut context = Self {
            request: request_pointer,
            session,
            terminal,
            decision_applied: false,
            body: BodyState::Starting,
            response_headers: false,
            response_eos: false,
            response_capture: None,
            response_header_deferred: false,
            generated_deny: crate::response_output::GeneratedDeny::Idle,
            headers_committed: false,
            body_committed: false,
            finished: false,
            failed: false,
            failure_status: 500,
            budget: Duration::from_millis(u64::from(budget_ms)),
        };
        context.check_budget(started)?;
        Ok(context)
    }

    pub(crate) fn engine_call<T>(
        &mut self,
        call: impl FnOnce(&mut NativeTransaction<'_>) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let started = Instant::now();
        let result = self.session.with_dependent_mut(|_, tx| call(tx));
        if result.is_ok() {
            self.check_budget(started)?;
        }
        result
    }

    fn check_budget(&mut self, started: Instant) -> Result<(), Error> {
        if !self.budget.is_zero() && started.elapsed() > self.budget {
            self.failed = true;
            self.failure_status = 504;
            let _ = self.session.with_dependent_mut(|_, tx| tx.timeout());
            return Err(Error::with(
                ErrorCode::Timeout,
                "synchronous engine call exceeded its post-return budget",
                "nginx",
            ));
        }
        Ok(())
    }

    pub(crate) fn finish(&mut self) -> Result<(), Error> {
        if self.finished {
            return Ok(());
        }
        // Mark before calling: failed logging is never retried as a second P5.
        self.finished = true;
        self.session.with_dependent_mut(|_, tx| tx.finish())
    }
}

impl Drop for NgxRequestCtx {
    fn drop(&mut self) {
        if !self.finished {
            if !self.response_eos && self.terminal.is_none() && !self.failed {
                let _ = self.session.with_dependent_mut(|_, tx| tx.cancel(false));
            }
            let _ = self.finish();
        }
    }
}
