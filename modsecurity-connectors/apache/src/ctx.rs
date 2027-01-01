// SPDX-License-Identifier: Apache-2.0
//! Apache request context — per-request state owned by Apache.
//!
//! The context bridges Apache request data with the Common transaction
//! contract and the native engine.
#![forbid(unsafe_code)]

use modsecurity_core::{
    headers::Header,
    request::{Bytes, Request},
    response::Response,
    transaction_contract::Contract,
};

/// Per-request Apache context.
pub struct ApacheRequestCtx {
    /// Owning Apache request (opaque, borrowed).
    pub request: *mut std::ffi::c_void,
    /// Owning Apache connection (opaque, borrowed).
    pub connection: *mut std::ffi::c_void,
    /// Transaction contract state (P1–P4 ordering, decisions, counters).
    pub contract: Contract,
    /// Whether the contract has been initialized.
    pub contract_initialized: bool,
    /// Whether the request body has been fully ingested.
    pub request_body_complete: bool,
    /// Whether the response has been committed.
    pub response_committed: bool,
    /// Whether a disruptive intervention has been triggered.
    pub intervention_triggered: bool,
    /// Pending rule ID from the last intervention (bounded metadata only).
    pub last_intervention_rule_id: [u8; 65],
    /// Last intervention HTTP status.
    pub last_intervention_status: i32,
}

impl ApacheRequestCtx {
    /// Creates a new request context bound to an Apache request.
    pub fn new(request: *mut std::ffi::c_void, connection: *mut std::ffi::c_void) -> Self {
        Self {
            request,
            connection,
            contract: Contract::default(),
            contract_initialized: false,
            request_body_complete: false,
            response_committed: false,
            intervention_triggered: false,
            last_intervention_rule_id: [0; 65],
            last_intervention_status: 0,
        }
    }

    /// Builds a Common `Request` from Apache request metadata.
    ///
    /// The caller must provide the unparsed URI, the first `Host` header, and
    /// the resolved HTTP version — all supplied by Apache during the hook.
    pub fn build_request<'a>(
        method: Option<&'a str>,
        uri: Option<&'a [u8]>,
        http_version: Option<&'a [u8]>,
        hostname: Option<&'a [u8]>,
        headers: &'a [Header<'a>],
    ) -> Request<'a> {
        Request {
            method,
            uri,
            http_version,
            hostname,
            headers,
            body: Bytes::EMPTY,
            ..Request::new()
        }
    }

    /// Builds a Common `Response` from Apache response metadata.
    pub fn build_response<'a>(
        status: i32,
        http_version: Option<&'a [u8]>,
        headers: &'a [Header<'a>],
    ) -> Response<'a> {
        Response {
            status,
            http_version,
            headers,
            body: Bytes::EMPTY,
        }
    }
}

#[cfg(not(test))]
pub(crate) mod native {
    use crate::engine::Transaction;
    use modsecurity_core::{
        decision::{self, OwnedDecision},
        error::Error,
    };

    /// APR-owned host state contains no native handle and may be resumed or
    /// cleaned up by a different Event worker. The proxy retains its TX owner.
    pub(crate) struct NativeRequest {
        pub request: usize,
        pub session: Transaction,
        pub terminal: Option<OwnedDecision>,
        pub request_eos: bool,
        pub response_headers: bool,
        pub response_eos: bool,
        pub headers_committed: bool,
        pub body_committed: bool,
        pub error_emitting: bool,
        pub decision_applied: bool,
        pub failed: bool,
        pub finished: bool,
        pub spool_file: usize,
        pub spool_length: i64,
        pub replay_offset: i64,
        pub response_capture: Option<crate::buffered::Capture>,
        pub response_capture_file: usize,
        pub response_capture_brigade: usize,
    }

    impl NativeRequest {
        pub fn new(request: usize, session: Transaction, decision: OwnedDecision) -> Self {
            Self {
                request,
                session,
                terminal: decision::is_disruptive(Some(&decision.view())).then_some(decision),
                request_eos: false,
                response_headers: false,
                response_eos: false,
                headers_committed: false,
                body_committed: false,
                error_emitting: false,
                decision_applied: false,
                failed: false,
                finished: false,
                spool_file: 0,
                spool_length: 0,
                replay_offset: 0,
                response_capture: None,
                response_capture_file: 0,
                response_capture_brigade: 0,
            }
        }

        pub fn finish(&mut self) -> Result<(), Error> {
            if self.finished {
                return Ok(());
            }
            let result = self.session.finish();
            self.finished = result.is_ok();
            result
        }
    }

    impl Drop for NativeRequest {
        fn drop(&mut self) {
            if !self.finished {
                let cancel = !self.response_eos && self.terminal.is_none() && !self.failed;
                self.session.defer_cleanup(cancel, self.failed);
            }
        }
    }
}
