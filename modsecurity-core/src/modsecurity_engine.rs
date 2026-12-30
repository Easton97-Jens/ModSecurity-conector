// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/modsecurity_engine.c` and
//! `common/include/msconnector/modsecurity_engine.h`.
//!
//! The engine wrapper drives a native WAF engine through a table of
//! callbacks and keeps every call inside the canonical P1–P4 transaction
//! contract: a phase begins in the contract, the callback runs, the phase
//! completes and the engine decision is recorded. A failing callback fails
//! the contract with the matching error class.
//!
//! Mapping decisions:
//! - The C callback table (`msconnector_modsecurity_engine_ops`, callbacks
//!   plus `userdata`) becomes the [`Ops`] trait; the opaque `rules_set` and
//!   native transaction pointers become its associated types. A native
//!   transaction borrows the ops and the rule set
//!   ([`Ops::Transaction`]), as libModSecurity transactions do.
//! - A C NULL callback is a callback for which [`Ops::provides`] answers
//!   `false`; the wrapper checks it at the same point as C and never calls
//!   it. The trait's default bodies are only reached when an
//!   implementation claims a callback without overriding it; they fail
//!   (`0`, no handle).
//! - Engine-wide callbacks take `&mut self`, per-transaction callbacks
//!   `&self` (an implementation that changes state there needs interior
//!   mutability). A [`Transaction`] borrows its [`Engine`], so rules cannot
//!   be replaced and the engine cannot be cleaned up while a transaction is
//!   alive — C allows both and leaves the transaction with dangling native
//!   pointers.
//! - The owner-owned contract C binds by pointer is moved into the
//!   transaction ([`Transaction::bind_contract`]) and read back through
//!   [`Transaction::contract`]; while bound it is the only P1–P4 state the
//!   wrapper changes, as in C.
//! - Decisions cross the callback boundary as an [`OwnedDecision`]: C
//!   points rule id, reason and redirect target into buffers of the native
//!   transaction, which a borrowed [`Decision`] filled by the native engine
//!   could not outlive. The wrapper reads the copy back through
//!   [`OwnedDecision::view`].
//! - Callbacks still return the C `int`, so the "undocumented result"
//!   check (anything but `0` and `1`) stays reachable. Nullable C
//!   arguments are `Option`s; the body data of an append is a slice, so
//!   C's "body data is required when size is nonzero" has no counterpart.
//!   A C NULL engine, transaction or callback table has no counterpart.
//! - A native rule set or transaction that C would drop without a
//!   `destroy`/`free` callback (leaking it) is dropped normally here.
//! - Contract timestamps come from [`clock_now_ms`], which reads
//!   `CLOCK_MONOTONIC` like C's `engine_contract_now_ms`. C passes `0` for
//!   a failed read and the contract falls back to its own clock, which then
//!   answers `1`; [`clock_now_ms`] answers `1` directly.

use crate::decision::{self, Decision, OwnedDecision};
use crate::error::{Error, ErrorCode};
use crate::phase::Phase;
use crate::request::Request;
use crate::response::Response;
use crate::transaction_contract::{
    clock_now_ms, decision_kind_from_engine, Contract, ErrorClass, Transition,
};
use crate::transaction_state::State;

/// The C error source of every error this module sets.
pub const SOURCE: &str = "modsecurity_engine";

/// One callback of `msconnector_modsecurity_engine_ops`, for
/// [`Ops::provides`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Callback {
    /// `init`
    Init,
    /// `cleanup`
    Cleanup,
    /// `create_rules_set`
    CreateRulesSet,
    /// `destroy_rules_set`
    DestroyRulesSet,
    /// `new_transaction`
    NewTransaction,
    /// `free_transaction`
    FreeTransaction,
    /// `process_connection`
    ProcessConnection,
    /// `process_request_headers`
    ProcessRequestHeaders,
    /// `process_request_body`
    ProcessRequestBody,
    /// `append_request_body`
    AppendRequestBody,
    /// `finish_request_body`
    FinishRequestBody,
    /// `process_response_headers`
    ProcessResponseHeaders,
    /// `process_response_body`
    ProcessResponseBody,
    /// `append_response_body`
    AppendResponseBody,
    /// `finish_response_body`
    FinishResponseBody,
    /// `process_logging`
    ProcessLogging,
}

/// `msconnector_modsecurity_engine_ops`: the native engine behind an
/// [`Engine`].
///
/// Integer callbacks return exactly `1` on success and `0` on failure; any
/// other value is an engine failure. Streaming body callbacks borrow the
/// data only for the call; `finish_*_body` is the end-of-stream boundary at
/// which the engine may evaluate phase 2 or 4.
pub trait Ops {
    /// The native rule set (C `void *rules_set`).
    type RulesSet;
    /// The native transaction (C `void *native_transaction`); it may borrow
    /// the ops and the rule set it was created from.
    type Transaction<'r>
    where
        Self: 'r;

    /// Whether the callback exists (a C non-NULL callback pointer).
    fn provides(&self, callback: Callback) -> bool;

    /// C `init`.
    fn init(&mut self, error: &mut Error) -> i32 {
        let _ = error;
        0
    }

    /// C `cleanup`.
    fn cleanup(&mut self) {}

    /// C `create_rules_set`; `None` is a failure (the callback sets
    /// `error`).
    fn create_rules_set(&mut self, error: &mut Error) -> Option<Self::RulesSet> {
        let _ = error;
        None
    }

    /// C `destroy_rules_set`.
    fn destroy_rules_set(&mut self, rules_set: Self::RulesSet) {
        drop(rules_set);
    }

    /// C `new_transaction`; `None` is a failure (the callback sets
    /// `error`).
    fn new_transaction<'r>(
        &'r self,
        rules_set: &'r Self::RulesSet,
        transaction_id: Option<&str>,
        error: &mut Error,
    ) -> Option<Self::Transaction<'r>> {
        let _ = (rules_set, transaction_id, error);
        None
    }

    /// C `free_transaction`.
    fn free_transaction(&self, transaction: Self::Transaction<'_>) {
        drop(transaction);
    }

    /// C `process_connection`.
    fn process_connection(
        &self,
        transaction: &mut Self::Transaction<'_>,
        request: Option<&Request<'_>>,
        decision: Option<&mut OwnedDecision>,
        error: &mut Error,
    ) -> i32 {
        let _ = (transaction, request, decision, error);
        0
    }

    /// C `process_request_headers`.
    fn process_request_headers(
        &self,
        transaction: &mut Self::Transaction<'_>,
        request: Option<&Request<'_>>,
        decision: Option<&mut OwnedDecision>,
        error: &mut Error,
    ) -> i32 {
        let _ = (transaction, request, decision, error);
        0
    }

    /// C `process_request_body` (buffered adapters).
    fn process_request_body(
        &self,
        transaction: &mut Self::Transaction<'_>,
        request: Option<&Request<'_>>,
        decision: Option<&mut OwnedDecision>,
        error: &mut Error,
    ) -> i32 {
        let _ = (transaction, request, decision, error);
        0
    }

    /// C `append_request_body`.
    fn append_request_body(
        &self,
        transaction: &mut Self::Transaction<'_>,
        data: &[u8],
        error: &mut Error,
    ) -> i32 {
        let _ = (transaction, data, error);
        0
    }

    /// C `finish_request_body`.
    fn finish_request_body(
        &self,
        transaction: &mut Self::Transaction<'_>,
        decision: Option<&mut OwnedDecision>,
        error: &mut Error,
    ) -> i32 {
        let _ = (transaction, decision, error);
        0
    }

    /// C `process_response_headers`.
    fn process_response_headers(
        &self,
        transaction: &mut Self::Transaction<'_>,
        response: Option<&Response<'_>>,
        decision: Option<&mut OwnedDecision>,
        error: &mut Error,
    ) -> i32 {
        let _ = (transaction, response, decision, error);
        0
    }

    /// C `process_response_body` (buffered adapters).
    fn process_response_body(
        &self,
        transaction: &mut Self::Transaction<'_>,
        response: Option<&Response<'_>>,
        decision: Option<&mut OwnedDecision>,
        error: &mut Error,
    ) -> i32 {
        let _ = (transaction, response, decision, error);
        0
    }

    /// C `append_response_body`.
    fn append_response_body(
        &self,
        transaction: &mut Self::Transaction<'_>,
        data: &[u8],
        error: &mut Error,
    ) -> i32 {
        let _ = (transaction, data, error);
        0
    }

    /// C `finish_response_body`.
    fn finish_response_body(
        &self,
        transaction: &mut Self::Transaction<'_>,
        decision: Option<&mut OwnedDecision>,
        error: &mut Error,
    ) -> i32 {
        let _ = (transaction, decision, error);
        0
    }

    /// C `process_logging`.
    fn process_logging(&self, transaction: &mut Self::Transaction<'_>, error: &mut Error) -> i32 {
        let _ = (transaction, error);
        0
    }
}

/// C `fail_error`: set the error and fail.
fn fail(error: &mut Error, code: ErrorCode, message: &str) -> bool {
    *error = Error::with(code, message, SOURCE);
    false
}

/// C `operation_succeeded`: `1` succeeds, `0` fails, anything else is an
/// engine failure.
fn operation_succeeded(result: i32, error: &mut Error) -> bool {
    if result != 0 && result != 1 {
        return fail(
            error,
            ErrorCode::ModsecurityFailure,
            "engine callback returned an undocumented result",
        );
    }
    result == 1
}

/// C `is_business_phase`: P1–P4.
const fn is_business_phase(phase: Phase) -> bool {
    matches!(
        phase,
        Phase::RequestHeaders | Phase::RequestBody | Phase::ResponseHeaders | Phase::ResponseBody
    )
}

/// The contract error class for a failed callback's error (C
/// `fail_contract_from_error`).
const fn error_class_of(code: ErrorCode) -> ErrorClass {
    match code {
        // A failed engine API call is not a rule block, a body-limit
        // rejection or a host I/O failure.
        ErrorCode::ModsecurityFailure => ErrorClass::InvalidEngineResponse,
        ErrorCode::Timeout => ErrorClass::EngineTimeout,
        ErrorCode::RuntimeUnavailable => ErrorClass::EngineUnavailable,
        ErrorCode::BodyTooLarge => ErrorClass::BodyLimit,
        ErrorCode::EventTooLarge | ErrorCode::LogMessageTooLarge => ErrorClass::EventLimit,
        ErrorCode::HeaderTooLarge | ErrorCode::Protocol => ErrorClass::Protocol,
        ErrorCode::PhaseSequence => ErrorClass::PhaseSequence,
        _ => ErrorClass::Connector,
    }
}

/// `msconnector_modsecurity_engine`: the callbacks, the current rule set
/// and whether [`Engine::start`] succeeded.
pub struct Engine<O: Ops> {
    ops: O,
    rules_set: Option<O::RulesSet>,
    initialized: bool,
}

impl<O: Ops> Engine<O> {
    /// `msconnector_modsecurity_engine_init`: not started, no rule set.
    #[must_use]
    pub const fn new(ops: O) -> Self {
        Self {
            ops,
            rules_set: None,
            initialized: false,
        }
    }

    /// The callbacks.
    #[must_use]
    pub const fn ops(&self) -> &O {
        &self.ops
    }

    /// The callbacks, mutable.
    pub fn ops_mut(&mut self) -> &mut O {
        &mut self.ops
    }

    /// The current rule set.
    #[must_use]
    pub const fn rules_set(&self) -> Option<&O::RulesSet> {
        self.rules_set.as_ref()
    }

    /// The callbacks and the current rule set, mutable, for loading rules
    /// into it (C passes `engine.rules_set` to the rule loader). No C
    /// counterpart.
    pub fn ops_and_rules_set_mut(&mut self) -> (&O, Option<&mut O::RulesSet>) {
        (&self.ops, self.rules_set.as_mut())
    }

    /// [`Engine::start`] succeeded and [`Engine::cleanup`] has not run.
    #[must_use]
    pub const fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// `msconnector_modsecurity_engine_start`: run `init`; the engine is
    /// initialized when it returns `1`. Without `init` the result is
    /// [`ErrorCode::UnsupportedCapability`]. Starting again runs `init`
    /// again, as in C.
    pub fn start(&mut self, error: Option<&mut Error>) -> bool {
        let mut local = Error::new(ErrorCode::None);
        let error = error.unwrap_or(&mut local);
        if !self.ops.provides(Callback::Init) {
            return fail(
                error,
                ErrorCode::UnsupportedCapability,
                "engine init is unsupported",
            );
        }
        let result = self.ops.init(error);
        if !operation_succeeded(result, error) {
            return false;
        }
        self.initialized = true;
        true
    }

    /// `msconnector_modsecurity_engine_destroy_rules`: hand the rule set
    /// to `destroy_rules_set` (or drop it) and forget it.
    pub fn destroy_rules(&mut self) {
        if let Some(rules_set) = self.rules_set.take() {
            if self.ops.provides(Callback::DestroyRulesSet) {
                self.ops.destroy_rules_set(rules_set);
            }
        }
    }

    /// `msconnector_modsecurity_engine_cleanup`: destroy the rule set, run
    /// `cleanup` if the engine was initialized, and mark it not
    /// initialized.
    pub fn cleanup(&mut self) {
        self.destroy_rules();
        if self.initialized && self.ops.provides(Callback::Cleanup) {
            self.ops.cleanup();
        }
        self.initialized = false;
    }

    /// `msconnector_modsecurity_engine_create_rules`: create a new rule set
    /// and replace (and destroy) the current one.
    ///
    /// Fails with [`ErrorCode::RuntimeUnavailable`] before
    /// [`Engine::start`], with [`ErrorCode::UnsupportedCapability`] without
    /// `create_rules_set`, and with the callback's error when it returns no
    /// rule set (the current one stays).
    pub fn create_rules(&mut self, error: Option<&mut Error>) -> bool {
        let mut local = Error::new(ErrorCode::None);
        let error = error.unwrap_or(&mut local);
        if !self.initialized {
            return fail(
                error,
                ErrorCode::RuntimeUnavailable,
                "engine is not initialized",
            );
        }
        if !self.ops.provides(Callback::CreateRulesSet) {
            return fail(
                error,
                ErrorCode::UnsupportedCapability,
                "rules set creation is unsupported",
            );
        }
        let Some(new_rules_set) = self.ops.create_rules_set(error) else {
            return false;
        };
        if let Some(old_rules_set) = self.rules_set.replace(new_rules_set) {
            if self.ops.provides(Callback::DestroyRulesSet) {
                self.ops.destroy_rules_set(old_rules_set);
            }
        }
        true
    }
}

/// `msconnector_modsecurity_transaction`: one native transaction plus the
/// legacy state and (optionally) the owner's bound contract.
///
/// [`Default`] is the zeroed C record: no engine, no native transaction,
/// every call fails until [`Transaction::init`] succeeds.
pub struct Transaction<'e, O: Ops + 'e> {
    engine: Option<&'e Engine<O>>,
    native: Option<O::Transaction<'e>>,
    /// Legacy lifecycle flags and the internal contract.
    pub state: State,
    contract: Option<Contract>,
    logging_attempted: bool,
    logging_error: ErrorCode,
}

impl<'e, O: Ops + 'e> Default for Transaction<'e, O> {
    fn default() -> Self {
        Self {
            engine: None,
            native: None,
            state: State::default(),
            contract: None,
            logging_attempted: false,
            logging_error: ErrorCode::None,
        }
    }
}

/// How a phase call opens its contract phase.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Route {
    Direct,
    Companion,
}

/// The fixed part of a phase call (C `call_request`, `call_response`,
/// `call_finish`).
struct PhaseCall<'m> {
    phase: Phase,
    route: Route,
    callback: Callback,
    unsupported_message: &'m str,
    /// Resume an active streaming phase instead of beginning it (finish).
    resume: bool,
}

impl<'e, O: Ops + 'e> Transaction<'e, O> {
    /// `msconnector_modsecurity_transaction_init`: reset the transaction,
    /// admit its legacy state with `transaction_id` and create the native
    /// transaction from the engine's rule set.
    ///
    /// Fails with [`ErrorCode::InvalidConfig`] for an id the contract
    /// rejects, with [`ErrorCode::RuntimeUnavailable`] when the engine is
    /// missing, not started or has no rule set, with
    /// [`ErrorCode::UnsupportedCapability`] without `new_transaction`, and
    /// with the callback's error when it creates no transaction (the
    /// engine stays attached, as in C).
    pub fn init(
        &mut self,
        engine: Option<&'e Engine<O>>,
        transaction_id: Option<&str>,
        error: Option<&mut Error>,
    ) -> bool {
        let mut local = Error::new(ErrorCode::None);
        let error = error.unwrap_or(&mut local);
        *self = Self::default();
        if !self.state.init(transaction_id) {
            return fail(
                error,
                ErrorCode::InvalidConfig,
                "invalid canonical transaction identifier",
            );
        }
        let Some((engine, rules_set)) = engine
            .filter(|engine| engine.initialized)
            .and_then(|engine| engine.rules_set.as_ref().map(|rules| (engine, rules)))
        else {
            return fail(
                error,
                ErrorCode::RuntimeUnavailable,
                "engine rules are not initialized",
            );
        };
        if !engine.ops.provides(Callback::NewTransaction) {
            return fail(
                error,
                ErrorCode::UnsupportedCapability,
                "new transaction is unsupported",
            );
        }
        self.engine = Some(engine);
        self.native = engine.ops.new_transaction(rules_set, transaction_id, error);
        self.native.is_some()
    }

    /// `msconnector_modsecurity_transaction_bind_contract`: bind the
    /// owner's contract (`None` unbinds) and return the one bound before.
    /// While bound, it is the only P1–P4 state the wrapper changes;
    /// [`Transaction::state`] keeps the legacy flags.
    pub fn bind_contract(&mut self, contract: Option<Contract>) -> Option<Contract> {
        std::mem::replace(&mut self.contract, contract)
    }

    /// The bound contract, if any.
    #[must_use]
    pub const fn bound_contract(&self) -> Option<&Contract> {
        self.contract.as_ref()
    }

    /// C `canonical_contract`: the bound contract, else the legacy state's.
    #[must_use]
    pub fn contract(&self) -> &Contract {
        self.contract.as_ref().unwrap_or(&self.state.contract)
    }

    /// C `canonical_contract`, mutable.
    pub fn contract_mut(&mut self) -> &mut Contract {
        self.contract.as_mut().unwrap_or(&mut self.state.contract)
    }

    /// The native transaction exists.
    #[must_use]
    pub const fn has_native(&self) -> bool {
        self.native.is_some()
    }

    /// The engine and the native transaction, for reading native state the
    /// wrapper does not cover (C reads `native_transaction` directly).
    #[must_use]
    pub fn engine_and_native(&self) -> Option<(&'e Engine<O>, &O::Transaction<'e>)> {
        self.engine.zip(self.native.as_ref())
    }

    /// [`Transaction::process_logging`] already ran the native logging.
    #[must_use]
    pub const fn logging_attempted(&self) -> bool {
        self.logging_attempted
    }

    /// The error code of a failed native logging ([`ErrorCode::None`] when
    /// it succeeded or has not run).
    #[must_use]
    pub const fn logging_error(&self) -> ErrorCode {
        self.logging_error
    }

    /// `msconnector_modsecurity_transaction_cleanup`: clean up the internal
    /// contract (only when no contract is bound) and hand the native
    /// transaction to `free_transaction` (or drop it).
    pub fn cleanup(&mut self) {
        if self.contract.is_none() {
            let _ = self.state.contract.cleanup(clock_now_ms());
        }
        if let Some(native) = self.native.take() {
            if let Some(engine) = self.engine {
                if engine.ops.provides(Callback::FreeTransaction) {
                    engine.ops.free_transaction(native);
                }
            }
        }
    }

    /// C `tx_ready`: the engine (still started) and the native transaction.
    fn ready(&self, error: &mut Error) -> Option<&'e Engine<O>> {
        let Some(engine) = self.engine.filter(|_| self.native.is_some()) else {
            fail(error, ErrorCode::Internal, "transaction is not initialized");
            return None;
        };
        if !engine.initialized {
            fail(
                error,
                ErrorCode::RuntimeUnavailable,
                "engine is not initialized",
            );
            return None;
        }
        Some(engine)
    }

    /// C `contract_phase_is_active`.
    fn contract_phase_is_active(&self, phase: Phase) -> bool {
        is_business_phase(phase) && self.contract().active_phase == Some(phase)
    }

    /// C `fail_contract_from_error`.
    fn fail_contract_from_error(&mut self, error: &Error) {
        let _ = self
            .contract_mut()
            .fail(error_class_of(error.code), clock_now_ms());
    }

    /// C `begin_contract_phase_for_route`: a bound contract opens business
    /// phases on the route; everything else goes through the legacy state.
    fn begin_contract_phase(&mut self, phase: Phase, route: Route, error: &mut Error) -> bool {
        if phase != Phase::Logging && self.contract().is_terminal() {
            return fail(error, ErrorCode::PhaseSequence, "transaction is terminal");
        }
        let begun = match self.contract.as_mut() {
            Some(contract) if is_business_phase(phase) => {
                let now = clock_now_ms();
                let transition = match route {
                    Route::Direct => contract.begin_phase(phase, now),
                    Route::Companion => contract.begin_companion_phase(phase, now),
                };
                transition == Transition::Ok
            }
            _ => self.state.begin_phase(phase),
        };
        begun
            || fail(
                error,
                ErrorCode::PhaseSequence,
                "transaction phase is duplicate, skipped, late, or terminal",
            )
    }

    /// C `begin_or_resume_contract_phase`: an active streaming phase is
    /// resumed, otherwise begun.
    fn begin_or_resume_contract_phase(
        &mut self,
        phase: Phase,
        route: Route,
        error: &mut Error,
    ) -> bool {
        self.contract_phase_is_active(phase) || self.begin_contract_phase(phase, route, error)
    }

    /// C `complete_contract_phase`.
    fn complete_contract_phase(&mut self, phase: Phase, error: &mut Error) -> bool {
        let completed = match self.contract.as_mut() {
            Some(contract) if is_business_phase(phase) => {
                contract.complete_phase(phase, clock_now_ms()) == Transition::Ok
                    && self.state.note_phase(phase)
            }
            _ => self.state.complete_phase(phase),
        };
        completed
            || fail(
                error,
                ErrorCode::PhaseSequence,
                "transaction phase could not be completed",
            )
    }

    /// C `record_engine_decision`: a body-limit decision terminates the
    /// contract, any other decision is recorded in it.
    fn record_engine_decision(
        &mut self,
        decision: Option<&Decision<'_>>,
        error: &mut Error,
    ) -> bool {
        let Some(decision) = decision else {
            return true;
        };
        if decision.body_limit != 0 {
            if !decision::is_body_limit(Some(decision)) {
                let _ = self
                    .contract_mut()
                    .fail(ErrorClass::InvalidEngineResponse, clock_now_ms());
                return fail(
                    error,
                    ErrorCode::PhaseSequence,
                    "body-limit decision violates the shared transaction contract",
                );
            }
            if self
                .contract_mut()
                .fail(ErrorClass::BodyLimit, clock_now_ms())
                != Transition::Ok
            {
                return fail(
                    error,
                    ErrorCode::PhaseSequence,
                    "body-limit decision could not terminate the shared transaction contract",
                );
            }
            return true;
        }
        if self.contract_mut().record_decision(
            decision_kind_from_engine(Some(decision)),
            decision.rule_id,
            clock_now_ms(),
        ) != Transition::Ok
        {
            return fail(
                error,
                ErrorCode::PhaseSequence,
                "engine decision violates the shared transaction contract",
            );
        }
        true
    }

    /// Run a phase callback: check readiness and the callback, reset the
    /// decision to allow, begin the phase, run, complete, record (C
    /// `call_request`, `call_response`, `call_finish`).
    fn call_phase<F>(
        &mut self,
        call: &PhaseCall<'_>,
        mut decision: Option<&mut OwnedDecision>,
        error: Option<&mut Error>,
        precheck: impl FnOnce(&mut Error) -> bool,
        run: F,
    ) -> bool
    where
        F: FnOnce(&O, &mut O::Transaction<'e>, Option<&mut OwnedDecision>, &mut Error) -> i32,
    {
        let mut local = Error::new(ErrorCode::None);
        let error = error.unwrap_or(&mut local);
        let Some(engine) = self.ready(error) else {
            return false;
        };
        if !engine.ops.provides(call.callback) {
            return fail(
                error,
                ErrorCode::UnsupportedCapability,
                call.unsupported_message,
            );
        }
        if !precheck(error) {
            return false;
        }
        if let Some(decision) = decision.as_deref_mut() {
            *decision = OwnedDecision::new();
        }
        let begun = if call.resume {
            self.begin_or_resume_contract_phase(call.phase, call.route, error)
        } else {
            self.begin_contract_phase(call.phase, call.route, error)
        };
        if !begun {
            return false;
        }
        let Some(native) = self.native.as_mut() else {
            return fail(error, ErrorCode::Internal, "transaction is not initialized");
        };
        let result = run(&engine.ops, native, decision.as_deref_mut(), error);
        if !operation_succeeded(result, error) {
            self.fail_contract_from_error(error);
            return false;
        }
        let view = decision.as_deref().map(OwnedDecision::view);
        self.complete_contract_phase(call.phase, error)
            && self.record_engine_decision(view.as_ref(), error)
    }

    /// C `call_request` for one request phase.
    fn call_request(
        &mut self,
        phase: Phase,
        callback: Callback,
        request: Option<&Request<'_>>,
        decision: Option<&mut OwnedDecision>,
        error: Option<&mut Error>,
    ) -> bool {
        let call = PhaseCall {
            phase,
            route: Route::Direct,
            callback,
            unsupported_message: "request phase is unsupported",
            resume: false,
        };
        self.call_phase(
            &call,
            decision,
            error,
            |_| true,
            |ops, native, decision, error| match callback {
                Callback::ProcessConnection => {
                    ops.process_connection(native, request, decision, error)
                }
                Callback::ProcessRequestHeaders => {
                    ops.process_request_headers(native, request, decision, error)
                }
                _ => ops.process_request_body(native, request, decision, error),
            },
        )
    }

    /// C `call_response`: a buffered response body needs the response.
    fn call_response(
        &mut self,
        phase: Phase,
        route: Route,
        response: Option<&Response<'_>>,
        decision: Option<&mut OwnedDecision>,
        error: Option<&mut Error>,
    ) -> bool {
        let callback = if phase == Phase::ResponseBody {
            Callback::ProcessResponseBody
        } else {
            Callback::ProcessResponseHeaders
        };
        let call = PhaseCall {
            phase,
            route,
            callback,
            unsupported_message: "response phase is unsupported",
            resume: false,
        };
        self.call_phase(
            &call,
            decision,
            error,
            |error| {
                phase != Phase::ResponseBody
                    || response.is_some()
                    || fail(
                        error,
                        ErrorCode::Internal,
                        "response is required for buffered response-body processing",
                    )
            },
            |ops, native, decision, error| {
                if callback == Callback::ProcessResponseBody {
                    ops.process_response_body(native, response, decision, error)
                } else {
                    ops.process_response_headers(native, response, decision, error)
                }
            },
        )
    }

    /// C `call_finish`.
    fn call_finish(
        &mut self,
        phase: Phase,
        route: Route,
        unsupported_message: &str,
        decision: Option<&mut OwnedDecision>,
        error: Option<&mut Error>,
    ) -> bool {
        let callback = if phase == Phase::ResponseBody {
            Callback::FinishResponseBody
        } else {
            Callback::FinishRequestBody
        };
        let call = PhaseCall {
            phase,
            route,
            callback,
            unsupported_message,
            resume: true,
        };
        self.call_phase(
            &call,
            decision,
            error,
            |_| true,
            |ops, native, decision, error| {
                if callback == Callback::FinishResponseBody {
                    ops.finish_response_body(native, decision, error)
                } else {
                    ops.finish_request_body(native, decision, error)
                }
            },
        )
    }

    /// C `call_append`: open or resume the body phase, check that it
    /// accepts body bytes, pass the chunk on. The phase stays open.
    fn call_append(
        &mut self,
        phase: Phase,
        route: Route,
        unsupported_message: &str,
        data: &[u8],
        error: Option<&mut Error>,
    ) -> bool {
        let mut local = Error::new(ErrorCode::None);
        let error = error.unwrap_or(&mut local);
        let Some(engine) = self.ready(error) else {
            return false;
        };
        let callback = if phase == Phase::ResponseBody {
            Callback::AppendResponseBody
        } else {
            Callback::AppendRequestBody
        };
        if !engine.ops.provides(callback) {
            return fail(error, ErrorCode::UnsupportedCapability, unsupported_message);
        }
        if !self.begin_or_resume_contract_phase(phase, route, error)
            || !self
                .contract()
                .can_append_body(phase == Phase::ResponseBody)
        {
            return fail(
                error,
                ErrorCode::PhaseSequence,
                "body append is outside its active transaction phase",
            );
        }
        let Some(native) = self.native.as_mut() else {
            return fail(error, ErrorCode::Internal, "transaction is not initialized");
        };
        let result = if callback == Callback::AppendResponseBody {
            engine.ops.append_response_body(native, data, error)
        } else {
            engine.ops.append_request_body(native, data, error)
        };
        if !operation_succeeded(result, error) {
            self.fail_contract_from_error(error);
            return false;
        }
        true
    }

    /// `msconnector_modsecurity_process_connection`.
    pub fn process_connection(
        &mut self,
        request: Option<&Request<'_>>,
        decision: Option<&mut OwnedDecision>,
        error: Option<&mut Error>,
    ) -> bool {
        self.call_request(
            Phase::Connection,
            Callback::ProcessConnection,
            request,
            decision,
            error,
        )
    }

    /// `msconnector_modsecurity_process_request_headers`.
    pub fn process_request_headers(
        &mut self,
        request: Option<&Request<'_>>,
        decision: Option<&mut OwnedDecision>,
        error: Option<&mut Error>,
    ) -> bool {
        self.call_request(
            Phase::RequestHeaders,
            Callback::ProcessRequestHeaders,
            request,
            decision,
            error,
        )
    }

    /// `msconnector_modsecurity_process_request_body` (buffered).
    pub fn process_request_body(
        &mut self,
        request: Option<&Request<'_>>,
        decision: Option<&mut OwnedDecision>,
        error: Option<&mut Error>,
    ) -> bool {
        self.call_request(
            Phase::RequestBody,
            Callback::ProcessRequestBody,
            request,
            decision,
            error,
        )
    }

    /// `msconnector_modsecurity_append_request_body`.
    pub fn append_request_body(&mut self, data: &[u8], error: Option<&mut Error>) -> bool {
        self.call_append(
            Phase::RequestBody,
            Route::Direct,
            "incremental request body ingestion is unsupported",
            data,
            error,
        )
    }

    /// `msconnector_modsecurity_finish_request_body`.
    pub fn finish_request_body(
        &mut self,
        decision: Option<&mut OwnedDecision>,
        error: Option<&mut Error>,
    ) -> bool {
        self.call_finish(
            Phase::RequestBody,
            Route::Direct,
            "request body finalization is unsupported",
            decision,
            error,
        )
    }

    /// `msconnector_modsecurity_process_response_headers`.
    pub fn process_response_headers(
        &mut self,
        response: Option<&Response<'_>>,
        decision: Option<&mut OwnedDecision>,
        error: Option<&mut Error>,
    ) -> bool {
        self.call_response(
            Phase::ResponseHeaders,
            Route::Direct,
            response,
            decision,
            error,
        )
    }

    /// `msconnector_modsecurity_process_response_headers_companion`: P3 on
    /// the response-companion route.
    pub fn process_response_headers_companion(
        &mut self,
        response: Option<&Response<'_>>,
        decision: Option<&mut OwnedDecision>,
        error: Option<&mut Error>,
    ) -> bool {
        self.call_response(
            Phase::ResponseHeaders,
            Route::Companion,
            response,
            decision,
            error,
        )
    }

    /// `msconnector_modsecurity_process_response_body` (buffered).
    pub fn process_response_body(
        &mut self,
        response: Option<&Response<'_>>,
        decision: Option<&mut OwnedDecision>,
        error: Option<&mut Error>,
    ) -> bool {
        self.call_response(
            Phase::ResponseBody,
            Route::Direct,
            response,
            decision,
            error,
        )
    }

    /// `msconnector_modsecurity_process_response_body_companion`.
    pub fn process_response_body_companion(
        &mut self,
        response: Option<&Response<'_>>,
        decision: Option<&mut OwnedDecision>,
        error: Option<&mut Error>,
    ) -> bool {
        self.call_response(
            Phase::ResponseBody,
            Route::Companion,
            response,
            decision,
            error,
        )
    }

    /// `msconnector_modsecurity_append_response_body`.
    pub fn append_response_body(&mut self, data: &[u8], error: Option<&mut Error>) -> bool {
        self.call_append(
            Phase::ResponseBody,
            Route::Direct,
            "incremental response body ingestion is unsupported",
            data,
            error,
        )
    }

    /// `msconnector_modsecurity_append_response_body_companion`.
    pub fn append_response_body_companion(
        &mut self,
        data: &[u8],
        error: Option<&mut Error>,
    ) -> bool {
        self.call_append(
            Phase::ResponseBody,
            Route::Companion,
            "incremental companion response body ingestion is unsupported",
            data,
            error,
        )
    }

    /// `msconnector_modsecurity_finish_response_body`.
    pub fn finish_response_body(
        &mut self,
        decision: Option<&mut OwnedDecision>,
        error: Option<&mut Error>,
    ) -> bool {
        self.call_finish(
            Phase::ResponseBody,
            Route::Direct,
            "response body finalization is unsupported",
            decision,
            error,
        )
    }

    /// `msconnector_modsecurity_finish_response_body_companion`.
    pub fn finish_response_body_companion(
        &mut self,
        decision: Option<&mut OwnedDecision>,
        error: Option<&mut Error>,
    ) -> bool {
        self.call_finish(
            Phase::ResponseBody,
            Route::Companion,
            "companion response body finalization is unsupported",
            decision,
            error,
        )
    }

    /// `msconnector_modsecurity_process_logging`: finish the contract, then
    /// run the native logging once. A repeated call answers with the first
    /// result; a failed logging fails the contract and, when it was the
    /// first failure, records the logging phase as the error phase.
    pub fn process_logging(&mut self, error: Option<&mut Error>) -> bool {
        let mut local = Error::new(ErrorCode::None);
        let error = error.unwrap_or(&mut local);
        let Some(engine) = self.ready(error) else {
            return false;
        };
        if self.logging_attempted {
            return self.logging_error == ErrorCode::None
                || fail(
                    error,
                    self.logging_error,
                    "native logging previously failed",
                );
        }
        if !engine.ops.provides(Callback::ProcessLogging) {
            return fail(
                error,
                ErrorCode::UnsupportedCapability,
                "logging is unsupported",
            );
        }
        if !self.begin_contract_phase(Phase::Logging, Route::Direct, error) {
            return false;
        }
        if self.contract_mut().finish(clock_now_ms()) != Transition::Ok {
            return fail(
                error,
                ErrorCode::PhaseSequence,
                "transaction cannot log before completion or terminal decision",
            );
        }
        self.logging_attempted = true;
        let Some(native) = self.native.as_mut() else {
            return fail(error, ErrorCode::Internal, "transaction is not initialized");
        };
        let result = engine.ops.process_logging(native, error);
        if !operation_succeeded(result, error) {
            let first_failure = self.contract().error_class == ErrorClass::None;
            self.logging_error = if error.code == ErrorCode::None {
                ErrorCode::ModsecurityFailure
            } else {
                error.code
            };
            self.fail_contract_from_error(error);
            if first_failure {
                self.contract_mut().error_phase = Some(Phase::Logging);
            }
            return false;
        }
        self.complete_contract_phase(Phase::Logging, error)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::transaction_contract::{
        ContractStatus, Mode, Profile, PHASE_MASK_P1, PHASE_MASK_P2, PHASE_MASK_P3, PHASE_MASK_P4,
    };

    /// What a mock callback does besides logging its call.
    #[derive(Clone, Copy)]
    enum Effect {
        Ok,
        Fail(ErrorCode),
        Undocumented,
        Block(&'static str),
        RequestBodyLimit(i32),
        /// A body-limit flag on a plain deny (not a valid body limit).
        BadBodyLimit,
    }

    #[derive(Default)]
    struct Mock {
        missing: Vec<Callback>,
        effects: RefCell<Vec<(Callback, Effect)>>,
        log: RefCell<Vec<String>>,
        next_rules: u32,
    }

    struct Native {
        id: Option<String>,
    }

    impl Mock {
        fn without(missing: &[Callback]) -> Self {
            Self {
                missing: missing.to_vec(),
                ..Self::default()
            }
        }

        fn on(&self, callback: Callback, effect: Effect) {
            self.effects.borrow_mut().push((callback, effect));
        }

        fn calls(&self) -> Vec<String> {
            self.log.borrow_mut().drain(..).collect()
        }

        /// Log the call and apply the first pending effect for it.
        fn run(
            &self,
            callback: Callback,
            what: String,
            decision: Option<&mut OwnedDecision>,
            error: &mut Error,
        ) -> i32 {
            self.log.borrow_mut().push(what);
            let mut effects = self.effects.borrow_mut();
            let effect = effects
                .iter()
                .position(|(c, _)| *c == callback)
                .map_or(Effect::Ok, |index| effects.remove(index).1);
            match effect {
                Effect::Ok => 1,
                Effect::Fail(code) => {
                    *error = Error::with(code, "mock failure", "mock");
                    0
                }
                Effect::Undocumented => 2,
                Effect::Block(rule) => {
                    if let Some(decision) = decision {
                        *decision = Decision::deny(403, Some(rule), None).into();
                    }
                    1
                }
                Effect::RequestBodyLimit(http_status) => {
                    if let Some(decision) = decision {
                        *decision = Decision::request_body_limit(http_status, None).into();
                    }
                    1
                }
                Effect::BadBodyLimit => {
                    if let Some(decision) = decision {
                        *decision = OwnedDecision::from(&Decision {
                            body_limit: 1,
                            ..Decision::deny(413, None, None)
                        });
                    }
                    1
                }
            }
        }
    }

    impl Ops for Mock {
        type RulesSet = u32;
        type Transaction<'r> = Native;

        fn provides(&self, callback: Callback) -> bool {
            !self.missing.contains(&callback)
        }

        fn init(&mut self, error: &mut Error) -> i32 {
            self.run(Callback::Init, "init".into(), None, error)
        }

        fn cleanup(&mut self) {
            self.log.borrow_mut().push("cleanup".into());
        }

        fn create_rules_set(&mut self, error: &mut Error) -> Option<u32> {
            if self.run(Callback::CreateRulesSet, "create".into(), None, error) != 1 {
                return None;
            }
            self.next_rules += 1;
            Some(self.next_rules)
        }

        fn destroy_rules_set(&mut self, rules_set: u32) {
            self.log.borrow_mut().push(format!("destroy {rules_set}"));
        }

        fn new_transaction<'r>(
            &'r self,
            rules_set: &'r u32,
            transaction_id: Option<&str>,
            error: &mut Error,
        ) -> Option<Native> {
            let what = format!("new {rules_set} {transaction_id:?}");
            (self.run(Callback::NewTransaction, what, None, error) == 1).then(|| Native {
                id: transaction_id.map(str::to_owned),
            })
        }

        fn free_transaction(&self, transaction: Native) {
            self.log
                .borrow_mut()
                .push(format!("free {:?}", transaction.id));
        }

        fn process_connection(
            &self,
            _: &mut Native,
            _: Option<&Request<'_>>,
            decision: Option<&mut OwnedDecision>,
            error: &mut Error,
        ) -> i32 {
            self.run(
                Callback::ProcessConnection,
                "connection".into(),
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
            self.run(
                Callback::ProcessRequestHeaders,
                "headers".into(),
                decision,
                error,
            )
        }

        fn process_request_body(
            &self,
            _: &mut Native,
            _: Option<&Request<'_>>,
            decision: Option<&mut OwnedDecision>,
            error: &mut Error,
        ) -> i32 {
            self.run(Callback::ProcessRequestBody, "body".into(), decision, error)
        }

        fn append_request_body(&self, _: &mut Native, data: &[u8], error: &mut Error) -> i32 {
            let what = format!("append {}", data.len());
            self.run(Callback::AppendRequestBody, what, None, error)
        }

        fn finish_request_body(
            &self,
            _: &mut Native,
            decision: Option<&mut OwnedDecision>,
            error: &mut Error,
        ) -> i32 {
            self.run(
                Callback::FinishRequestBody,
                "finish".into(),
                decision,
                error,
            )
        }

        fn process_response_headers(
            &self,
            _: &mut Native,
            _: Option<&Response<'_>>,
            decision: Option<&mut OwnedDecision>,
            error: &mut Error,
        ) -> i32 {
            self.run(
                Callback::ProcessResponseHeaders,
                "response headers".into(),
                decision,
                error,
            )
        }

        fn process_response_body(
            &self,
            _: &mut Native,
            _: Option<&Response<'_>>,
            decision: Option<&mut OwnedDecision>,
            error: &mut Error,
        ) -> i32 {
            self.run(
                Callback::ProcessResponseBody,
                "response body".into(),
                decision,
                error,
            )
        }

        fn append_response_body(&self, _: &mut Native, data: &[u8], error: &mut Error) -> i32 {
            let what = format!("append response {}", data.len());
            self.run(Callback::AppendResponseBody, what, None, error)
        }

        fn finish_response_body(
            &self,
            _: &mut Native,
            decision: Option<&mut OwnedDecision>,
            error: &mut Error,
        ) -> i32 {
            self.run(
                Callback::FinishResponseBody,
                "finish response".into(),
                decision,
                error,
            )
        }

        fn process_logging(&self, _: &mut Native, error: &mut Error) -> i32 {
            self.run(Callback::ProcessLogging, "logging".into(), None, error)
        }
    }

    fn started(mock: Mock) -> Engine<Mock> {
        let mut engine = Engine::new(mock);
        assert!(engine.start(None));
        assert!(engine.create_rules(None));
        engine.ops().calls();
        engine
    }

    fn error_of(code: ErrorCode, message: &str) -> Error {
        Error::with(code, message, SOURCE)
    }

    const SPLIT: Profile<'static> = Profile {
        profile_id: 7,
        profile_name: Some("split"),
        connector_id: Some("envoy"),
        host_adapter_id: Some("ext_authz"),
        direct_phase_mask: PHASE_MASK_P1 | PHASE_MASK_P2,
        companion_phase_mask: PHASE_MASK_P3 | PHASE_MASK_P4,
        strict_post_commit_action: 0,
        private_default_binding: 0,
    };

    #[test]
    fn engine_lifecycle() {
        let mut error = Error::new(ErrorCode::None);
        let mut engine = Engine::new(Mock::without(&[Callback::Init]));
        assert!(!engine.start(Some(&mut error)));
        assert_eq!(
            error,
            error_of(
                ErrorCode::UnsupportedCapability,
                "engine init is unsupported"
            )
        );

        let mut engine_ok = Engine::new(Mock::default());
        assert!(!engine_ok.create_rules(Some(&mut error)));
        assert_eq!(
            error,
            error_of(ErrorCode::RuntimeUnavailable, "engine is not initialized")
        );
        engine_ok.ops().on(Callback::Init, Effect::Undocumented);
        assert!(!engine_ok.start(Some(&mut error)));
        assert_eq!(error.code, ErrorCode::ModsecurityFailure);
        assert!(!engine_ok.is_initialized());
        assert!(engine_ok.start(None));
        assert!(engine_ok.create_rules(None));
        assert!(engine_ok.create_rules(None));
        assert_eq!(engine_ok.rules_set(), Some(&2));
        engine_ok.ops().on(
            Callback::CreateRulesSet,
            Effect::Fail(ErrorCode::RuleLoadFailed),
        );
        assert!(!engine_ok.create_rules(Some(&mut error)));
        assert_eq!(error.code, ErrorCode::RuleLoadFailed);
        assert_eq!(engine_ok.rules_set(), Some(&2));
        engine_ok.cleanup();
        assert!(!engine_ok.is_initialized());
        assert_eq!(engine_ok.rules_set(), None);
        assert_eq!(
            engine_ok.ops().calls(),
            [
                "init",
                "init",
                "create",
                "create",
                "destroy 1",
                "create",
                "destroy 2",
                "cleanup"
            ]
        );

        engine.cleanup();
        let mut no_create = Engine::new(Mock::without(&[Callback::CreateRulesSet]));
        assert!(no_create.start(None));
        assert!(!no_create.create_rules(Some(&mut error)));
        assert_eq!(
            error,
            error_of(
                ErrorCode::UnsupportedCapability,
                "rules set creation is unsupported"
            )
        );
    }

    #[test]
    fn transaction_init_failures() {
        let mut error = Error::new(ErrorCode::None);
        let engine = started(Mock::default());
        let mut tx = Transaction::default();
        assert!(!tx.init(Some(&engine), Some(" bad"), Some(&mut error)));
        assert_eq!(
            error,
            error_of(
                ErrorCode::InvalidConfig,
                "invalid canonical transaction identifier"
            )
        );
        assert!(!tx.state.initialized);

        let not_started = Engine::new(Mock::default());
        assert!(!tx.init(Some(&not_started), Some("tx"), Some(&mut error)));
        assert_eq!(
            error,
            error_of(
                ErrorCode::RuntimeUnavailable,
                "engine rules are not initialized"
            )
        );
        assert!(!tx.init(None, Some("tx"), Some(&mut error)));
        assert_eq!(error.code, ErrorCode::RuntimeUnavailable);

        let no_new = started(Mock::without(&[Callback::NewTransaction]));
        let mut tx = Transaction::default();
        assert!(!tx.init(Some(&no_new), Some("tx"), Some(&mut error)));
        assert_eq!(
            error,
            error_of(
                ErrorCode::UnsupportedCapability,
                "new transaction is unsupported"
            )
        );

        engine.ops().on(
            Callback::NewTransaction,
            Effect::Fail(ErrorCode::ModsecurityFailure),
        );
        let mut tx = Transaction::default();
        assert!(!tx.init(Some(&engine), None, Some(&mut error)));
        assert_eq!(error.code, ErrorCode::ModsecurityFailure);
        assert!(!tx.has_native());
        assert!(tx.state.initialized);
        assert!(!tx.process_connection(None, None, Some(&mut error)));
        assert_eq!(
            error,
            error_of(ErrorCode::Internal, "transaction is not initialized")
        );
        assert_eq!(engine.ops().calls(), ["new 1 None"]);
    }

    #[test]
    fn streaming_lifecycle_without_bound_contract() {
        let engine = started(Mock::default());
        let mut tx = Transaction::default();
        let mut decision = OwnedDecision::new();
        assert!(tx.init(Some(&engine), Some("tx-1"), None));
        assert!(tx.process_connection(None, Some(&mut decision), None));
        assert!(tx.process_request_headers(None, Some(&mut decision), None));
        assert!(tx.append_request_body(b"abc", None));
        assert!(tx.append_request_body(b"", None));
        assert!(tx.finish_request_body(Some(&mut decision), None));
        assert!(tx.process_response_headers(None, Some(&mut decision), None));
        assert!(tx.append_response_body(b"xy", None));
        assert!(tx.finish_response_body(Some(&mut decision), None));
        assert_eq!(tx.contract().status, ContractStatus::Completed);
        assert!(tx.process_logging(None));
        assert!(tx.logging_attempted());
        assert!(tx.process_logging(None));
        for phase in [
            Phase::Connection,
            Phase::RequestHeaders,
            Phase::RequestBody,
            Phase::ResponseHeaders,
            Phase::ResponseBody,
            Phase::Logging,
        ] {
            assert!(tx.state.phase_processed(phase), "{phase:?}");
        }
        assert!(!tx.state.phase_processed(Phase::Uri));
        tx.cleanup();
        assert_eq!(tx.contract().status, ContractStatus::Cleaned);
        assert!(!tx.has_native());
        assert_eq!(
            engine.ops().calls(),
            [
                "new 1 Some(\"tx-1\")",
                "connection",
                "headers",
                "append 3",
                "append 0",
                "finish",
                "response headers",
                "append response 2",
                "finish response",
                "logging",
                "free Some(\"tx-1\")"
            ]
        );
        let mut error = Error::new(ErrorCode::None);
        assert!(!tx.process_logging(Some(&mut error)));
        assert_eq!(error.code, ErrorCode::Internal);
    }

    #[test]
    fn bound_contract_with_companion_route() {
        let engine = started(Mock::default());
        let mut tx = Transaction::default();
        assert!(tx.init(Some(&engine), Some("tx-c"), None));
        let mut contract = Contract::default();
        assert_eq!(
            contract.init(Some(&SPLIT), Some("tx-c"), None, None, Mode::Strict, 10),
            Transition::Ok
        );
        assert!(tx.bind_contract(Some(contract)).is_none());
        let mut error = Error::new(ErrorCode::None);
        assert!(tx.process_request_headers(None, None, None));
        assert!(tx.process_request_body(None, None, None));
        // The direct route refuses a companion-only phase.
        assert!(!tx.process_response_headers(None, None, Some(&mut error)));
        assert_eq!(
            error,
            error_of(
                ErrorCode::PhaseSequence,
                "transaction phase is duplicate, skipped, late, or terminal"
            )
        );
        assert!(tx.process_response_headers_companion(None, None, None));
        assert!(tx.append_response_body_companion(b"abcd", None));
        assert!(tx.finish_response_body_companion(None, None));
        let bound = tx.bound_contract().map(|c| c.status);
        assert_eq!(bound, Some(ContractStatus::Completed));
        // The legacy state only noted the business phases.
        assert_eq!(tx.state.contract.completed_phase_mask, 0);
        assert!(tx.state.phase_processed(Phase::ResponseBody));
        tx.cleanup();
        assert_ne!(tx.state.contract.status, ContractStatus::Cleaned);
        let contract = tx.bind_contract(None);
        assert_eq!(contract.map(|c| c.completed_phase_mask), Some(0b1111));
    }

    #[test]
    fn decisions_are_recorded() {
        let engine = started(Mock::default());
        let mut tx = Transaction::default();
        let mut decision = OwnedDecision::new();
        assert!(tx.init(Some(&engine), Some("tx-d"), None));
        engine
            .ops()
            .on(Callback::ProcessConnection, Effect::Block("942100"));
        assert!(tx.process_connection(None, Some(&mut decision), None));
        assert_eq!(decision.view().rule_id, Some("942100"));
        // A block already in the connection phase ends the contract.
        assert_eq!(tx.contract().status, ContractStatus::Terminal);
        assert_eq!(tx.contract().rule_id, "942100");
        let mut error = Error::new(ErrorCode::None);
        assert!(!tx.process_request_headers(None, Some(&mut decision), Some(&mut error)));
        assert_eq!(
            error,
            error_of(ErrorCode::PhaseSequence, "transaction is terminal")
        );
        // The decision was reset to allow before the phase was refused.
        assert_eq!(decision.view().rule_id, None);

        let mut tx = Transaction::default();
        assert!(tx.init(Some(&engine), Some("tx-p1"), None));
        engine
            .ops()
            .on(Callback::ProcessRequestHeaders, Effect::Block("920100"));
        assert!(tx.process_request_headers(None, Some(&mut decision), None));
        assert_eq!(
            tx.contract().engine_decision,
            crate::transaction_contract::DecisionKind::Block
        );
        assert_eq!(tx.contract().rule_id, "920100");

        let mut tx = Transaction::default();
        assert!(tx.init(Some(&engine), Some("tx-limit"), None));
        assert!(tx.process_request_headers(None, Some(&mut decision), None));
        engine
            .ops()
            .on(Callback::FinishRequestBody, Effect::RequestBodyLimit(413));
        assert!(tx.append_request_body(b"x", None));
        assert!(tx.finish_request_body(Some(&mut decision), None));
        assert_eq!(tx.contract().status, ContractStatus::Terminal);
        assert_eq!(tx.contract().error_class, ErrorClass::BodyLimit);

        let mut tx = Transaction::default();
        let mut error = Error::new(ErrorCode::None);
        assert!(tx.init(Some(&engine), Some("tx-bad-limit"), None));
        engine
            .ops()
            .on(Callback::ProcessRequestHeaders, Effect::BadBodyLimit);
        assert!(!tx.process_request_headers(None, Some(&mut decision), Some(&mut error)));
        assert_eq!(
            error,
            error_of(
                ErrorCode::PhaseSequence,
                "body-limit decision violates the shared transaction contract"
            )
        );
        assert_eq!(tx.contract().error_class, ErrorClass::InvalidEngineResponse);
        engine.ops().calls();
    }

    #[test]
    fn callback_failures_fail_the_contract() {
        let engine = started(Mock::default());
        let mut error = Error::new(ErrorCode::None);
        for (effect, code, class) in [
            (
                Effect::Fail(ErrorCode::Timeout),
                ErrorCode::Timeout,
                ErrorClass::EngineTimeout,
            ),
            (
                Effect::Fail(ErrorCode::Io),
                ErrorCode::Io,
                ErrorClass::Connector,
            ),
            (
                Effect::Undocumented,
                ErrorCode::ModsecurityFailure,
                ErrorClass::InvalidEngineResponse,
            ),
        ] {
            let mut tx = Transaction::default();
            assert!(tx.init(Some(&engine), Some("tx-f"), None));
            engine.ops().on(Callback::ProcessRequestHeaders, effect);
            assert!(!tx.process_request_headers(None, None, Some(&mut error)));
            assert_eq!(error.code, code);
            assert_eq!(tx.contract().error_class, class);
            assert_eq!(tx.contract().status, ContractStatus::Terminal);
            // A terminal transaction refuses every further phase.
            assert!(!tx.process_request_body(None, None, Some(&mut error)));
            assert_eq!(
                error,
                error_of(ErrorCode::PhaseSequence, "transaction is terminal")
            );
        }
        engine.ops().calls();
    }

    #[test]
    fn missing_callbacks_and_arguments() {
        let engine = started(Mock::without(&[
            Callback::ProcessRequestBody,
            Callback::AppendResponseBody,
            Callback::FinishResponseBody,
            Callback::ProcessLogging,
        ]));
        let mut tx = Transaction::default();
        let mut error = Error::new(ErrorCode::None);
        let mut decision = OwnedDecision::from(&Decision {
            http_status: 999,
            ..Decision::new()
        });
        assert!(tx.init(Some(&engine), Some("tx-m"), None));
        assert!(tx.process_request_headers(None, None, None));
        assert!(!tx.process_request_body(None, Some(&mut decision), Some(&mut error)));
        assert_eq!(
            error,
            error_of(
                ErrorCode::UnsupportedCapability,
                "request phase is unsupported"
            )
        );
        assert_eq!(decision.view().http_status, 999);
        assert_eq!(tx.contract().active_phase, None);
        // An append opens P2; it stays open for the finish.
        assert!(tx.append_request_body(b"a", None));
        assert_eq!(tx.contract().active_phase, Some(Phase::RequestBody));
        assert!(tx.finish_request_body(None, None));
        assert!(!tx.append_response_body(b"a", Some(&mut error)));
        assert_eq!(
            error,
            error_of(
                ErrorCode::UnsupportedCapability,
                "incremental response body ingestion is unsupported"
            )
        );
        assert!(!tx.append_response_body_companion(b"a", Some(&mut error)));
        assert_eq!(
            error.message.as_deref(),
            Some("incremental companion response body ingestion is unsupported")
        );
        assert!(!tx.finish_response_body_companion(None, Some(&mut error)));
        assert_eq!(
            error.message.as_deref(),
            Some("companion response body finalization is unsupported")
        );
        assert!(!tx.process_response_body(None, None, Some(&mut error)));
        assert_eq!(
            error,
            error_of(
                ErrorCode::Internal,
                "response is required for buffered response-body processing"
            )
        );
        assert!(!tx.process_logging(Some(&mut error)));
        assert_eq!(
            error,
            error_of(ErrorCode::UnsupportedCapability, "logging is unsupported")
        );
        assert!(!tx.logging_attempted());
        engine.ops().calls();
    }

    #[test]
    fn append_outside_its_phase() {
        let engine = started(Mock::default());
        let mut tx = Transaction::default();
        let mut error = Error::new(ErrorCode::None);
        assert!(tx.init(Some(&engine), Some("tx-a"), None));
        assert!(!tx.append_request_body(b"a", Some(&mut error)));
        assert_eq!(
            error,
            error_of(
                ErrorCode::PhaseSequence,
                "body append is outside its active transaction phase"
            )
        );
        assert!(engine
            .ops()
            .calls()
            .iter()
            .all(|call| !call.starts_with("append")));
    }

    #[test]
    fn logging_rules() {
        let engine = started(Mock::default());
        let mut error = Error::new(ErrorCode::None);

        // Logging before completion terminates the contract; a retry logs.
        let mut tx = Transaction::default();
        assert!(tx.init(Some(&engine), Some("tx-early"), None));
        assert!(tx.process_request_headers(None, None, None));
        assert!(!tx.process_logging(Some(&mut error)));
        assert_eq!(
            error,
            error_of(
                ErrorCode::PhaseSequence,
                "transaction cannot log before completion or terminal decision"
            )
        );
        assert!(!tx.logging_attempted());
        assert_eq!(tx.contract().status, ContractStatus::Terminal);
        assert!(tx.process_logging(None));
        assert!(tx.logging_attempted());

        // A failed logging is remembered and recorded as the error phase.
        let mut tx = Transaction::default();
        assert!(tx.init(Some(&engine), Some("tx-log"), None));
        assert_eq!(
            tx.contract_mut().fail(ErrorClass::None, 0),
            Transition::Invalid
        );
        assert!(tx.process_request_headers(None, None, None));
        assert!(tx.process_request_body(None, None, None));
        assert!(tx.process_response_headers(None, None, None));
        let response = Response::default();
        assert!(tx.process_response_body(Some(&response), None, None));
        engine
            .ops()
            .on(Callback::ProcessLogging, Effect::Fail(ErrorCode::Io));
        assert!(!tx.process_logging(Some(&mut error)));
        assert_eq!(tx.logging_error(), ErrorCode::Io);
        assert_eq!(tx.contract().error_phase, Some(Phase::Logging));
        assert!(!tx.process_logging(Some(&mut error)));
        assert_eq!(
            error,
            error_of(ErrorCode::Io, "native logging previously failed")
        );
        assert_eq!(
            engine
                .ops()
                .calls()
                .iter()
                .filter(|c| *c == "logging")
                .count(),
            2
        );
    }
}
