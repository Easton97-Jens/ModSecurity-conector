// SPDX-License-Identifier: Apache-2.0
//! Wave E2d1 of `common/runtime/msconnector_runtime.c`: the runtime
//! transaction from its begin through the request body to finish, cleanup
//! and snapshot, with its integrity-chained JSONL events.
//!
//! Ported here: the `msconnector_runtime_transaction_begin*` family
//! (`transaction_begin_internal`, `validate_transaction_begin_request`,
//! `create_runtime_transaction`, `begin_native_transaction`), the request
//! body (`append_request_body_chunk`, `finish_request_body`), decision
//! handling (`handle_decision`), the decision, contract-terminal and cleanup
//! events with their hash chain, `finish`,
//! `finish_host_rejected_request_body`, `finalize_and_snapshot`, the body
//! progress and snapshot getters, and `msconnector_runtime_transaction_destroy`
//! as [`Drop`].
//!
//! Mapping decisions:
//! - Decisions are [`OwnedDecision`] out-parameters, as the C `decision`
//!   pointer: C points their strings into native transaction buffers, here
//!   the decision owns copies.
//! - The public functions return `Result<_, Error>` instead of `int` plus an
//!   error out-parameter; C's errors for NULL arguments have no
//!   counterpart. A begin that fails after the transaction was created
//!   drops it, which is C's `abort_transaction_begin`.
//! - [`RuntimeTransaction::finalize_and_snapshot`] consumes the
//!   transaction: on failure it is dropped, which every C caller does with
//!   `msconnector_runtime_transaction_destroy` right after.
//! - C binds the transaction's contract into the engine wrapper by pointer;
//!   here it moves into the wrapper when the native transaction starts and
//!   is read from there afterwards.
//! - Each event takes the event-sink lock as C takes `event_lock`. A
//!   poisoned lock fails the event like C's failed `pthread_mutex_lock`
//!   ("event synchronization failed").
//! - [`TrustedProvenance::connection_reused`] is a `bool`, so C's refusal
//!   of other values has no counterpart; a NULL trusted run id has none
//!   either.
//! - Dropping the transaction wipes its request metadata, provenance and
//!   contract strings, as C zeroes the whole record before freeing it.
//!
//! Intended deviations from C (all fail closed):
//! - A request string containing a NUL byte is "missing or not bounded"
//!   (C would use the part before the NUL).
//! - Event metadata is shortened at a UTF-8 character boundary at or before
//!   C's byte limit, because a Rust string cannot end inside a character.
//! - Event timestamps come from [`SystemTime`] (C: `time(NULL)`), contract
//!   timestamps from [`clock_now_ms`] (see [`crate::transaction_contract`]).

use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

use super::{error_http_status, wipe, EventSink, Runtime, RuntimeOps};
use crate::body_policy::{self, BodyLimitOutcome, BodyMode};
use crate::cbuf;
use crate::decision::{self, Decision, DecisionKind, OwnedDecision};
use crate::decision_action;
use crate::dos_guard;
use crate::error::{self, Error, ErrorCode};
use crate::event::{self, Event};
use crate::event_jsonl;
use crate::flow_guard::{self, FlowGuard, FlowGuardCode};
use crate::http_status;
use crate::integrity_event;
use crate::limits::{MAX_RULE_ID_LENGTH, MAX_TRANSACTION_ID_LENGTH};
use crate::modsecurity_engine;
use crate::options::{BoolOption, Phase4Mode};
use crate::phase::Phase;
use crate::request::{Bytes, Request};
use crate::resource_limits::ResourceLimits;
use crate::rule_id;
use crate::status::Status;
use crate::transaction_contract::{
    self, clock_now_ms, Contract, ContractStatus, ErrorClass, Mode, Profile, Transition,
    HOST_ID_SIZE, PHASE_MASK_ALL,
};
use crate::transaction_id::{self, TransactionIdContext};

/// `MSCONNECTOR_RUNTIME_PROVENANCE_TEXT_SIZE`: a trusted provenance token
/// including its NUL.
pub const PROVENANCE_TEXT_SIZE: usize = 129;

/// `RUNTIME_METHOD_SIZE`.
const METHOD_SIZE: usize = 256;
/// `RUNTIME_URI_SIZE`.
const URI_SIZE: usize = 16384;
/// `RUNTIME_HTTP_VERSION_SIZE`.
const HTTP_VERSION_SIZE: usize = 64;
/// `RUNTIME_ADDRESS_SIZE`.
const ADDRESS_SIZE: usize = 1024;
/// `RUNTIME_EVENT_METHOD_SIZE`.
const EVENT_METHOD_SIZE: usize = 64;
/// `RUNTIME_EVENT_URI_SIZE`.
const EVENT_URI_SIZE: usize = 256;
/// `RUNTIME_EVENT_CLIENT_IP_SIZE`.
const EVENT_CLIENT_IP_SIZE: usize = 64;

/// The C error source of this module.
const SOURCE: &str = "runtime";
/// The message id of a non-disruptive phase event.
const TRANSACTION_PHASE: &str = "MSCONN_EVENT_TRANSACTION_PHASE";

/// `msconnector_runtime_body_progress`: payload-free body accounting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BodyProgress {
    /// Bytes the host offered.
    pub bytes_seen: u64,
    /// Bytes inspected (C never writes the request counter; it stays `0`).
    pub bytes_inspected: u64,
    /// The engine retained fewer bytes than offered.
    pub truncated: bool,
    /// End of stream was processed.
    pub finished: bool,
    /// Body-limit outcome.
    pub limit_outcome: BodyLimitOutcome,
    /// Request bytes the native transaction retained (`0` for responses).
    pub bytes_retained: u64,
}

impl Default for BodyProgress {
    fn default() -> Self {
        Self {
            bytes_seen: 0,
            bytes_inspected: 0,
            truncated: false,
            finished: false,
            limit_outcome: BodyLimitOutcome::None,
            bytes_retained: 0,
        }
    }
}

/// `msconnector_runtime_transaction_snapshot`: a payload-free copy of the
/// transaction state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionSnapshot {
    /// The transaction contract.
    pub contract: Contract,
    /// Request body accounting.
    pub request_body: BodyProgress,
    /// Response body accounting.
    pub response_body: BodyProgress,
    /// Status of the processed response (`0` before one).
    pub response_original_status: i32,
    /// Response headers were processed.
    pub response_headers_processed: bool,
    /// The host sent response headers.
    pub response_headers_sent: bool,
    /// The host started the response body.
    pub response_body_started: bool,
    /// [`RuntimeTransaction::finish`] completed.
    pub finished: bool,
}

/// `msconnector_runtime_trusted_provenance`: adapter-known transport
/// identity, never taken from HTTP headers. Each id is a non-empty token of
/// at most [`PROVENANCE_TEXT_SIZE`]` - 1` bytes of `[A-Za-z0-9_.:-]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrustedProvenance<'a> {
    /// Run identity.
    pub run_id: &'a str,
    /// Transport case identity.
    pub transport_case_id: &'a str,
    /// Connection identity.
    pub connection_id: &'a str,
    /// The host knows this is the same live connection.
    pub connection_reused: bool,
}

/// `msconnector_runtime_begin_options`.
#[derive(Clone, Copy)]
struct BeginOptions<'a> {
    defer_request_body_eos: bool,
    provenance: Option<&'a TrustedProvenance<'a>>,
    run_id: Option<&'a str>,
}

/// `msconnector_runtime_event_metadata`: request metadata bounded for
/// events. Wiped on drop.
#[derive(Default)]
struct EventMetadata {
    transaction_id: String,
    request_method: String,
    request_uri: String,
    request_client_ip: String,
    response_content_type: String,
    truncated: bool,
}

impl EventMetadata {
    /// C `record_request_event_metadata`.
    fn record_request(&mut self, request: &Request<'_>) {
        for (source, size, target) in [
            (request.method, EVENT_METHOD_SIZE, &mut self.request_method),
            (request.uri, EVENT_URI_SIZE, &mut self.request_uri),
            (
                request.client.address,
                EVENT_CLIENT_IP_SIZE,
                &mut self.request_client_ip,
            ),
        ] {
            let (text, shortened) = bounded_event_text(source, size);
            *target = text;
            self.truncated |= shortened;
        }
    }
}

impl Drop for EventMetadata {
    fn drop(&mut self) {
        for value in [
            &mut self.transaction_id,
            &mut self.request_method,
            &mut self.request_uri,
            &mut self.request_client_ip,
            &mut self.response_content_type,
        ] {
            wipe(value);
        }
    }
}

/// The trusted provenance copied into the transaction. Wiped on drop.
#[derive(Default)]
struct Provenance {
    run_id: String,
    transport_case_id: String,
    connection_id: String,
    connection_reused: bool,
}

impl Drop for Provenance {
    fn drop(&mut self) {
        for value in [
            &mut self.run_id,
            &mut self.transport_case_id,
            &mut self.connection_id,
        ] {
            wipe(value);
        }
    }
}

/// Body accounting and response flags (copied into events and snapshots).
#[derive(Clone, Copy, Default)]
struct Progress {
    request_body: BodyProgress,
    response_body: BodyProgress,
    response_original_status: i32,
    response_headers_processed: bool,
    response_headers_sent: bool,
    response_body_started: bool,
}

/// The event chain of a transaction: its phase guard and sequence, and the
/// retained event failures.
struct EventChain {
    flow: FlowGuard<'static>,
    /// C `event_write_failed`: the first event failure class
    /// ([`ErrorCode::None`] while none failed); every later event replays it.
    write_failed: ErrorCode,
    /// C `completion.optional_event_error`.
    optional_event_error: ErrorCode,
}

/// C `completion`: once-only finish and cleanup state.
struct Completion {
    cleanup_event_sequence: u64,
    cleanup_event_attempted: bool,
    finish_attempted: bool,
    finish_error: ErrorCode,
    finished: bool,
    optional_safe_rule: bool,
}

/// C `RUNTIME_EVENT_WRITE_FAILED`, `_WRITTEN`, `_DROPPED`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum EventWrite {
    Failed,
    Written,
    Dropped,
}

/// The result of C `handle_decision` (return value plus `*terminal`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Handled {
    Failed,
    Continue,
    Terminal,
}

/// The result of C `prepare_transaction_finish`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FinishStart {
    Failed,
    AlreadyFinished,
    Proceed,
}

/// `struct msconnector_runtime_transaction`: one transaction of a
/// [`Runtime`]. Dropping it is `msconnector_runtime_transaction_destroy`:
/// a best-effort finish and cleanup (with their events), then the wipe.
pub struct RuntimeTransaction<'r, O: RuntimeOps + 'r> {
    runtime: &'r Runtime<O>,
    modsecurity: modsecurity_engine::Transaction<'r, O>,
    /// The contract until the native transaction starts; afterwards it is
    /// bound into `modsecurity` and this field is empty.
    contract: Contract,
    chain: EventChain,
    metadata: EventMetadata,
    provenance: Provenance,
    progress: Progress,
    native_started: bool,
    request_blocked: bool,
    native_body_limit_status: i32,
    defer_request_body_eos: bool,
    terminal_event_emitted: bool,
    completion: Completion,
    /// Dropping still owes the C destroy cleanup: false while the
    /// transaction is being created (C frees it without cleanup) and after
    /// [`RuntimeTransaction::finalize_and_snapshot`].
    cleanup_owed: bool,
}

impl<O: RuntimeOps> Runtime<O> {
    /// `msconnector_runtime_transaction_begin`: begin a transaction with a
    /// buffered request body (in body mode `buffered` the request body is
    /// appended and finished here).
    ///
    /// `decision` receives the decision of the phases run (allow when none
    /// blocks); a request the runtime refuses gets an error decision.
    ///
    /// # Errors
    /// Invalid request metadata or limits, an unresolvable transaction id,
    /// a missing transaction profile or invalid host id, a contract or
    /// engine failure, or a failed event; the transaction is then
    /// destroyed.
    pub fn transaction_begin<'r>(
        &'r self,
        request: &Request<'_>,
        host_request_id: Option<&str>,
        decision: &mut OwnedDecision,
    ) -> Result<RuntimeTransaction<'r, O>, Error> {
        self.begin_internal(request, host_request_id, decision, BeginOptions::new(false))
    }

    /// `msconnector_runtime_transaction_begin_request_stream`: as
    /// [`Runtime::transaction_begin`], but the request body stays open for
    /// [`RuntimeTransaction::append_request_body_chunk`] and
    /// [`RuntimeTransaction::finish_request_body`].
    ///
    /// # Errors
    /// As [`Runtime::transaction_begin`].
    pub fn transaction_begin_request_stream<'r>(
        &'r self,
        request: &Request<'_>,
        host_request_id: Option<&str>,
        decision: &mut OwnedDecision,
    ) -> Result<RuntimeTransaction<'r, O>, Error> {
        self.begin_internal(request, host_request_id, decision, BeginOptions::new(true))
    }

    /// `msconnector_runtime_transaction_begin_with_trusted_provenance`: as
    /// [`Runtime::transaction_begin`], with transport provenance in the
    /// events.
    ///
    /// # Errors
    /// As [`Runtime::transaction_begin`], and "invalid trusted transport
    /// provenance".
    pub fn transaction_begin_with_trusted_provenance<'r>(
        &'r self,
        request: &Request<'_>,
        host_request_id: Option<&str>,
        provenance: &TrustedProvenance<'_>,
        decision: &mut OwnedDecision,
    ) -> Result<RuntimeTransaction<'r, O>, Error> {
        let options = BeginOptions {
            provenance: Some(provenance),
            ..BeginOptions::new(false)
        };
        self.begin_internal(request, host_request_id, decision, options)
    }

    /// `msconnector_runtime_transaction_begin_request_stream_with_trusted_provenance`.
    ///
    /// # Errors
    /// As [`Runtime::transaction_begin_with_trusted_provenance`].
    pub fn transaction_begin_request_stream_with_trusted_provenance<'r>(
        &'r self,
        request: &Request<'_>,
        host_request_id: Option<&str>,
        provenance: &TrustedProvenance<'_>,
        decision: &mut OwnedDecision,
    ) -> Result<RuntimeTransaction<'r, O>, Error> {
        let options = BeginOptions {
            provenance: Some(provenance),
            ..BeginOptions::new(true)
        };
        self.begin_internal(request, host_request_id, decision, options)
    }

    /// `msconnector_runtime_transaction_begin_request_stream_with_trusted_run_id`:
    /// a request stream whose events carry `run_id` only.
    ///
    /// # Errors
    /// As [`Runtime::transaction_begin`], and "invalid trusted run
    /// identity".
    pub fn transaction_begin_request_stream_with_trusted_run_id<'r>(
        &'r self,
        request: &Request<'_>,
        host_request_id: Option<&str>,
        run_id: &str,
        decision: &mut OwnedDecision,
    ) -> Result<RuntimeTransaction<'r, O>, Error> {
        let options = BeginOptions {
            run_id: Some(run_id),
            ..BeginOptions::new(true)
        };
        self.begin_internal(request, host_request_id, decision, options)
    }

    /// C `transaction_begin_internal`.
    fn begin_internal<'r>(
        &'r self,
        request: &Request<'_>,
        host_request_id: Option<&str>,
        decision: &mut OwnedDecision,
        options: BeginOptions<'_>,
    ) -> Result<RuntimeTransaction<'r, O>, Error> {
        *decision = OwnedDecision::new();
        if let Some(provenance) = options.provenance {
            if !valid_trusted_provenance_text(provenance.run_id)
                || !valid_trusted_provenance_text(provenance.transport_case_id)
                || !valid_trusted_provenance_text(provenance.connection_id)
            {
                return Err(runtime_error(
                    ErrorCode::Internal,
                    "invalid trusted transport provenance",
                ));
            }
        }
        if let Some(run_id) = options.run_id {
            if options.provenance.is_some() || !valid_trusted_provenance_text(run_id) {
                return Err(runtime_error(
                    ErrorCode::Internal,
                    "invalid trusted run identity",
                ));
            }
        }
        self.validate_begin_request(request, decision)?;
        let mut transaction = self.create_transaction(request, host_request_id)?;
        transaction.defer_request_body_eos = options.defer_request_body_eos;
        if let Some(provenance) = options.provenance {
            provenance
                .run_id
                .clone_into(&mut transaction.provenance.run_id);
            provenance
                .transport_case_id
                .clone_into(&mut transaction.provenance.transport_case_id);
            provenance
                .connection_id
                .clone_into(&mut transaction.provenance.connection_id);
            transaction.provenance.connection_reused = provenance.connection_reused;
        } else if let Some(run_id) = options.run_id {
            run_id.clone_into(&mut transaction.provenance.run_id);
        }
        let mut error = Error::new(ErrorCode::None);
        if transaction.begin_native(request, decision, &mut error) {
            Ok(transaction)
        } else {
            // C `abort_transaction_begin`: destroy, then report.
            drop(transaction);
            Err(error)
        }
    }

    /// C `validate_transaction_begin_request`: the request input, then the
    /// DoS guard on the headers (the body is checked later); a refusal also
    /// becomes an error decision.
    fn validate_begin_request(
        &self,
        request: &Request<'_>,
        decision: &mut OwnedDecision,
    ) -> Result<(), Error> {
        let checked = validate_request_input(request).and_then(|()| {
            let headers_only = Request {
                body: Bytes::EMPTY,
                ..*request
            };
            dos_guard::check_request(Some(&headers_only), Some(&self.configuration.limits))
        });
        if let Err(error) = &checked {
            // C `set_invalid_request_decision`.
            *decision = OwnedDecision::from(Decision::error(
                error_http_status(Some(&self.configuration), error.code),
                error.message.as_deref(),
            ));
        }
        checked
    }

    /// C `create_runtime_transaction`: metadata, transaction id, profile,
    /// host id and contract.
    fn create_transaction<'r>(
        &'r self,
        request: &Request<'_>,
        host_request_id: Option<&str>,
    ) -> Result<RuntimeTransaction<'r, O>, Error> {
        let mut transaction = RuntimeTransaction::new(self);
        transaction.metadata.record_request(request);
        let number = self
            .transaction_counter
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            .wrapping_add(1);
        let fallback_id = format!("{}-{number}", self.configuration.connector_name);
        let config = self.configuration.config();
        let context = TransactionIdContext {
            config_transaction_id: config.transaction_id,
            config_transaction_id_expr: config.transaction_id_expr,
            host_request_id: host_request_id.filter(|id| !id.is_empty()),
            fallback_id: Some(&fallback_id),
            header_name: Some(self.configuration.transaction_id_header()),
            request_headers: Some(request.headers),
            expr_eval: None,
        };
        let resolved = transaction_id::resolve(&context)?;
        // C `msconnector_transaction_id_copy` cannot fail after resolve
        // (same validation, same bound); fail closed if it ever did.
        let Some(id) = resolved
            .value_str()
            .filter(|id| transaction_id::validate(id) && id.len() < MAX_TRANSACTION_ID_LENGTH)
        else {
            return Err(runtime_error(
                ErrorCode::Internal,
                "transaction id copy failed",
            ));
        };
        id.clone_into(&mut transaction.metadata.transaction_id);
        // A named integration mode is a host-facing contract route; never
        // fall back to a permissive generic profile.
        let Some(profile) = self.profile.as_ref() else {
            return Err(Error::with(
                ErrorCode::UnsupportedCapability,
                "integration mode has no canonical transaction-contract profile",
                "transaction_contract",
            ));
        };
        let Some(host_id) = contract_host_id_for_request(profile, request) else {
            return Err(runtime_error(
                ErrorCode::HostApiFailure,
                "host instance ID is invalid or exceeds the canonical bound",
            ));
        };
        let mode = if self.configuration.settings.phase4_mode == Phase4Mode::Strict {
            Mode::Strict
        } else {
            Mode::Safe
        };
        let contract = &mut transaction.contract;
        let initialized = contract.init(
            Some(profile),
            Some(&transaction.metadata.transaction_id),
            Some(&self.configuration.connector_name),
            Some(&host_id),
            mode,
            clock_now_ms(),
        ) == Transition::Ok
            && contract.record_request_metadata(
                request.method,
                request.uri,
                None,
                request.headers.len(),
                header_bytes(request),
            ) == Transition::Ok;
        if !initialized {
            return Err(runtime_error(
                ErrorCode::Internal,
                "shared transaction contract initialization failed",
            ));
        }
        transaction.cleanup_owed = true;
        Ok(transaction)
    }

    /// `config.enable == MSCONNECTOR_BOOL_ON`.
    fn enabled(&self) -> bool {
        self.configuration.settings.enable == BoolOption::On
    }
}

impl<'r, O: RuntimeOps + 'r> RuntimeTransaction<'r, O> {
    /// The zeroed C record (`calloc`) of `runtime`.
    fn new(runtime: &'r Runtime<O>) -> Self {
        Self {
            runtime,
            modsecurity: modsecurity_engine::Transaction::default(),
            contract: Contract::default(),
            chain: EventChain {
                flow: FlowGuard::new(None),
                write_failed: ErrorCode::None,
                optional_event_error: ErrorCode::None,
            },
            metadata: EventMetadata::default(),
            provenance: Provenance::default(),
            progress: Progress::default(),
            native_started: false,
            request_blocked: false,
            native_body_limit_status: 0,
            defer_request_body_eos: false,
            terminal_event_emitted: false,
            completion: Completion {
                cleanup_event_sequence: 0,
                cleanup_event_attempted: false,
                finish_attempted: false,
                finish_error: ErrorCode::None,
                finished: false,
                optional_safe_rule: false,
            },
            cleanup_owed: false,
        }
    }

    /// `msconnector_runtime_transaction_id`.
    #[must_use]
    pub fn transaction_id(&self) -> &str {
        &self.metadata.transaction_id
    }

    /// `msconnector_runtime_transaction_request_body_progress`.
    #[must_use]
    pub const fn request_body_progress(&self) -> BodyProgress {
        self.progress.request_body
    }

    /// `msconnector_runtime_transaction_response_body_progress` (C copies
    /// no retained byte count for responses).
    #[must_use]
    pub const fn response_body_progress(&self) -> BodyProgress {
        BodyProgress {
            bytes_retained: 0,
            ..self.progress.response_body
        }
    }

    /// `msconnector_runtime_transaction_snapshot_get`.
    #[must_use]
    pub fn snapshot(&self) -> TransactionSnapshot {
        TransactionSnapshot {
            contract: self.contract().clone(),
            request_body: self.progress.request_body,
            response_body: self.progress.response_body,
            response_original_status: self.progress.response_original_status,
            response_headers_processed: self.progress.response_headers_processed,
            response_headers_sent: self.progress.response_headers_sent,
            response_body_started: self.progress.response_body_started,
            finished: self.completion.finished,
        }
    }

    /// `msconnector_runtime_transaction_append_request_body_chunk`: count
    /// `data`, open or resume P2 and pass the chunk to the engine (unless
    /// the request is already blocked or the connector disabled).
    ///
    /// # Errors
    /// After finalization, in body mode `none`, outside P2, on accounting
    /// overflow, or when the engine fails or retains more than offered.
    pub fn append_request_body_chunk(&mut self, data: &[u8]) -> Result<(), Error> {
        let mut error = Error::new(ErrorCode::None);
        result(self.append_request_body(data, &mut error), error)
    }

    /// `msconnector_runtime_transaction_finish_request_body`: end of the
    /// request body; the engine evaluates P2 and `decision` receives its
    /// decision.
    ///
    /// # Errors
    /// A second finalization, a finalization after a terminal decision, or
    /// an engine, contract or event failure.
    pub fn finish_request_body(&mut self, decision: &mut OwnedDecision) -> Result<(), Error> {
        let mut error = Error::new(ErrorCode::None);
        result(self.finish_request_body_inner(decision, &mut error), error)
    }

    /// `msconnector_runtime_transaction_finish_response_body`.
    pub fn finish_response_body(&mut self, decision: &mut OwnedDecision) -> Result<(), Error> {
        let mut error = Error::new(ErrorCode::None);
        result(self.finish_response_body_inner(decision, &mut error), error)
    }

    /// C `msconnector_runtime_transaction_process_logging`.
    pub fn process_logging(&mut self, error: &mut Error) -> bool {
        if self.native_started && !self.modsecurity.process_logging(Some(error)) {
            if self.contract().error_class == ErrorClass::None {
                let cause = if error.code == ErrorCode::ModsecurityFailure {
                    ErrorClass::InvalidEngineResponse
                } else {
                    ErrorClass::Connector
                };
                let contract = self.contract_mut();
                contract.fail(cause, clock_now_ms());
                contract.error_phase = Some(Phase::Logging);
            }
            // Best effort: the logging failure is what the caller sees.
            let mut terminal_error = Error::new(ErrorCode::None);
            self.emit_contract_terminal_event(&mut terminal_error);
            self.reserve_cleanup_event_sequence(&mut terminal_error);
            self.chain.flow.mark_immutable();
            return false;
        }
        if !self.reserve_cleanup_event_sequence(error) {
            return false;
        }
        self.chain.flow.mark_immutable();
        self.completion.finished = true;
        true
    }

    /// C `msconnector_runtime_transaction_process_response`.
    pub fn process_response(&mut self, error: &mut Error) -> bool {
        // Response phase processing: if native transaction started, process
        // the logging phase; otherwise complete the contract phase.
        if self.native_started {
            self.finish_with_logging(error)
        } else {
            if self.contract().active_phase != Some(Phase::ResponseBody)
                && !self.begin_contract_phase(Phase::ResponseBody, error)
            {
                return false;
            }
            if !self.complete_contract_phase(Phase::ResponseBody, error) {
                return false;
            }
            true
        }
    }

    /// `msconnector_runtime_transaction_finish`: complete the lifecycle
    /// (P1 to P4 or a terminal decision), run the native logging phase and
    /// freeze the event sequence. Repeating a successful finish succeeds.
    ///
    /// # Errors
    /// A replayed event failure, an earlier failed finish, a streaming body
    /// without end of stream, an incomplete lifecycle, or a logging failure.
    pub fn finish(&mut self) -> Result<(), Error> {
        let mut error = Error::new(ErrorCode::None);
        result(self.finish_inner(&mut error), error)
    }

    /// `msconnector_runtime_transaction_finish_host_rejected_request_body`:
    /// finish a transaction whose streaming request body the host rejected
    /// before end of stream.
    ///
    /// # Errors
    /// As [`RuntimeTransaction::finish`], and for a body that is not an
    /// incomplete stream before response processing.
    pub fn finish_host_rejected_request_body(&mut self) -> Result<(), Error> {
        let mut error = Error::new(ErrorCode::None);
        let finished = match self.prepare_finish(&mut error) {
            FinishStart::Failed => false,
            FinishStart::AlreadyFinished => true,
            FinishStart::Proceed if !self.native_started => self.finish_with_logging(&mut error),
            FinishStart::Proceed => {
                let streaming = self.defer_request_body_eos
                    || self.runtime.configuration.body_policy.request_body_mode
                        == BodyMode::Streaming;
                if !streaming
                    || self.progress.request_body.finished
                    || self.progress.response_headers_processed
                {
                    fail(
                        &mut error,
                        ErrorCode::Internal,
                        "host-rejected request body must be incomplete streaming before response processing",
                        SOURCE,
                    )
                } else {
                    self.finish_with_logging(&mut error)
                }
            }
        };
        result(finished, error)
    }

    /// `msconnector_runtime_transaction_finalize_and_snapshot`: finish,
    /// clean up the native transaction and the contract (with the cleanup
    /// event) and return the final snapshot. The transaction is consumed;
    /// on failure it is destroyed as by dropping it.
    ///
    /// # Errors
    /// The failure of the finish or cleanup, or "transaction cleanup
    /// snapshot is incomplete".
    pub fn finalize_and_snapshot(mut self) -> Result<TransactionSnapshot, Error> {
        let mut error = Error::new(ErrorCode::None);
        if !self.cleanup_checked(&mut error) {
            return Err(error);
        }
        let snapshot = self.snapshot();
        if !snapshot.finished
            || !snapshot.contract.cleanup_started
            || !snapshot.contract.cleanup_complete
            || snapshot.contract.status != ContractStatus::Cleaned
        {
            return Err(runtime_error(
                ErrorCode::Internal,
                "transaction cleanup snapshot is incomplete",
            ));
        }
        self.cleanup_owed = false;
        Ok(snapshot)
    }

    // -- contract and flow ---------------------------------------------------

    /// The transaction contract (bound into the wrapper once the native
    /// transaction started).
    fn contract(&self) -> &Contract {
        self.modsecurity.bound_contract().unwrap_or(&self.contract)
    }

    /// The transaction contract, mutable.
    fn contract_mut(&mut self) -> &mut Contract {
        if self.modsecurity.bound_contract().is_some() {
            self.modsecurity.contract_mut()
        } else {
            &mut self.contract
        }
    }

    /// C `mark_flow`.
    fn mark_flow(&mut self, phase: Phase, error: &mut Error) -> bool {
        let code = self.chain.flow.mark_validated(phase);
        code == FlowGuardCode::Ok
            || fail(
                error,
                ErrorCode::Internal,
                flow_guard::error_name(code),
                "flow_guard",
            )
    }

    /// C `begin_contract_phase`.
    fn begin_contract_phase(&mut self, phase: Phase, error: &mut Error) -> bool {
        let transition = self.contract_mut().begin_phase(phase, clock_now_ms());
        transition == Transition::Ok || contract_error(error, transition, None)
    }

    /// C `complete_contract_phase`.
    fn complete_contract_phase(&mut self, phase: Phase, error: &mut Error) -> bool {
        let transition = self.contract_mut().complete_phase(phase, clock_now_ms());
        transition == Transition::Ok || contract_error(error, transition, None)
    }

    /// C `begin_or_resume_streaming_body_phase` on the direct route: an
    /// active body phase stays open across chunks.
    fn begin_or_resume_body_phase(&mut self, phase: Phase, error: &mut Error) -> bool {
        self.contract().active_phase == Some(phase) || self.begin_contract_phase(phase, error)
    }

    /// C `transaction_mutable_runtime(...)->config.phase4_mode`.
    fn phase4_mode(&self) -> Phase4Mode {
        self.runtime.configuration.settings.phase4_mode
    }

    // -- begin -----------------------------------------------------------------

    /// C `begin_native_transaction`.
    fn begin_native(
        &mut self,
        request: &Request<'_>,
        decision: &mut OwnedDecision,
        error: &mut Error,
    ) -> bool {
        if !self.runtime.enabled() {
            // Disabled rule evaluation keeps the observed P1/P2 route of
            // the lifecycle contract.
            return self.mark_flow(Phase::Connection, error)
                && self.mark_flow(Phase::Uri, error)
                && self.begin_contract_phase(Phase::RequestHeaders, error)
                && self.complete_contract_phase(Phase::RequestHeaders, error)
                && self.mark_flow(Phase::RequestHeaders, error)
                && self.begin_request_body_processing(request, decision, error);
        }
        if !self.modsecurity.init(
            self.runtime.engine.as_ref(),
            Some(&self.metadata.transaction_id),
            Some(error),
        ) {
            return false;
        }
        let contract = std::mem::take(&mut self.contract);
        self.modsecurity.bind_contract(Some(contract));
        self.native_started = true;
        let processed =
            self.modsecurity
                .process_connection(Some(request), Some(decision), Some(error));
        if !processed
            || !self.mark_flow(Phase::Connection, error)
            || !self.mark_flow(Phase::Uri, error)
        {
            return false;
        }
        match self.handle_decision(&decision.view(), error) {
            Handled::Failed => return false,
            Handled::Terminal => return true,
            Handled::Continue => {}
        }
        let processed =
            self.modsecurity
                .process_request_headers(Some(request), Some(decision), Some(error));
        if !processed || !self.mark_flow(Phase::RequestHeaders, error) {
            return false;
        }
        match self.handle_decision(&decision.view(), error) {
            Handled::Failed => false,
            Handled::Terminal => true,
            Handled::Continue => self.begin_request_body_processing(request, decision, error),
        }
    }

    /// C `begin_request_body_processing`.
    fn begin_request_body_processing(
        &mut self,
        request: &Request<'_>,
        decision: &mut OwnedDecision,
        error: &mut Error,
    ) -> bool {
        let body = request.body.data().unwrap_or_default();
        match self.runtime.configuration.body_policy.request_body_mode {
            BodyMode::None if request.body.size() > 0 => fail(
                error,
                ErrorCode::UnsupportedPhase,
                "request body is disabled",
                SOURCE,
            ),
            BodyMode::None => self.finish_request_body_inner(decision, error),
            BodyMode::Buffered if !self.defer_request_body_eos => {
                self.append_request_body(body, error)
                    && self.finish_request_body_inner(decision, error)
            }
            _ => self.append_request_body(body, error),
        }
    }

    // -- request body ----------------------------------------------------------

    /// C `msconnector_runtime_transaction_append_request_body_chunk`.
    fn append_request_body(&mut self, data: &[u8], error: &mut Error) -> bool {
        if self.completion.finish_attempted || self.progress.request_body.finished {
            return fail(
                error,
                ErrorCode::Internal,
                "request body append after finalization is not allowed",
                SOURCE,
            );
        }
        if self.runtime.configuration.body_policy.request_body_mode == BodyMode::None {
            return fail(
                error,
                ErrorCode::UnsupportedPhase,
                "request body is disabled",
                SOURCE,
            );
        }
        if !self.contract().can_append_body(false) {
            return contract_error(
                error,
                Transition::LatePhase,
                Some("request body append is outside P2"),
            );
        }
        let size = u64::try_from(data.len()).unwrap_or(u64::MAX);
        let body = self.progress.request_body;
        let (Some(seen), Some(_)) = (
            body.bytes_seen.checked_add(size),
            body.bytes_inspected.checked_add(size),
        ) else {
            if self
                .contract_mut()
                .fail(ErrorClass::Connector, clock_now_ms())
                == Transition::Ok
            {
                self.contract_mut().error_phase = Some(Phase::RequestBody);
            }
            self.request_blocked = true;
            return fail(
                error,
                ErrorCode::HostApiFailure,
                "request body accounting overflow",
                SOURCE,
            );
        };
        self.progress.request_body.bytes_seen = seen;
        if data.is_empty() {
            return true;
        }
        if !self.begin_or_resume_body_phase(Phase::RequestBody, error) {
            return false;
        }
        if self.contract_mut().record_body(false, data.len()) != Transition::Ok {
            return contract_error(
                error,
                Transition::Invalid,
                Some("request body metadata update failed"),
            );
        }
        if !self.runtime.enabled() || self.request_blocked {
            return true;
        }
        self.append_request_body_to_engine(data, error)
    }

    /// C `append_request_body_to_engine`: pass the chunk on, then read back
    /// how much the engine retained.
    fn append_request_body_to_engine(&mut self, data: &[u8], error: &mut Error) -> bool {
        if !self.modsecurity.append_request_body(data, Some(error)) {
            return false;
        }
        let Some((engine, native)) = self.modsecurity.engine_and_native() else {
            return fail(
                error,
                ErrorCode::Internal,
                "transaction is not initialized",
                SOURCE,
            );
        };
        let retained = engine.ops().request_body_length(native);
        let partial = engine.ops().request_partial_observed(native);
        let retained = u64::try_from(retained).unwrap_or(u64::MAX);
        let body = &mut self.progress.request_body;
        if retained > body.bytes_seen {
            self.contract_mut()
                .fail(ErrorClass::Connector, clock_now_ms());
            self.contract_mut().error_phase = Some(Phase::RequestBody);
            self.request_blocked = true;
            return fail(
                error,
                ErrorCode::ModsecurityFailure,
                "native request body length exceeds offered bytes",
                "libmodsecurity",
            );
        }
        body.bytes_retained = retained;
        body.truncated = retained < body.bytes_seen;
        if partial {
            body.limit_outcome = BodyLimitOutcome::ProcessPartial;
        }
        true
    }

    /// C `msconnector_runtime_transaction_finish_request_body`.
    fn finish_request_body_inner(
        &mut self,
        decision: &mut OwnedDecision,
        error: &mut Error,
    ) -> bool {
        *decision = OwnedDecision::new();
        if self.completion.finish_attempted || self.progress.request_body.finished {
            return fail(
                error,
                ErrorCode::Internal,
                "request body may only be finalized once",
                SOURCE,
            );
        }
        if self.request_blocked {
            return contract_error(
                error,
                Transition::AfterTerminal,
                Some("request body finalization after a terminal decision is not allowed"),
            );
        }
        if self.runtime.enabled() {
            if !self
                .modsecurity
                .finish_request_body(Some(decision), Some(error))
            {
                return false;
            }
        } else if (self.contract().active_phase != Some(Phase::RequestBody)
            && !self.begin_contract_phase(Phase::RequestBody, error))
            || !self.complete_contract_phase(Phase::RequestBody, error)
        {
            return false;
        }
        self.progress.request_body.finished = true;
        let view = decision.view();
        if decision::is_body_limit(Some(&view)) {
            self.progress.request_body.limit_outcome = BodyLimitOutcome::Reject;
        }
        if !self.mark_flow(Phase::RequestBody, error) {
            return false;
        }
        if !is_disruptive(&view)
            && self.progress.request_body.limit_outcome == BodyLimitOutcome::ProcessPartial
            && !self.emit_decision_event(&view, error)
        {
            return false;
        }
        self.handle_decision(&view, error) != Handled::Failed
    }

    /// C `msconnector_runtime_transaction_finish_response_body`.
    fn finish_response_body_inner(
        &mut self,
        decision: &mut OwnedDecision,
        error: &mut Error,
    ) -> bool {
        *decision = OwnedDecision::new();
        if self.completion.finish_attempted || self.progress.response_body.finished {
            return fail(
                error,
                ErrorCode::Internal,
                "response body may only be finalized once",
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
        if self.runtime.enabled() {
            if !self
                .modsecurity
                .finish_request_body(Some(decision), Some(error))
            {
                return false;
            }
        } else if (self.contract().active_phase != Some(Phase::ResponseBody)
            && !self.begin_contract_phase(Phase::ResponseBody, error))
            || !self.complete_contract_phase(Phase::ResponseBody, error)
        {
            return false;
        }
        self.progress.response_body.finished = true;
        let view = decision.view();
        if decision::is_body_limit(Some(&view)) {
            self.progress.response_body.limit_outcome = BodyLimitOutcome::Reject;
        }
        if !self.mark_flow(Phase::ResponseBody, error) {
            return false;
        }
        if !is_disruptive(&view)
            && self.progress.response_body.limit_outcome == BodyLimitOutcome::ProcessPartial
            && !self.emit_decision_event(&view, error)
        {
            return false;
        }
        self.handle_decision(&view, error) != Handled::Failed
    }

    /// C `handle_decision`: a non-disruptive decision is reported (with
    /// provenance, once its phase is complete); a disruptive one blocks the
    /// request, is reported and is terminal.
    fn handle_decision(&mut self, decision: &Decision<'_>, error: &mut Error) -> Handled {
        if !is_disruptive(decision) {
            let body = self.progress;
            let phase_complete = match decision.phase {
                Phase::RequestHeaders | Phase::ResponseHeaders => true,
                Phase::RequestBody => {
                    body.request_body.finished
                        && body.request_body.limit_outcome != BodyLimitOutcome::ProcessPartial
                }
                Phase::ResponseBody => body.response_body.finished,
                _ => false,
            };
            if !self.provenance.run_id.is_empty()
                && phase_complete
                && !self.emit_decision_event(decision, error)
            {
                return Handled::Failed;
            }
            return Handled::Continue;
        }
        self.request_blocked = true;
        if decision::is_body_limit(Some(decision)) {
            self.native_body_limit_status = decision.http_status;
        }
        if !self.emit_decision_event(decision, error) {
            return Handled::Failed;
        }
        // The disruptive decision already emitted the authoritative
        // terminal event; finish must not add a connector-error event.
        if self.contract().is_terminal() {
            self.terminal_event_emitted = true;
        }
        Handled::Terminal
    }

    // -- events ----------------------------------------------------------------

    /// C `replay_event_write_failure`.
    fn replay_event_write_failure(&self, error: &mut Error) -> bool {
        replay(self.chain.write_failed, error)
    }

    /// C `optional_safe_rule_context`: a completed, committed Safe-mode P4
    /// with a recorded rule decision and no failure. A mode flag alone never
    /// makes an event optional.
    fn optional_safe_rule_context(&self) -> bool {
        let contract = self.contract();
        let progress = &self.progress;
        self.phase4_mode() == Phase4Mode::Safe
            && contract.mode == Mode::Safe
            && self.chain.write_failed == ErrorCode::None
            && (progress.response_headers_sent || progress.response_body_started)
            && contract.response_committed
            && progress.response_body.finished
            && progress.response_headers_processed
            && self.native_body_limit_status == 0
            && contract.active_phase.is_none()
            && contract.last_completed_phase == Some(Phase::ResponseBody)
            && (contract.completed_phase_mask & PHASE_MASK_ALL) == PHASE_MASK_ALL
            && contract.error_class == ErrorClass::None
            && self.completion.finish_error == ErrorCode::None
            && matches!(
                contract.engine_decision,
                transaction_contract::DecisionKind::Block
                    | transaction_contract::DecisionKind::Redirect
                    | transaction_contract::DecisionKind::RateLimit
                    | transaction_contract::DecisionKind::Enforce
            )
            && rule_id::validate(&contract.rule_id)
    }

    /// C `optional_safe_rule_decision`: the late P4 rule decision the
    /// contract recorded.
    fn optional_safe_rule_decision(&self, decision: &Decision<'_>) -> bool {
        let contract = self.contract();
        self.optional_safe_rule_context()
            && decision.phase == Phase::ResponseBody
            && decision.status == Status::Blocked
            && decision.body_limit == 0
            && decision.disruptive == 1
            && decision.intervention.disruptive == 1
            && matches!(
                decision.kind,
                DecisionKind::Deny
                    | DecisionKind::Redirect
                    | DecisionKind::Drop
                    | DecisionKind::ConnectionAbort
            )
            && decision.rule_id.is_some_and(|rule| {
                bounded_text(Some(rule), MAX_RULE_ID_LENGTH, true)
                    && rule_id::validate(rule)
                    && rule == contract.rule_id
            })
            && transaction_contract::decision_kind_from_engine(Some(decision))
                == contract.engine_decision
    }

    /// C `emit_decision_event`.
    fn emit_decision_event(&mut self, decision: &Decision<'_>, error: &mut Error) -> bool {
        if self.chain.write_failed != ErrorCode::None {
            return self.replay_event_write_failure(error);
        }
        let runtime = self.runtime;
        let optional = self.optional_safe_rule_decision(decision);
        if optional {
            self.completion.optional_safe_rule = true;
        }
        if !runtime.has_event_file() {
            return true;
        }
        let configuration = &runtime.configuration;
        let metadata = &self.metadata;
        let mut event = if let Some(event) = decision::to_event(
            Some(decision),
            Some(&configuration.connector_name),
            Some(&metadata.transaction_id),
        ) {
            event
        } else {
            let partial = decision.phase == Phase::RequestBody
                && self.progress.request_body.limit_outcome == BodyLimitOutcome::ProcessPartial;
            if !partial && self.provenance.run_id.is_empty() {
                return true;
            }
            let mut event = Event::new();
            event.meta.connector = Some(&configuration.connector_name);
            event.meta.transaction_id = Some(&metadata.transaction_id);
            if partial {
                event.meta.message_id = Some(event::BODY_LIMIT);
                event.meta.message = Some(event::default_message(Some(event::BODY_LIMIT)));
                event.meta.level = Some(event::default_level(Some(event::BODY_LIMIT)));
            } else {
                event.meta.message_id = Some(TRANSACTION_PHASE);
                event.meta.message =
                    Some("Native transaction phase completed without a disruptive decision.");
                event.meta.level = Some("info");
            }
            event.decision.phase = decision.phase;
            event.decision.status = Status::Ok;
            event.decision.action = Some("allow");
            event.decision.requested_action = Some("allow");
            event
        };
        let Ok(mut sink) = runtime.events.lock() else {
            return fail(
                error,
                ErrorCode::Internal,
                "event synchronization failed",
                SOURCE,
            );
        };
        let timestamp = timestamp_now();
        event.meta.timestamp = Some(&timestamp);
        event.meta.event = if event.meta.message_id == Some(TRANSACTION_PHASE) {
            Some("phase_complete")
        } else {
            event.meta.message_id
        };
        event.meta.integration_mode = Some(&runtime.integration_mode);
        event.flags.truncated = i32::from(metadata.truncated);
        event.request.method = Some(&metadata.request_method);
        event.request.uri = Some(&metadata.request_uri);
        event.request.client_ip = Some(&metadata.request_client_ip);
        populate_event_body(
            &mut event,
            &self.progress,
            &metadata.response_content_type,
            decision,
        );
        populate_event_response_state(&mut event, &self.progress, metadata, &self.provenance);
        if decision.late_intervention != 0 || optional {
            event.flags.late_intervention = 1;
            event.flags.late_intervention_mode =
                phase4_mode_name(configuration.settings.phase4_mode);
        }
        emit_integrity_chained_event_locked(
            &mut sink,
            &configuration.limits,
            &mut self.chain,
            &mut event,
            "event sequence failed",
            optional,
            error,
        )
    }

    /// C `emit_contract_terminal_event`: the bounded, integrity-chained
    /// event of a contract-originated terminal outcome (once).
    fn emit_contract_terminal_event(&mut self, error: &mut Error) -> bool {
        if self.chain.write_failed != ErrorCode::None {
            return self.replay_event_write_failure(error);
        }
        if self.terminal_event_emitted {
            return true;
        }
        let runtime = self.runtime;
        if !runtime.has_event_file() {
            self.terminal_event_emitted = true;
            return true;
        }
        let contract = self.contract();
        let policy =
            transaction_contract::decision_policy(Some(contract), contract.engine_decision);
        let message_id = contract_terminal_message_id(contract);
        let message = event::default_message(Some(message_id));
        let engine_decision = contract.engine_decision;
        let body_limit = contract.error_class == ErrorClass::BodyLimit;
        let body_phase = contract_terminal_phase(contract);
        let rule = contract.rule_id.clone();
        let http_status = if body_limit {
            self.native_body_limit_status
        } else {
            contract_terminal_http_status(engine_decision)
        };
        let configuration = &runtime.configuration;
        let metadata = &self.metadata;
        let body_decision = Decision {
            phase: body_phase,
            ..Decision::new()
        };
        let timestamp = timestamp_now();
        let mut event = Event::new();
        event.meta.timestamp = Some(&timestamp);
        event.meta.message_id = Some(message_id);
        event.meta.message = Some(message);
        event.meta.event = Some(policy.event_type);
        event.meta.level = Some(event::default_level(Some(message_id)));
        event.meta.connector = Some(&configuration.connector_name);
        event.meta.integration_mode = Some(&runtime.integration_mode);
        event.meta.transaction_id = Some(&metadata.transaction_id);
        event.decision.phase = body_phase;
        // A fail-closed host action does not turn a technical failure into
        // a rule block; a body-limit rejection stays a policy outcome.
        event.decision.status = if body_limit {
            Status::Blocked
        } else {
            Status::Error
        };
        event.decision.action = Some(decision_action::name(policy.host_action));
        event.decision.requested_action = event.decision.action;
        event.decision.actual_action = Some("");
        event.decision.rule_id = Some(&rule);
        event.decision.reason = Some(message);
        event.http.http_status = http_status;
        event.http.http_reason_phrase = Some(http_status::reason_phrase(http_status));
        event.http.http_default_message = Some(http_status::default_message(http_status));
        event.flags.timeout_stage = (engine_decision
            == transaction_contract::DecisionKind::EngineTimeout)
            .then_some("transaction");
        let client = engine_decision == transaction_contract::DecisionKind::ClientCancel;
        let upstream = engine_decision == transaction_contract::DecisionKind::UpstreamDisconnect;
        event.flags.client_disconnected = i32::from(client);
        event.flags.upstream_disconnected = i32::from(upstream);
        event.flags.cancelled = i32::from(client || upstream);
        populate_event_body(
            &mut event,
            &self.progress,
            &metadata.response_content_type,
            &body_decision,
        );
        populate_event_response_state(&mut event, &self.progress, metadata, &self.provenance);
        let Ok(mut sink) = runtime.events.lock() else {
            return fail(
                error,
                ErrorCode::Internal,
                "event synchronization failed",
                SOURCE,
            );
        };
        let emitted = emit_integrity_chained_event_locked(
            &mut sink,
            &configuration.limits,
            &mut self.chain,
            &mut event,
            "terminal event sequence failed",
            false,
            error,
        );
        if emitted {
            self.terminal_event_emitted = true;
        }
        emitted
    }

    /// C `reserve_cleanup_event_sequence`: take the final sequence number
    /// before the flow is frozen (only for transactions with provenance).
    fn reserve_cleanup_event_sequence(&mut self, error: &mut Error) -> bool {
        if self.provenance.run_id.is_empty() || self.completion.cleanup_event_sequence != 0 {
            return true;
        }
        match self.chain.flow.next_sequence() {
            Ok(sequence) => {
                self.completion.cleanup_event_sequence = u64::from(sequence);
                true
            }
            Err(_) => fail(
                error,
                ErrorCode::Internal,
                "cleanup event sequence reservation failed",
                SOURCE,
            ),
        }
    }

    /// C `emit_cleanup_event`: after the native free and the contract
    /// cleanup, report the cleanup once (only with provenance).
    fn emit_cleanup_event(&mut self, error: &mut Error) -> bool {
        if self.provenance.run_id.is_empty() {
            return true;
        }
        if self.chain.write_failed != ErrorCode::None {
            return self.replay_event_write_failure(error);
        }
        if self.completion.cleanup_event_attempted {
            return true;
        }
        if !self.contract().cleanup_complete
            || self.native_started
            || self.completion.cleanup_event_sequence == 0
        {
            return fail(
                error,
                ErrorCode::Internal,
                "cleanup event requires completed native and contract cleanup",
                SOURCE,
            );
        }
        self.completion.cleanup_event_attempted = true;
        let runtime = self.runtime;
        if !runtime.has_event_file() {
            return true;
        }
        let optional = self.completion.optional_safe_rule
            && self.completion.finished
            && !self.native_started
            && self.contract().cleanup_complete
            && self.optional_safe_rule_context();
        let contract = self.contract();
        let engine_decision = contract.engine_decision;
        let clean = contract.error_class == ErrorClass::None;
        let reason = match engine_decision {
            transaction_contract::DecisionKind::ClientCancel => "client_cancel",
            transaction_contract::DecisionKind::UpstreamDisconnect => "upstream_disconnect",
            _ if !clean => "transaction_error",
            _ if !self.completion.finished => "incomplete",
            _ => "normal",
        };
        let rule = contract.rule_id.clone();
        let configuration = &runtime.configuration;
        let metadata = &self.metadata;
        let timestamp = timestamp_now();
        let mut event = Event::new();
        event.meta.timestamp = Some(&timestamp);
        event.meta.connector = Some(&configuration.connector_name);
        event.meta.integration_mode = Some(&runtime.integration_mode);
        event.meta.transaction_id = Some(&metadata.transaction_id);
        event.meta.message_id = Some("MSCONN_EVENT_TRANSACTION_CLEANUP");
        event.meta.event = Some("transaction_cleanup");
        event.meta.message = Some("Native transaction and contract cleanup completed.");
        event.meta.level = Some("info");
        event.decision.phase = Phase::Logging;
        event.decision.status = if clean { Status::Ok } else { Status::Error };
        event.decision.action = Some("none");
        event.decision.requested_action = Some("none");
        event.decision.reason = Some(reason);
        event.decision.rule_id = Some(&rule);
        event.flags.cleanup_reason = Some(reason);
        let client = engine_decision == transaction_contract::DecisionKind::ClientCancel;
        let upstream = engine_decision == transaction_contract::DecisionKind::UpstreamDisconnect;
        event.flags.client_disconnected = i32::from(client);
        event.flags.upstream_disconnected = i32::from(upstream);
        event.flags.cancelled = i32::from(client || upstream);
        populate_event_response_state(&mut event, &self.progress, metadata, &self.provenance);
        event.integrity.sequence = self.completion.cleanup_event_sequence;
        let Ok(mut sink) = runtime.events.lock() else {
            return fail(
                error,
                ErrorCode::Internal,
                "event synchronization failed",
                SOURCE,
            );
        };
        event.integrity.previous_hash = sink.previous_event_hash;
        event.integrity.event_hash = integrity_event::hash(Some(&event), sink.previous_event_hash);
        let written = write_transaction_event(
            &mut sink,
            &configuration.limits,
            &mut self.chain,
            &event,
            optional,
            error,
        );
        if written == EventWrite::Written {
            sink.previous_event_hash = event.integrity.event_hash;
        }
        written != EventWrite::Failed
    }

    // -- finish and cleanup ----------------------------------------------------

    /// C `prepare_transaction_finish`.
    fn prepare_finish(&self, error: &mut Error) -> FinishStart {
        if self.chain.write_failed != ErrorCode::None {
            self.replay_event_write_failure(error);
            return FinishStart::Failed;
        }
        if self.completion.finished {
            return FinishStart::AlreadyFinished;
        }
        if self.completion.finish_attempted {
            let code = if self.completion.finish_error == ErrorCode::None {
                ErrorCode::Internal
            } else {
                self.completion.finish_error
            };
            fail(error, code, "transaction finish previously failed", SOURCE);
            return FinishStart::Failed;
        }
        FinishStart::Proceed
    }

    /// C `msconnector_runtime_transaction_finish`.
    fn finish_inner(&mut self, error: &mut Error) -> bool {
        match self.prepare_finish(error) {
            FinishStart::Failed => return false,
            FinishStart::AlreadyFinished => return true,
            FinishStart::Proceed => {}
        }
        let streaming = self.defer_request_body_eos
            || self.runtime.configuration.body_policy.request_body_mode == BodyMode::Streaming;
        let unfinished = if self.native_started && !self.request_blocked {
            if streaming && !self.progress.request_body.finished {
                Some("streaming request body reached transaction finish without end-of-stream")
            } else if self.progress.response_headers_processed
                && !self.progress.response_body.finished
            {
                Some("response reached transaction finish without response-body end-of-stream")
            } else {
                None
            }
        } else {
            None
        };
        if let Some(message) = unfinished {
            self.contract_mut()
                .fail(ErrorClass::PhaseSequence, clock_now_ms());
            self.request_blocked = true;
            return self.emit_contract_terminal_event(error)
                && contract_error(error, Transition::SkippedPhase, Some(message));
        }
        if self.contract_mut().finish(clock_now_ms()) != Transition::Ok {
            return self.emit_contract_terminal_event(error)
                && contract_error(
                    error,
                    Transition::SkippedPhase,
                    Some("transaction finish requires P1 through P4 or a terminal decision"),
                );
        }
        if self.contract().status == ContractStatus::Terminal
            && !self.emit_contract_terminal_event(error)
        {
            return false;
        }
        self.finish_with_logging(error)
    }

    /// C `finish_transaction_with_logging`: the native logging phase, then
    /// the cleanup sequence is reserved and the flow frozen.
    fn finish_with_logging(&mut self, error: &mut Error) -> bool {
        self.completion.finish_attempted = true;
        if self.native_started && !self.modsecurity.process_logging(Some(error)) {
            self.completion.finish_error = if error.code == ErrorCode::None {
                ErrorCode::ModsecurityFailure
            } else {
                error.code
            };
            if self.contract().error_class == ErrorClass::None {
                let cause = if self.completion.finish_error == ErrorCode::ModsecurityFailure {
                    ErrorClass::InvalidEngineResponse
                } else {
                    ErrorClass::Connector
                };
                let contract = self.contract_mut();
                contract.fail(cause, clock_now_ms());
                contract.error_phase = Some(Phase::Logging);
            }
            // Best effort: the logging failure is what the caller sees.
            let mut terminal_error = Error::new(ErrorCode::None);
            self.emit_contract_terminal_event(&mut terminal_error);
            self.reserve_cleanup_event_sequence(&mut terminal_error);
            self.chain.flow.mark_immutable();
            return false;
        }
        if !self.reserve_cleanup_event_sequence(error) {
            return false;
        }
        self.chain.flow.mark_immutable();
        self.completion.finished = true;
        true
    }

    /// C `runtime_transaction_cleanup_checked`.
    fn cleanup_checked(&mut self, error: &mut Error) -> bool {
        if !self.finish_inner(error) {
            return false;
        }
        self.cleanup_native();
        let transition = self.contract_mut().cleanup(clock_now_ms());
        if transition != Transition::Ok {
            return contract_error(
                error,
                transition,
                Some("transaction cleanup did not complete"),
            );
        }
        self.emit_cleanup_event(error)
    }

    /// C `runtime_transaction_cleanup_best_effort`: every step runs even
    /// when an earlier one failed, and the errors are dropped as in C. It
    /// runs from [`Drop`], which has no error channel; a failure that
    /// matters to the audit trail is already visible as the missing or
    /// terminal event it caused.
    fn cleanup_best_effort(&mut self) {
        let mut ignored = Error::new(ErrorCode::None);
        if !self.completion.finish_attempted {
            self.finish_inner(&mut ignored);
        }
        if self.completion.cleanup_event_sequence == 0 && !self.chain.flow.is_immutable() {
            self.reserve_cleanup_event_sequence(&mut ignored);
        }
        self.cleanup_native();
        self.contract_mut().cleanup(clock_now_ms());
        self.emit_cleanup_event(&mut ignored);
    }

    /// Free the native transaction once.
    fn cleanup_native(&mut self) {
        if self.native_started {
            self.modsecurity.cleanup();
            self.native_started = false;
        }
    }
}

impl<'r, O: RuntimeOps + 'r> Drop for RuntimeTransaction<'r, O> {
    fn drop(&mut self) {
        if self.cleanup_owed {
            self.cleanup_owed = false;
            self.cleanup_best_effort();
        }
        wipe_contract(&mut self.contract);
        if self.modsecurity.bound_contract().is_some() {
            wipe_contract(self.modsecurity.contract_mut());
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

impl BeginOptions<'_> {
    const fn new(defer_request_body_eos: bool) -> Self {
        Self {
            defer_request_body_eos,
            provenance: None,
            run_id: None,
        }
    }
}

/// C `runtime_error` with source `runtime`, as a value.
fn runtime_error(code: ErrorCode, message: &str) -> Error {
    Error::with(code, message, SOURCE)
}

/// C `runtime_error`: set `error`, return failure.
fn fail(error: &mut Error, code: ErrorCode, message: &str, source: &str) -> bool {
    *error = Error::with(code, message, source);
    false
}

/// C `contract_error`: a phase-sequence error named after the transition
/// unless a message is given.
fn contract_error(error: &mut Error, transition: Transition, message: Option<&str>) -> bool {
    let message =
        message.unwrap_or_else(|| transaction_contract::transition_name(transition as i32));
    fail(
        error,
        ErrorCode::PhaseSequence,
        message,
        "transaction_contract",
    )
}

/// C `replay_event_write_failure` for a retained failure class.
fn replay(code: ErrorCode, error: &mut Error) -> bool {
    fail(error, code, error::default_message(code), SOURCE)
}

/// The public form of a C `int` result plus its error.
fn result(succeeded: bool, error: Error) -> Result<(), Error> {
    if succeeded {
        Ok(())
    } else {
        Err(error)
    }
}

/// `msconnector_decision_action_is_disruptive(..._from_decision(decision))`.
fn is_disruptive(decision: &Decision<'_>) -> bool {
    decision_action::is_disruptive(decision_action::from_decision(Some(decision)))
}

/// C `bounded_c_string`: a required value must be non-empty; every value
/// must end before `capacity` bytes and contain no NUL byte.
fn bounded_text(value: Option<&str>, capacity: usize, required: bool) -> bool {
    value.map_or(!required, |value| {
        value.len() < capacity && !value.contains('\0') && (!required || !value.is_empty())
    })
}

/// C `validate_request_input`.
fn validate_request_input(request: &Request<'_>) -> Result<(), Error> {
    let strings_bounded = bounded_text(request.method, METHOD_SIZE, true)
        && bounded_text(request.uri, URI_SIZE, true)
        && bounded_text(request.http_version, HTTP_VERSION_SIZE, false)
        && bounded_text(request.hostname, ADDRESS_SIZE, false)
        && bounded_text(request.client.address, ADDRESS_SIZE, true)
        && bounded_text(request.server.address, ADDRESS_SIZE, true);
    if !strings_bounded {
        return Err(runtime_error(
            ErrorCode::HostApiFailure,
            "request string metadata is missing or not bounded",
        ));
    }
    let valid_port = |port: i32| (0..=65_535).contains(&port);
    if !valid_port(request.client.port) || !valid_port(request.server.port) {
        return Err(runtime_error(
            ErrorCode::HostApiFailure,
            "request endpoint port is outside the valid range",
        ));
    }
    if request.body.is_missing_data() {
        return Err(runtime_error(
            ErrorCode::HostApiFailure,
            "request body data is required when body size is nonzero",
        ));
    }
    Ok(())
}

/// C `header_bytes`: name plus value bytes of every header, saturating.
fn header_bytes(request: &Request<'_>) -> usize {
    request.headers.iter().fold(0usize, |total, header| {
        total
            .saturating_add(header.name.len())
            .saturating_add(header.value.map_or(0, <[u8]>::len))
    })
}

/// C `valid_trusted_provenance_text`.
fn valid_trusted_provenance_text(value: &str) -> bool {
    !value.is_empty()
        && value.len() < PROVENANCE_TEXT_SIZE
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b':'))
}

/// C `safe_host_instance_component`: a non-empty token of ASCII
/// alphanumerics and `.:-_[]` (it leaves the runtime in correlation data).
fn safe_host_instance_component(value: &str) -> bool {
    !value.is_empty()
        && value.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b':' | b'-' | b'_' | b'[' | b']')
        })
}

/// C `contract_host_id_for_request` with a profile: `adapter` or
/// `adapter@address:port`, shorter than [`HOST_ID_SIZE`].
fn contract_host_id_for_request(profile: &Profile<'_>, request: &Request<'_>) -> Option<String> {
    let adapter_id = profile
        .host_adapter_id
        .filter(|id| safe_host_instance_component(id))?;
    let host_id = match request.server.address.filter(|address| !address.is_empty()) {
        None => adapter_id.to_owned(),
        Some(address) if safe_host_instance_component(address) => {
            format!("{adapter_id}@{address}:{}", request.server.port)
        }
        Some(_) => return None,
    };
    (host_id.len() < HOST_ID_SIZE).then_some(host_id)
}

/// C `event_escape_size`: the JSON-escaped size of one byte.
const fn event_escape_size(byte: u8) -> usize {
    match byte {
        b'"' | b'\\' | b'\n' | b'\r' | b'\t' => 2,
        0..=0x1f => 6,
        _ => 1,
    }
}

/// C `copy_event_metadata`: the longest prefix of `source` whose escaped
/// form fits a C field of `size` bytes (with its NUL), cut at a character
/// boundary, and whether the value was shortened.
fn bounded_event_text(source: Option<&str>, size: usize) -> (String, bool) {
    let Some(source) = source else {
        return (String::new(), false);
    };
    let mut escaped = 0usize;
    let mut end = 0usize;
    for byte in source.bytes() {
        let next = event_escape_size(byte);
        if end + 1 >= size || next > size - 1 - escaped {
            break;
        }
        escaped += next;
        end += 1;
    }
    while !source.is_char_boundary(end) {
        end -= 1;
    }
    (source[..end].to_owned(), end < source.len())
}

/// C `phase4_mode_name`.
const fn phase4_mode_name(mode: Phase4Mode) -> Option<&'static str> {
    match mode {
        Phase4Mode::Off => Some("off"),
        Phase4Mode::Safe => Some("safe"),
        Phase4Mode::Strict => Some("strict"),
        Phase4Mode::Unset => None,
    }
}

/// C `contract_terminal_message_id`.
fn contract_terminal_message_id(contract: &Contract) -> &'static str {
    if contract.error_class == ErrorClass::BodyLimit {
        return event::BODY_LIMIT;
    }
    match contract.engine_decision {
        transaction_contract::DecisionKind::EngineTimeout => event::ENGINE_TIMEOUT,
        transaction_contract::DecisionKind::EngineUnavailable => event::ENGINE_UNAVAILABLE,
        transaction_contract::DecisionKind::InvalidEngineResponse => event::INVALID_ENGINE_RESPONSE,
        transaction_contract::DecisionKind::ProtocolError => event::PROTOCOL_ERROR,
        transaction_contract::DecisionKind::ClientCancel => event::CLIENT_CANCEL,
        transaction_contract::DecisionKind::UpstreamDisconnect => event::UPSTREAM_DISCONNECT,
        _ => event::CONNECTOR_ERROR,
    }
}

/// C `contract_terminal_phase`: the error phase, else the active or last
/// completed business phase, else the connection phase.
fn contract_terminal_phase(contract: &Contract) -> Phase {
    let business = |phase: Option<Phase>| {
        phase.filter(|phase| {
            matches!(
                phase,
                Phase::RequestHeaders
                    | Phase::RequestBody
                    | Phase::ResponseHeaders
                    | Phase::ResponseBody
            )
        })
    };
    contract
        .error_phase
        .or_else(|| business(contract.active_phase))
        .or_else(|| business(contract.last_completed_phase))
        .unwrap_or(Phase::Connection)
}

/// C `contract_terminal_http_status` without a body-limit error.
const fn contract_terminal_http_status(kind: transaction_contract::DecisionKind) -> i32 {
    match kind {
        transaction_contract::DecisionKind::EngineTimeout => 504,
        transaction_contract::DecisionKind::EngineUnavailable => 503,
        transaction_contract::DecisionKind::ClientCancel
        | transaction_contract::DecisionKind::UpstreamDisconnect => 0,
        _ => crate::block_statuses::DEFAULT_ERROR_STATUS,
    }
}

/// C `populate_event_body`.
fn populate_event_body<'a>(
    event: &mut Event<'a>,
    progress: &Progress,
    response_content_type: &'a str,
    decision: &Decision<'_>,
) {
    let (body, limit_outcome) = if decision.phase == Phase::RequestBody {
        let body = progress.request_body;
        (body, body_policy::limit_outcome_name(body.limit_outcome))
    } else {
        event.body.content_type = Some(response_content_type);
        let reject = if decision::is_body_limit(Some(decision)) {
            "reject"
        } else {
            ""
        };
        (progress.response_body, reject)
    };
    event.body.bytes_seen = body.bytes_seen;
    event.body.bytes_inspected = body.bytes_inspected;
    event.body.limit_outcome = Some(limit_outcome);
    event.flags.body_truncated = i32::from(body.truncated);
}

/// C `populate_event_response_state`.
fn populate_event_response_state<'a>(
    event: &mut Event<'a>,
    progress: &Progress,
    metadata: &EventMetadata,
    provenance: &'a Provenance,
) {
    if !provenance.run_id.is_empty() {
        event.meta.run_id = Some(&provenance.run_id);
        if !provenance.transport_case_id.is_empty() {
            event.meta.transport_case_id = Some(&provenance.transport_case_id);
        }
        if !provenance.connection_id.is_empty() {
            event.protocol.connection_id = Some(&provenance.connection_id);
            event.protocol.connection_reused = i32::from(provenance.connection_reused);
        }
        // Successful native/contract end of stream, never socket EOF.
        let eos = if progress.response_headers_processed {
            progress.response_body.finished
        } else {
            progress.request_body.finished
        };
        event.flags.eos_seen = i32::from(eos);
    }
    event.flags.truncated = i32::from(metadata.truncated || event.flags.body_truncated != 0);
    let started = progress.response_headers_sent || progress.response_body_started;
    event.flags.response_started = i32::from(started);
    event.flags.response_committed = i32::from(started);
    event.flags.headers_sent = i32::from(progress.response_headers_sent);
    event.flags.body_started = i32::from(progress.response_body_started);
    if progress.response_original_status != 0 {
        event.http.original_http_status = progress.response_original_status;
        if event.http.visible_http_status == 0 {
            event.http.visible_http_status = progress.response_original_status;
        }
    }
}

/// C `emit_integrity_chained_event_locked`: sequence, chain hash, write;
/// the chain advances only for a written event. The caller holds the sink
/// lock.
fn emit_integrity_chained_event_locked(
    sink: &mut EventSink,
    limits: &ResourceLimits,
    chain: &mut EventChain,
    event: &mut Event<'_>,
    sequence_failure: &str,
    optional: bool,
    error: &mut Error,
) -> bool {
    let Ok(sequence) = chain.flow.next_sequence() else {
        return fail(error, ErrorCode::Internal, sequence_failure, SOURCE);
    };
    event.integrity.sequence = u64::from(sequence);
    event.integrity.previous_hash = sink.previous_event_hash;
    event.integrity.event_hash = integrity_event::hash(Some(event), sink.previous_event_hash);
    match write_transaction_event(sink, limits, chain, event, optional, error) {
        EventWrite::Failed => false,
        EventWrite::Written => {
            sink.previous_event_hash = event.integrity.event_hash;
            true
        }
        EventWrite::Dropped => true,
    }
}

/// C `write_transaction_event_jsonl`: a retained failure is replayed and
/// never replaced; an optional event drops I/O and size failures once
/// (diagnosed on standard error), any other failure is retained.
fn write_transaction_event(
    sink: &mut EventSink,
    limits: &ResourceLimits,
    chain: &mut EventChain,
    event: &Event<'_>,
    optional: bool,
    error: &mut Error,
) -> EventWrite {
    if chain.write_failed != ErrorCode::None {
        replay(chain.write_failed, error);
        return EventWrite::Failed;
    }
    if optional && chain.optional_event_error != ErrorCode::None {
        return EventWrite::Dropped;
    }
    match write_event_jsonl(sink, limits, event) {
        Ok(()) => EventWrite::Written,
        Err(write_error)
            if optional && matches!(write_error.code, ErrorCode::Io | ErrorCode::EventTooLarge) =>
        {
            chain.optional_event_error = write_error.code;
            eprintln!(
                "msconnector warning: optional late Safe event log failed: {}",
                error::default_message(write_error.code)
            );
            *error = Error::new(ErrorCode::None);
            EventWrite::Dropped
        }
        Err(write_error) => {
            chain.write_failed = if write_error.code == ErrorCode::None {
                ErrorCode::Internal
            } else {
                write_error.code
            };
            replay(chain.write_failed, error);
            EventWrite::Failed
        }
    }
}

/// C `write_event_jsonl`: serialize within `max_event_json_bytes` and
/// append the line to the event file.
fn write_event_jsonl(
    sink: &mut EventSink,
    limits: &ResourceLimits,
    event: &Event<'_>,
) -> Result<(), Error> {
    let Some(file) = sink.file.as_mut() else {
        return Err(runtime_error(
            ErrorCode::Internal,
            "runtime, event and event file are required",
        ));
    };
    let Some(size) = limits.max_event_json_bytes.checked_add(2) else {
        return Err(runtime_error(
            ErrorCode::EventTooLarge,
            "event buffer size overflow",
        ));
    };
    let mut json = vec![0u8; size];
    let outcome = event_jsonl::write_jsonl_line(Some(event), &mut json);
    if !outcome.complete {
        return Err(runtime_error(
            ErrorCode::EventTooLarge,
            if outcome.truncated {
                "event JSONL serialization was truncated or lossy"
            } else {
                "event JSONL serialization failed"
            },
        ));
    }
    let line = cbuf::c_str(&json);
    if line.last() != Some(&b'\n') {
        return Err(runtime_error(
            ErrorCode::EventTooLarge,
            "event JSONL serialization exceeded its configured limit",
        ));
    }
    dos_guard::check_event_json_size(line.len(), Some(limits))?;
    file.write_all(line)
        .map_err(|_| runtime_error(ErrorCode::Io, "event JSONL write failed"))
}

/// C `timestamp_now`: `%Y-%m-%dT%H:%M:%SZ` in UTC; empty when the clock
/// is before the epoch.
fn timestamp_now() -> String {
    let Ok(elapsed) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return String::new();
    };
    utc_timestamp(elapsed.as_secs())
}

/// `seconds` since the epoch as `%Y-%m-%dT%H:%M:%SZ`.
fn utc_timestamp(seconds: u64) -> String {
    let Ok(days) = i64::try_from(seconds / 86_400) else {
        return String::new();
    };
    let second_of_day = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        second_of_day / 3600,
        second_of_day % 3600 / 60,
        second_of_day % 60
    )
}

/// The proleptic Gregorian date of `days` since 1970-01-01 (Howard
/// Hinnant's `civil_from_days`).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days.saturating_add(719_468);
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Wipe the strings of a contract (C zeroes the whole transaction).
fn wipe_contract(contract: &mut Contract) {
    for value in [
        &mut contract.transaction_id,
        &mut contract.canonical_transaction_id,
        &mut contract.connector_id,
        &mut contract.host_id,
        &mut contract.request_method,
        &mut contract.request_uri,
        &mut contract.request_content_type,
        &mut contract.response_content_type,
        &mut contract.rule_id,
    ] {
        wipe(value);
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::cell::RefCell;
    use std::fs::{self, DirBuilder};
    use std::os::unix::fs::DirBuilderExt;
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::headers::Header;
    use crate::modsecurity_engine::{Callback, Ops};
    use crate::request::Endpoint;

    /// A private (0700) scratch directory, removed on drop.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(std::format!(
                "msc-runtime-transaction-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            DirBuilder::new()
                .mode(0o700)
                .create(&path)
                .expect("create scratch");
            Self(path)
        }

        fn path(&self, name: &str) -> String {
            self.0.join(name).to_str().expect("UTF-8 path").to_owned()
        }

        fn events(&self) -> Vec<String> {
            fs::read_to_string(self.path("events.jsonl"))
                .unwrap_or_default()
                .lines()
                .map(str::to_owned)
                .collect()
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            if let Err(error) = fs::remove_dir_all(&self.0) {
                eprintln!("cannot remove {}: {error}", self.0.display());
            }
        }
    }

    /// What a scripted engine callback does.
    #[derive(Clone, Copy, Debug)]
    enum Step {
        Fail,
        Block(&'static str),
        /// The native transaction claims to retain this many bytes.
        Retain(usize),
        /// The engine accepts only part of the appended body.
        Partial,
    }

    /// The native transaction of [`TxOps`].
    #[derive(Default)]
    struct Native {
        retained: usize,
        partial: bool,
    }

    /// A scripted native engine that records its calls.
    #[derive(Default)]
    struct TxOps {
        steps: RefCell<Vec<(Callback, Step)>>,
        calls: Rc<RefCell<Vec<String>>>,
    }

    impl TxOps {
        fn on(&self, callback: Callback, step: Step) {
            self.steps.borrow_mut().push((callback, step));
        }

        fn take(&self, callback: Callback, name: &str) -> Option<Step> {
            self.calls.borrow_mut().push(name.to_owned());
            let mut steps = self.steps.borrow_mut();
            let index = steps.iter().position(|(c, _)| *c == callback)?;
            Some(steps.remove(index).1)
        }

        fn decide(
            &self,
            callback: Callback,
            name: &str,
            phase: Phase,
            decision: Option<&mut OwnedDecision>,
            error: &mut Error,
        ) -> i32 {
            let step = self.take(callback, name);
            let decided = match step {
                Some(Step::Fail) => {
                    *error = Error::with(ErrorCode::ModsecurityFailure, "native failed", "test");
                    return 0;
                }
                Some(Step::Block(rule)) => Decision {
                    phase,
                    ..Decision::deny(403, Some(rule), Some("blocked"))
                },
                _ => Decision {
                    phase,
                    ..Decision::new()
                },
            };
            if let Some(decision) = decision {
                *decision = OwnedDecision::from(decided);
            }
            1
        }
    }

    impl Ops for TxOps {
        type RulesSet = ();
        type Transaction<'r>
            = Native
        where
            Self: 'r;

        fn provides(&self, _: Callback) -> bool {
            true
        }

        fn init(&mut self, _: &mut Error) -> i32 {
            1
        }

        fn create_rules_set(&mut self, _: &mut Error) -> Option<()> {
            Some(())
        }

        fn new_transaction<'r>(
            &'r self,
            (): &'r (),
            id: Option<&str>,
            _: &mut Error,
        ) -> Option<Native> {
            self.calls
                .borrow_mut()
                .push(std::format!("new {}", id.unwrap_or("-")));
            Some(Native::default())
        }

        fn free_transaction(&self, _: Native) {
            self.calls.borrow_mut().push("free".to_owned());
        }

        fn process_connection(
            &self,
            _: &mut Native,
            _: Option<&Request<'_>>,
            decision: Option<&mut OwnedDecision>,
            error: &mut Error,
        ) -> i32 {
            self.decide(
                Callback::ProcessConnection,
                "connection",
                Phase::Uri,
                decision,
                error,
            )
        }

        fn process_request_headers(
            &self,
            _: &mut Native,
            _: Option<&Request<'_>>,
            decision: Option<&mut OwnedDecision>,
            error: &mut Error,
        ) -> i32 {
            self.decide(
                Callback::ProcessRequestHeaders,
                "headers",
                Phase::RequestHeaders,
                decision,
                error,
            )
        }

        fn append_request_body(&self, native: &mut Native, data: &[u8], error: &mut Error) -> i32 {
            match self.take(Callback::AppendRequestBody, "append") {
                Some(Step::Fail) => {
                    *error = Error::with(ErrorCode::ModsecurityFailure, "append failed", "test");
                    0
                }
                Some(Step::Retain(retained)) => {
                    native.retained = retained;
                    1
                }
                Some(Step::Partial) => {
                    native.partial = true;
                    1
                }
                _ => {
                    native.retained += data.len();
                    1
                }
            }
        }

        fn finish_request_body(
            &self,
            _: &mut Native,
            decision: Option<&mut OwnedDecision>,
            error: &mut Error,
        ) -> i32 {
            self.decide(
                Callback::FinishRequestBody,
                "finish body",
                Phase::RequestBody,
                decision,
                error,
            )
        }

        fn process_logging(&self, _: &mut Native, error: &mut Error) -> i32 {
            match self.take(Callback::ProcessLogging, "logging") {
                Some(Step::Fail) => {
                    *error = Error::with(ErrorCode::ModsecurityFailure, "logging failed", "test");
                    0
                }
                _ => 1,
            }
        }
    }

    impl RuntimeOps for TxOps {
        fn rules_add_inline(&self, (): &mut (), _: &str) -> bool {
            true
        }

        fn rules_add_file(&self, (): &mut (), _: &str) -> bool {
            true
        }

        fn request_body_length(&self, native: &Native) -> usize {
            native.retained
        }

        fn request_partial_observed(&self, native: &Native) -> bool {
            native.partial
        }
    }

    const PROFILE: Profile<'static> = Profile {
        profile_id: 7,
        profile_name: Some("test"),
        connector_id: Some("test"),
        host_adapter_id: Some("adapter"),
        direct_phase_mask: PHASE_MASK_ALL,
        companion_phase_mask: 0,
        strict_post_commit_action: 0,
        private_default_binding: 0,
    };

    /// A runtime with `settings` (plus an event file), the [`PROFILE`] set
    /// when `profile`.
    fn runtime(scratch: &Scratch, settings: &str, profile: bool) -> Runtime<TxOps> {
        let config = scratch.path("runtime.conf");
        let events = scratch.path("events.jsonl");
        fs::write(&config, std::format!("{settings}\nevent_path={events}\n"))
            .expect("write config");
        let mut runtime =
            Runtime::create("test", &config, |_| TxOps::default()).expect("create runtime");
        if profile {
            assert!(runtime.set_transaction_profile(PROFILE));
        }
        runtime
    }

    const ENABLED: &str = "enabled=on\nrules_inline=SecRuleEngine On";

    fn ops(runtime: &Runtime<TxOps>) -> &TxOps {
        runtime.engine().expect("engine").ops()
    }

    fn request<'a>(headers: &'a [Header<'a>], body: &'a [u8]) -> Request<'a> {
        Request {
            method: Some("POST"),
            uri: Some("/submit?q=1"),
            http_version: Some("HTTP/1.1"),
            hostname: Some("example.test"),
            client: Endpoint {
                address: Some("192.0.2.1"),
                port: 40_000,
            },
            server: Endpoint {
                address: Some("192.0.2.2"),
                port: 8443,
            },
            headers,
            body: Bytes::Present(body),
        }
    }

    /// The raw JSON value of `key` in an event line.
    fn field<'l>(line: &'l str, key: &str) -> Option<&'l str> {
        let start = line.find(&std::format!("\"{key}\":"))? + key.len() + 3;
        let rest = &line[start..];
        let end = rest.find([',', '}']).unwrap_or(rest.len());
        Some(rest[..end].trim_matches('"'))
    }

    fn assert_chained(events: &[String]) {
        let mut previous = "0";
        for (index, line) in events.iter().enumerate() {
            assert_eq!(field(line, "previous_event_hash"), Some(previous), "{line}");
            assert_eq!(
                field(line, "sequence"),
                Some(&*(index + 1).to_string()),
                "{line}"
            );
            previous = field(line, "event_hash").expect("event hash");
        }
    }

    fn error_of(code: ErrorCode, message: &str, source: &str) -> Error {
        Error::with(code, message, source)
    }

    #[test]
    fn begin_requires_a_profile() {
        let scratch = Scratch::new();
        let runtime = runtime(&scratch, ENABLED, false);
        let mut decision = OwnedDecision::from(Decision::deny(403, None, None));
        let error = runtime
            .transaction_begin(&request(&[], b""), None, &mut decision)
            .err()
            .expect("refused");
        assert_eq!(
            error,
            error_of(
                ErrorCode::UnsupportedCapability,
                "integration mode has no canonical transaction-contract profile",
                "transaction_contract",
            )
        );
        assert_eq!(decision, OwnedDecision::new());
        // The refused begin still consumed a transaction number.
        let mut runtime = runtime;
        assert!(!runtime.set_transaction_profile(PROFILE));
    }

    #[test]
    fn invalid_requests_are_refused() {
        let scratch = Scratch::new();
        let runtime = runtime(
            &scratch,
            "enabled=on\nrules_inline=x\ndefault_error_status=503",
            true,
        );
        let decision = RefCell::new(OwnedDecision::new());
        let begin = |request: &Request<'_>| {
            runtime
                .transaction_begin(request, None, &mut decision.borrow_mut())
                .err()
                .expect("refused")
        };
        let missing = Request {
            method: None,
            ..request(&[], b"")
        };
        let not_bounded = "request string metadata is missing or not bounded";
        assert_eq!(
            begin(&missing),
            error_of(ErrorCode::HostApiFailure, not_bounded, "runtime")
        );
        let nul = Request {
            uri: Some("/a\0b"),
            ..request(&[], b"")
        };
        assert_eq!(begin(&nul).message.as_deref(), Some(not_bounded));
        let empty_client = Request {
            client: Endpoint {
                address: Some(""),
                port: 1,
            },
            ..request(&[], b"")
        };
        assert_eq!(begin(&empty_client).message.as_deref(), Some(not_bounded));
        let port = Request {
            server: Endpoint {
                address: Some("192.0.2.2"),
                port: 65_536,
            },
            ..request(&[], b"")
        };
        assert_eq!(
            begin(&port).message.as_deref(),
            Some("request endpoint port is outside the valid range")
        );
        let body = Request {
            body: Bytes::Null(3),
            ..request(&[], b"")
        };
        assert_eq!(
            begin(&body).message.as_deref(),
            Some("request body data is required when body size is nonzero")
        );
        let decided = decision.borrow().clone();
        let view = decided.view();
        assert_eq!(view.kind, DecisionKind::Error);
        assert_eq!(view.http_status, 503);
        assert_eq!(
            view.reason,
            Some("request body data is required when body size is nonzero")
        );
        let host = Request {
            server: Endpoint {
                address: Some("bad host"),
                port: 1,
            },
            ..request(&[], b"")
        };
        assert_eq!(
            begin(&host),
            error_of(
                ErrorCode::HostApiFailure,
                "host instance ID is invalid or exceeds the canonical bound",
                "runtime",
            )
        );
        assert!(scratch.events().is_empty());
    }

    #[test]
    fn trusted_identities_are_validated() {
        let scratch = Scratch::new();
        let runtime = runtime(&scratch, ENABLED, true);
        let mut decision = OwnedDecision::from(Decision::deny(403, None, None));
        let bad = TrustedProvenance {
            run_id: "run 1",
            transport_case_id: "case",
            connection_id: "conn",
            connection_reused: false,
        };
        let error = runtime
            .transaction_begin_with_trusted_provenance(
                &request(&[], b""),
                None,
                &bad,
                &mut decision,
            )
            .err()
            .expect("refused");
        assert_eq!(
            error,
            error_of(
                ErrorCode::Internal,
                "invalid trusted transport provenance",
                "runtime"
            )
        );
        assert_eq!(decision, OwnedDecision::new());
        let long = "r".repeat(PROVENANCE_TEXT_SIZE);
        let error = runtime
            .transaction_begin_request_stream_with_trusted_run_id(
                &request(&[], b""),
                None,
                &long,
                &mut decision,
            )
            .err()
            .expect("refused");
        assert_eq!(
            error.message.as_deref(),
            Some("invalid trusted run identity")
        );
        let longest = "r".repeat(PROVENANCE_TEXT_SIZE - 1);
        let transaction = runtime.transaction_begin_request_stream_with_trusted_run_id(
            &request(&[], b""),
            None,
            &longest,
            &mut decision,
        );
        assert!(transaction.is_ok());
    }

    #[test]
    fn a_block_is_terminal_and_finalizes() {
        let scratch = Scratch::new();
        let runtime = runtime(&scratch, ENABLED, true);
        ops(&runtime).on(Callback::ProcessConnection, Step::Block("942100"));
        let mut decision = OwnedDecision::new();
        let headers = [Header {
            name: b"x-request-id",
            value: Some(b"req-1"),
        }];
        let transaction = runtime
            .transaction_begin(&request(&headers, b"body"), None, &mut decision)
            .expect("begin");
        assert_eq!(transaction.transaction_id(), "req-1");
        let view = decision.view();
        assert_eq!(
            (view.kind, view.rule_id),
            (DecisionKind::Deny, Some("942100"))
        );
        let events = scratch.events();
        assert_eq!(events.len(), 1);
        // Without a host observation the canonical view reports a rule
        // block as an engine decision.
        assert_eq!(
            field(&events[0], "message_id"),
            Some(crate::event_protocol::ENGINE_DECISION)
        );
        assert_eq!(field(&events[0], "event"), Some("engine_decision"));
        assert_eq!(field(&events[0], "rule_id"), Some("942100"));
        assert_eq!(field(&events[0], "transaction_id"), Some("req-1"));
        assert_eq!(field(&events[0], "timestamp").map(str::len), Some(20));
        let snapshot = transaction.finalize_and_snapshot().expect("finalize");
        assert!(snapshot.finished);
        assert_eq!(snapshot.contract.status, ContractStatus::Cleaned);
        assert_eq!(
            snapshot.contract.engine_decision,
            transaction_contract::DecisionKind::Block
        );
        assert_eq!(
            *ops(&runtime).calls.borrow(),
            ["new req-1", "connection", "logging", "free"]
        );
        // Without provenance there is no cleanup event.
        assert_eq!(scratch.events().len(), 1);
        assert_chained(&scratch.events());
    }

    #[test]
    fn buffered_allow_needs_the_response_phases() {
        let scratch = Scratch::new();
        let runtime = runtime(&scratch, ENABLED, true);
        let mut decision = OwnedDecision::from(Decision::deny(403, None, None));
        let mut transaction = runtime
            .transaction_begin(&request(&[], b"abc"), Some("host-7"), &mut decision)
            .expect("begin");
        assert_eq!(transaction.transaction_id(), "host-7");
        assert_eq!(decision.view().kind, DecisionKind::Allow);
        let progress = transaction.request_body_progress();
        assert_eq!(
            (
                progress.bytes_seen,
                progress.bytes_retained,
                progress.finished
            ),
            (3, 3, true)
        );
        assert_eq!(progress.bytes_inspected, 0);
        let error = transaction.finish().err().expect("incomplete");
        assert_eq!(
            error,
            error_of(
                ErrorCode::PhaseSequence,
                "transaction finish requires P1 through P4 or a terminal decision",
                "transaction_contract",
            )
        );
        // The failed finish made the contract terminal; a second finish
        // completes it, as in C.
        assert!(transaction.finish().is_ok());
        assert!(transaction.finish().is_ok());
        let events = scratch.events();
        assert_eq!(events.len(), 1);
        assert_eq!(field(&events[0], "status"), Some("error"));
        drop(transaction);
        assert_eq!(
            *ops(&runtime).calls.borrow(),
            [
                "new host-7",
                "connection",
                "headers",
                "append",
                "finish body",
                "logging",
                "free"
            ]
        );
    }

    #[test]
    fn streaming_counts_chunks_and_finalizes_once() {
        let scratch = Scratch::new();
        let runtime = runtime(&scratch, ENABLED, true);
        let mut decision = OwnedDecision::new();
        let mut transaction = runtime
            .transaction_begin_request_stream(&request(&[], b"ab"), None, &mut decision)
            .expect("begin");
        assert_eq!(transaction.transaction_id(), "test-1");
        assert!(transaction.append_request_body_chunk(b"").is_ok());
        assert!(transaction.append_request_body_chunk(b"cde").is_ok());
        assert_eq!(transaction.request_body_progress().bytes_seen, 5);
        assert!(!transaction.request_body_progress().finished);
        assert!(transaction.finish_request_body(&mut decision).is_ok());
        let progress = transaction.request_body_progress();
        assert_eq!((progress.bytes_retained, progress.finished), (5, true));
        assert_eq!(
            transaction.append_request_body_chunk(b"x").err(),
            Some(error_of(
                ErrorCode::Internal,
                "request body append after finalization is not allowed",
                "runtime",
            ))
        );
        assert_eq!(
            transaction.finish_request_body(&mut decision).err(),
            Some(error_of(
                ErrorCode::Internal,
                "request body may only be finalized once",
                "runtime",
            ))
        );
        assert_eq!(
            transaction.response_body_progress(),
            BodyProgress::default()
        );
    }

    #[test]
    fn an_unfinished_stream_reports_terminal_and_cleanup_events() {
        let scratch = Scratch::new();
        let runtime = runtime(&scratch, ENABLED, true);
        let mut decision = OwnedDecision::new();
        let provenance = TrustedProvenance {
            run_id: "run-1",
            transport_case_id: "case.1",
            connection_id: "conn:1",
            connection_reused: true,
        };
        let mut transaction = runtime
            .transaction_begin_request_stream_with_trusted_provenance(
                &request(&[], b"ab"),
                None,
                &provenance,
                &mut decision,
            )
            .expect("begin");
        let error = transaction.finish().err().expect("no end of stream");
        assert_eq!(
            error.message.as_deref(),
            Some("streaming request body reached transaction finish without end-of-stream")
        );
        drop(transaction);
        let events = scratch.events();
        // P1 phase event, terminal event, cleanup event.
        assert_eq!(events.len(), 3, "{events:?}");
        assert_eq!(field(&events[0], "event"), Some("phase_complete"));
        assert_eq!(field(&events[0], "run_id"), Some("run-1"));
        assert_eq!(field(&events[0], "connection_reused"), Some("true"));
        // A phase-sequence failure is a protocol error of the contract.
        assert_eq!(field(&events[1], "message_id"), Some(event::PROTOCOL_ERROR));
        assert_eq!(
            field(&events[2], "message_id"),
            Some("MSCONN_EVENT_TRANSACTION_CLEANUP")
        );
        assert_eq!(
            field(&events[2], "cleanup_reason"),
            Some("transaction_error")
        );
        assert_chained(&events);
    }

    #[test]
    fn native_over_retention_fails_closed() {
        let scratch = Scratch::new();
        let runtime = runtime(&scratch, ENABLED, true);
        ops(&runtime).on(Callback::AppendRequestBody, Step::Retain(10));
        let mut decision = OwnedDecision::new();
        let error = runtime
            .transaction_begin(&request(&[], b"abc"), None, &mut decision)
            .err()
            .expect("refused");
        assert_eq!(
            error,
            error_of(
                ErrorCode::ModsecurityFailure,
                "native request body length exceeds offered bytes",
                "libmodsecurity",
            )
        );
        // The aborted begin still ran the native logging and free.
        let calls = ops(&runtime).calls.borrow().clone();
        assert_eq!(calls.last().map(String::as_str), Some("free"));
        assert_eq!(scratch.events().len(), 1);
    }

    #[test]
    fn a_partial_body_is_reported() {
        let scratch = Scratch::new();
        let runtime = runtime(&scratch, ENABLED, true);
        ops(&runtime).on(Callback::AppendRequestBody, Step::Partial);
        let mut decision = OwnedDecision::new();
        let transaction = runtime
            .transaction_begin(&request(&[], b"abcd"), None, &mut decision)
            .expect("begin");
        let progress = transaction.request_body_progress();
        assert_eq!(progress.limit_outcome, BodyLimitOutcome::ProcessPartial);
        assert!(progress.truncated);
        let events = scratch.events();
        assert_eq!(events.len(), 1);
        assert_eq!(field(&events[0], "message_id"), Some(event::BODY_LIMIT));
        assert_eq!(
            field(&events[0], "body_limit_outcome"),
            Some("process_partial")
        );
        assert_eq!(field(&events[0], "body_bytes_seen"), Some("4"));
    }

    #[test]
    fn engine_failures_end_the_begin() {
        let scratch = Scratch::new();
        let runtime = runtime(&scratch, ENABLED, true);
        ops(&runtime).on(Callback::ProcessRequestHeaders, Step::Fail);
        let mut decision = OwnedDecision::new();
        let error = runtime
            .transaction_begin(&request(&[], b""), None, &mut decision)
            .err()
            .expect("refused");
        assert_eq!(
            error,
            error_of(ErrorCode::ModsecurityFailure, "native failed", "test")
        );
        ops(&runtime).on(Callback::ProcessLogging, Step::Fail);
        ops(&runtime).on(Callback::ProcessConnection, Step::Block("1"));
        let mut transaction = runtime
            .transaction_begin(&request(&[], b""), None, &mut decision)
            .expect("begin");
        assert_eq!(
            transaction.finish().err(),
            Some(error_of(
                ErrorCode::ModsecurityFailure,
                "logging failed",
                "test"
            ))
        );
        assert_eq!(
            transaction.finish().err(),
            Some(error_of(
                ErrorCode::ModsecurityFailure,
                "transaction finish previously failed",
                "runtime",
            ))
        );
    }

    #[test]
    fn a_disabled_runtime_keeps_the_contract() {
        let scratch = Scratch::new();
        let runtime = runtime(&scratch, "enabled=off", true);
        let mut decision = OwnedDecision::new();
        let mut transaction = runtime
            .transaction_begin(&request(&[], b"xy"), None, &mut decision)
            .expect("begin");
        assert_eq!(transaction.request_body_progress().bytes_seen, 2);
        assert_eq!(transaction.request_body_progress().bytes_retained, 0);
        let snapshot = transaction.snapshot();
        assert_eq!(
            snapshot.contract.completed_phase_mask,
            transaction_contract::PHASE_MASK_P1 | transaction_contract::PHASE_MASK_P2
        );
        assert!(transaction.finish().is_err());
        assert!(!runtime.has_event_file());
    }

    #[test]
    fn a_failed_event_write_is_replayed() {
        let scratch = Scratch::new();
        let runtime = runtime(
            &scratch,
            "enabled=on\nrules_inline=x\nmax_event_json_bytes=64",
            true,
        );
        ops(&runtime).on(Callback::ProcessConnection, Step::Block("942100"));
        let mut decision = OwnedDecision::new();
        let error = runtime
            .transaction_begin(&request(&[], b""), None, &mut decision)
            .err()
            .expect("event too large");
        assert_eq!(
            error,
            error_of(
                ErrorCode::EventTooLarge,
                error::default_message(ErrorCode::EventTooLarge),
                "runtime",
            )
        );
        assert!(scratch.events().is_empty());
    }

    #[test]
    fn timestamps_are_utc() {
        assert_eq!(utc_timestamp(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc_timestamp(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(utc_timestamp(1_735_689_599), "2024-12-31T23:59:59Z");
        assert_eq!(utc_timestamp(4_102_444_800), "2100-01-01T00:00:00Z");
        assert_eq!(timestamp_now().len(), 20);
    }

    #[test]
    fn event_text_fits_its_escaped_field() {
        assert_eq!(bounded_event_text(None, 8), (String::new(), false));
        assert_eq!(
            bounded_event_text(Some("abcdefg"), 8),
            ("abcdefg".to_owned(), false)
        );
        assert_eq!(
            bounded_event_text(Some("abcdefgh"), 8),
            ("abcdefg".to_owned(), true)
        );
        // A quote costs two bytes, a control byte six.
        assert_eq!(
            bounded_event_text(Some("ab\"cdef"), 8),
            ("ab\"cde".to_owned(), true)
        );
        assert_eq!(
            bounded_event_text(Some("a\u{1}b"), 8),
            ("a\u{1}".to_owned(), true)
        );
        // A cut never splits a character.
        assert_eq!(
            bounded_event_text(Some("abcdefä"), 8),
            ("abcdef".to_owned(), true)
        );
        assert_eq!(
            bounded_event_text(Some("abcdeä"), 8),
            ("abcdeä".to_owned(), false)
        );
    }

    #[test]
    fn host_ids_are_safe_and_bounded() {
        let mut request = request(&[], b"");
        assert_eq!(
            contract_host_id_for_request(&PROFILE, &request).as_deref(),
            Some("adapter@192.0.2.2:8443")
        );
        request.server.address = Some("[2001:db8::1]");
        assert_eq!(
            contract_host_id_for_request(&PROFILE, &request).as_deref(),
            Some("adapter@[2001:db8::1]:8443")
        );
        request.server.address = None;
        assert_eq!(
            contract_host_id_for_request(&PROFILE, &request).as_deref(),
            Some("adapter")
        );
        request.server.address = Some("a/b");
        assert_eq!(contract_host_id_for_request(&PROFILE, &request), None);
        let long = "h".repeat(HOST_ID_SIZE);
        request.server.address = Some(&long);
        assert_eq!(contract_host_id_for_request(&PROFILE, &request), None);
        let unsafe_adapter = Profile {
            host_adapter_id: Some("adapter one"),
            ..PROFILE
        };
        request.server.address = None;
        assert_eq!(
            contract_host_id_for_request(&unsafe_adapter, &request),
            None
        );
    }
}
