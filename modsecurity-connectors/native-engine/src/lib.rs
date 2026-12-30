// SPDX-License-Identifier: Apache-2.0
//! Binding of the Core streaming phase callbacks to the safe engine wrapper.
//!
//! Engine/rules/transactions stay on their owner thread. NGINX workers use
//! separate processes; configurations within one worker may share the same
//! native instance through `Rc`. No engine is transferred between threads.

#![forbid(unsafe_code)]

pub mod host_runtime;
pub mod workers;

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicBool, Ordering};

use modsecurity_core::{
    decision::{self, OwnedDecision},
    error::{Error, ErrorCode},
    intervention,
    limits::MAX_RULE_ID_LENGTH,
    modsecurity_engine::{Callback, Engine, Ops},
    phase::Phase,
    request::Request,
    response::Response,
    rule_id::{self, Extraction},
    rule_loader::{Backend, RuleLoader},
    runtime::connector_runtime::RuntimeOps,
};
use modsecurity_rs::{BodyAppend, Engine as NativeEngine, RuleSet, Transaction};

static ENGINE_OWNED: AtomicBool = AtomicBool::new(false);

/// Held until the native engine has been cleaned up, including startup errors.
struct ProcessOwner;

impl ProcessOwner {
    fn claim() -> Result<Self, &'static str> {
        ENGINE_OWNED
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| Self)
            .map_err(|_| "a connector ModSecurity engine already owns this process")
    }
}

impl Drop for ProcessOwner {
    fn drop(&mut self) {
        ENGINE_OWNED.store(false, Ordering::Release);
    }
}

/// One native engine and its loaded rules, owned by a single process.
///
/// This owner is neither `Send` nor `Sync`; create it inside the thread that
/// runs the native sessions.
///
/// ```compile_fail
/// fn require_send<T: Send>() {}
/// require_send::<modsecurity_connector_native_engine::LoadedEngine>();
/// ```
/// ```compile_fail
/// fn require_sync<T: Sync>() {}
/// require_sync::<modsecurity_connector_native_engine::LoadedEngine>();
/// ```
pub struct LoadedEngine {
    engine: Engine<NativeOps>,
}

impl LoadedEngine {
    /// Loads a rule file with an audit identity specific to the host connector.
    ///
    /// # Errors
    /// Fails if another engine already owns this process, the native library is
    /// incompatible, initialization fails, or the rules cannot be loaded.
    pub fn load(connector: &'static str, rules_file: &str) -> Result<Self, String> {
        let mut loaded = Self {
            engine: Engine::new(NativeOps::new(connector)),
        };
        let mut error = Error::new(ErrorCode::None);
        if !loaded.engine.start(Some(&mut error)) || !loaded.engine.create_rules(Some(&mut error)) {
            return Err(error
                .message
                .unwrap_or_else(|| "cannot initialize libModSecurity".into()));
        }
        loaded
            .engine
            .rules_set()
            .ok_or("missing rule set")?
            .add_file(rules_file)
            .map_err(|error| error.to_string())?;
        Ok(loaded)
    }

    /// Borrows the Core engine to start a transaction on its owner thread.
    #[must_use]
    pub fn engine(&self) -> &Engine<NativeOps> {
        &self.engine
    }
}

impl Drop for LoadedEngine {
    fn drop(&mut self) {
        self.engine.cleanup();
    }
}

/// Native implementation of the Core streaming phase callbacks.
pub struct NativeOps {
    engine: Option<Rc<NativeInstance>>,
    connector: &'static str,
}

/// Field order destroys the engine before releasing process ownership.
struct NativeInstance {
    engine: NativeEngine,
    _owner: ProcessOwner,
}

/// A non-owning, thread-local seed for overlapping native-host config cycles.
/// An expired seed cannot resurrect an engine or its process reservation.
pub struct NativeOpsWeak {
    engine: Weak<NativeInstance>,
    connector: &'static str,
}

/// Rules parsed on the engine's owner thread before a host drops privileges.
/// A request can merge them without reopening configuration files. The rules
/// are destroyed before their engine owner, including the last process lease.
pub struct PreparedRules {
    rules: RefCell<RuleSet>,
    owner: NativeOps,
}

struct PreparedBackend<'a>(&'a mut RuleSet);

impl Backend for PreparedBackend<'_> {
    fn add_inline(&mut self, rules: &str) -> Result<(), Error> {
        self.0.add_plain(rules).map_err(|error| {
            Error::with(
                ErrorCode::RuleParseFailed,
                error.to_string(),
                "libmodsecurity",
            )
        })
    }

    fn add_file(&mut self, path: &str) -> Result<(), Error> {
        self.0.add_file(path).map_err(|error| {
            Error::with(
                ErrorCode::RuleLoadFailed,
                error.to_string(),
                "libmodsecurity",
            )
        })
    }
}

impl PreparedRules {
    /// Validate and add one inline source during host configuration.
    ///
    /// # Errors
    /// Common validation or the native rule parser refused the source.
    pub fn add_inline(&mut self, rules: &str) -> Result<(), Error> {
        RuleLoader::new(PreparedBackend(self.rules.get_mut())).add_inline(Some(rules))
    }

    /// Validate and load a local file during host configuration.
    ///
    /// # Errors
    /// Common path validation or the native file/rule loader failed.
    pub fn add_file(&mut self, path: &str) -> Result<(), Error> {
        RuleLoader::new(PreparedBackend(self.rules.get_mut())).add_file(Some(path))
    }
}

impl NativeOpsWeak {
    /// Borrow an instance still owned by a live configuration/session.
    #[must_use]
    pub fn upgrade(&self) -> Option<NativeOps> {
        Some(NativeOps {
            engine: Some(self.engine.upgrade()?),
            connector: self.connector,
        })
    }
}

impl NativeOps {
    /// Create callbacks for the shared Core runtime. Initialization claims
    /// process ownership; cleanup releases it after the engine is destroyed.
    #[must_use]
    pub fn new(connector: &'static str) -> Self {
        Self {
            engine: None,
            connector,
        }
    }

    /// Share the initialized instance on this thread while retaining a
    /// separate ruleset in each Core engine. The last owner releases the
    /// native engine and only then its process-ownership reservation.
    ///
    /// # Errors
    /// The source callbacks have not been initialized.
    pub fn share(&self) -> Result<Self, &'static str> {
        Ok(Self {
            engine: Some(Rc::clone(
                self.engine
                    .as_ref()
                    .ok_or("native engine is uninitialized")?,
            )),
            connector: self.connector,
        })
    }

    /// Retain reload identity without extending native-engine lifetime.
    ///
    /// # Errors
    /// This instance has not been initialized.
    pub fn downgrade(&self) -> Result<NativeOpsWeak, &'static str> {
        Ok(NativeOpsWeak {
            engine: Rc::downgrade(
                self.engine
                    .as_ref()
                    .ok_or("native engine is uninitialized")?,
            ),
            connector: self.connector,
        })
    }

    /// Initialize this process's engine if needed and create an independent
    /// prepared ruleset. All handles retain their existing thread affinity.
    ///
    /// # Errors
    /// Engine initialization, process reservation or ruleset allocation failed.
    pub fn prepare_rules(&mut self) -> Result<PreparedRules, String> {
        let mut error = Error::new(ErrorCode::None);
        if self.init(&mut error) == 0 {
            return Err(error
                .message
                .unwrap_or_else(|| "engine initialization failed".into()));
        }
        Ok(PreparedRules {
            rules: RefCell::new(RuleSet::new().map_err(|error| error.to_string())?),
            owner: self.share().map_err(str::to_owned)?,
        })
    }

    /// Merge an already parsed source into a request-owned ruleset. The source
    /// retains its rules and may be reused by subsequent scopes. A live borrow
    /// or a source from another native instance is refused.
    ///
    /// # Errors
    /// Engine identity, source borrowing or native ruleset merging failed.
    pub fn merge_prepared_rules(
        &self,
        destination: &mut RuleSet,
        source: &PreparedRules,
    ) -> Result<(), String> {
        let (Some(engine), Some(owner)) = (&self.engine, &source.owner.engine) else {
            return Err("prepared rules require an initialized engine".into());
        };
        if !Rc::ptr_eq(engine, owner) {
            return Err("prepared rules belong to a different engine".into());
        }
        let mut rules = source
            .rules
            .try_borrow_mut()
            .map_err(|_| "prepared rules are already borrowed".to_owned())?;
        destination
            .merge_from(&mut rules)
            .map_err(|error| error.to_string())
    }
}

/// Native transaction held by the Core phase controller.
pub struct NativeTransaction<'a> {
    inner: Transaction<'a>,
    pending_append: Option<OwnedDecision>,
    request_partial_observed: bool,
}

fn failure(error: &mut Error, message: impl AsRef<str>) -> i32 {
    *error = Error::with(
        ErrorCode::ModsecurityFailure,
        message.as_ref(),
        "libmodsecurity",
    );
    0
}

fn result(result: Result<(), modsecurity_rs::Error>, error: &mut Error) -> i32 {
    match result {
        Ok(()) => 1,
        Err(cause) => failure(error, cause.to_string()),
    }
}

fn engine_version(identity: &str) -> Option<(u32, u32, u32)> {
    let version = identity
        .strip_prefix("ModSecurity v")?
        .split_whitespace()
        .next()?;
    let mut parts = version.split('.');
    let version = (
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    );
    parts.next().is_none().then_some(version)
}

impl NativeTransaction<'_> {
    /// Reports whether finishing the current body phase will deliver its
    /// pending intervention.
    #[must_use]
    pub fn has_pending_append_decision(&self) -> bool {
        self.pending_append.is_some()
    }

    fn decision(&mut self, phase: Phase, at_append: bool) -> Result<OwnedDecision, &'static str> {
        let native = self.inner.intervention();
        if !native.reported || !native.disruptive {
            return Ok(OwnedDecision::from(decision::Decision {
                phase,
                ..decision::Decision::new()
            }));
        }
        if native.pause {
            return Err("engine pause is unsupported by the connector");
        }
        let url = native
            .url
            .as_deref()
            .map(std::str::from_utf8)
            .transpose()
            .map_err(|_| "engine redirect contains non-UTF-8 data")?;
        let log = native.log_lossy();
        let intervention = intervention::make(
            i32::from(native.disruptive),
            native.status,
            url,
            log.as_deref(),
        );
        // Retained native_decision uses one fixed public explanation for every
        // disruptive rule/limit. The native log remains a separate input for
        // rule identity and limit classification; never copy it into reason.
        let reason = Some("ModSecurity rule requested an intervention");
        if intervention::is_request_body_limit_rejection(phase, Some(&intervention)) {
            return Ok(OwnedDecision::from(decision::Decision::request_body_limit(
                native.status,
                reason,
            )));
        }
        let mut id = [0; MAX_RULE_ID_LENGTH + 1];
        let rule = native
            .log
            .as_deref()
            .filter(|message| rule_id::extract_from_message(message, &mut id) == Extraction::Found)
            .and_then(|_| {
                std::ffi::CStr::from_bytes_until_nul(&id)
                    .ok()?
                    .to_str()
                    .ok()
            });
        if intervention::is_response_body_limit_rejection(
            phase,
            Some(&intervention),
            rule,
            i32::from(at_append),
            i32::from(!at_append),
        ) {
            return Ok(OwnedDecision::from(
                decision::Decision::response_body_limit(reason),
            ));
        }
        Ok(OwnedDecision::from(decision::from_intervention(
            Some(&intervention),
            phase,
            rule,
            reason,
        )))
    }

    fn report(&mut self, phase: Phase, out: Option<&mut OwnedDecision>, error: &mut Error) -> i32 {
        match self.decision(phase, false) {
            Ok(decision) => {
                if let Some(out) = out {
                    *out = decision;
                }
                1
            }
            Err(message) => failure(error, message),
        }
    }

    fn append(&mut self, data: &[u8], response: bool, error: &mut Error) -> i32 {
        let (phase, appended) = if response {
            (Phase::ResponseBody, self.inner.append_response_body(data))
        } else {
            (Phase::RequestBody, self.inner.append_request_body(data))
        };
        match appended {
            Err(cause) => return failure(error, cause.to_string()),
            Ok(BodyAppend::LimitReachedProcessPartial) if !response => {
                self.request_partial_observed = true
            }
            Ok(_) => {}
        }
        // A body Reject can accompany a successful append. Preserve the
        // one-shot decision for the Core finish callback.
        match self.decision(phase, true) {
            Ok(decision) => {
                self.pending_append =
                    decision::is_disruptive(Some(&decision.view())).then_some(decision);
                1
            }
            Err(message) => failure(error, message),
        }
    }

    fn finish(
        &mut self,
        response: bool,
        out: Option<&mut OwnedDecision>,
        error: &mut Error,
    ) -> i32 {
        if let Some(pending) = self.pending_append.take() {
            if let Some(out) = out {
                *out = pending;
            }
            return 1;
        }
        let (phase, completed) = if response {
            (Phase::ResponseBody, self.inner.process_response_body())
        } else {
            (Phase::RequestBody, self.inner.process_request_body())
        };
        if let Err(cause) = completed {
            return failure(error, cause.to_string());
        }
        self.report(phase, out, error)
    }
}

impl Ops for NativeOps {
    type RulesSet = RuleSet;
    type Transaction<'r> = NativeTransaction<'r>;

    fn provides(&self, callback: Callback) -> bool {
        !matches!(
            callback,
            Callback::ProcessRequestBody | Callback::ProcessResponseBody
        )
    }

    fn init(&mut self, error: &mut Error) -> i32 {
        if self.engine.is_some() {
            return 1;
        }
        let owner = match ProcessOwner::claim() {
            Ok(owner) => owner,
            Err(cause) => return failure(error, cause),
        };
        let engine = match NativeEngine::new() {
            Ok(engine) => engine,
            Err(cause) => return failure(error, cause.to_string()),
        };
        let identity = engine.who_am_i().unwrap_or_default();
        if engine_version(&identity).is_none_or(|version| version < (3, 0, 18)) {
            return failure(
                error,
                "loaded libModSecurity is not version 3.0.18 or newer",
            );
        }
        if let Err(cause) = engine.set_connector_info(self.connector) {
            return failure(error, cause.to_string());
        }
        log::info!("{} loaded {identity}", self.connector);
        self.engine = Some(Rc::new(NativeInstance {
            engine,
            _owner: owner,
        }));
        1
    }

    fn cleanup(&mut self) {
        self.engine = None;
    }

    fn create_rules_set(&mut self, error: &mut Error) -> Option<RuleSet> {
        RuleSet::new()
            .map_err(|cause| failure(error, cause.to_string()))
            .ok()
    }

    fn new_transaction<'r>(
        &'r self,
        rules: &'r RuleSet,
        id: Option<&str>,
        error: &mut Error,
    ) -> Option<NativeTransaction<'r>> {
        let Some(instance) = self.engine.as_ref() else {
            failure(error, "native engine is uninitialized");
            return None;
        };
        let engine = &instance.engine;
        let inner = match id {
            Some(id) => Transaction::new_with_id(engine, rules, id),
            None => Transaction::new(engine, rules),
        }
        .map_err(|cause| failure(error, cause.to_string()))
        .ok()?;
        Some(NativeTransaction {
            inner,
            pending_append: None,
            request_partial_observed: false,
        })
    }

    fn process_connection(
        &self,
        transaction: &mut Self::Transaction<'_>,
        request: Option<&Request<'_>>,
        out: Option<&mut OwnedDecision>,
        error: &mut Error,
    ) -> i32 {
        let Some(
            request @ Request {
                method: Some(method),
                uri: Some(uri),
                http_version: Some(version),
                hostname: Some(hostname),
                ..
            },
        ) = request
        else {
            return failure(error, "missing request metadata");
        };
        let (Some(client), Some(server)) = (request.client.address, request.server.address) else {
            return failure(error, "missing request connection endpoints");
        };
        let operation = (|| -> Result<(), modsecurity_rs::Error> {
            transaction.inner.process_connection(
                client,
                request.client.port,
                server,
                request.server.port,
            )?;
            transaction.inner.process_uri_bytes(
                uri,
                method.as_bytes(),
                version.strip_prefix(b"HTTP/").unwrap_or(version),
            )?;
            transaction.inner.set_request_hostname_bytes(hostname)
        })();
        if result(operation, error) == 0 {
            return 0;
        }
        transaction.report(Phase::Uri, out, error)
    }

    fn process_request_headers(
        &self,
        transaction: &mut Self::Transaction<'_>,
        request: Option<&Request<'_>>,
        out: Option<&mut OwnedDecision>,
        error: &mut Error,
    ) -> i32 {
        let Some(request) = request else {
            return failure(error, "missing request");
        };
        let operation = (|| -> Result<(), modsecurity_rs::Error> {
            for header in request.headers {
                transaction
                    .inner
                    .add_request_header(header.name, header.value.unwrap_or_default())?;
            }
            transaction.inner.process_request_headers()
        })();
        if result(operation, error) == 0 {
            return 0;
        }
        transaction.report(Phase::RequestHeaders, out, error)
    }

    fn append_request_body(
        &self,
        transaction: &mut Self::Transaction<'_>,
        data: &[u8],
        error: &mut Error,
    ) -> i32 {
        transaction.append(data, false, error)
    }

    fn finish_request_body(
        &self,
        transaction: &mut Self::Transaction<'_>,
        out: Option<&mut OwnedDecision>,
        error: &mut Error,
    ) -> i32 {
        transaction.finish(false, out, error)
    }

    fn process_response_headers(
        &self,
        transaction: &mut Self::Transaction<'_>,
        response: Option<&Response<'_>>,
        out: Option<&mut OwnedDecision>,
        error: &mut Error,
    ) -> i32 {
        let Some(Response {
            status,
            http_version: Some(version),
            headers,
            ..
        }) = response
        else {
            return failure(error, "missing response metadata");
        };
        let operation = (|| -> Result<(), modsecurity_rs::Error> {
            for header in *headers {
                transaction
                    .inner
                    .add_response_header(header.name, header.value.unwrap_or_default())?;
            }
            transaction.inner.process_response_headers_bytes(
                *status,
                version.strip_prefix(b"HTTP/").unwrap_or(version),
            )
        })();
        if result(operation, error) == 0 {
            return 0;
        }
        transaction.report(Phase::ResponseHeaders, out, error)
    }

    fn append_response_body(
        &self,
        transaction: &mut Self::Transaction<'_>,
        data: &[u8],
        error: &mut Error,
    ) -> i32 {
        transaction.append(data, true, error)
    }

    fn finish_response_body(
        &self,
        transaction: &mut Self::Transaction<'_>,
        out: Option<&mut OwnedDecision>,
        error: &mut Error,
    ) -> i32 {
        transaction.finish(true, out, error)
    }

    fn process_logging(&self, transaction: &mut Self::Transaction<'_>, error: &mut Error) -> i32 {
        result(transaction.inner.process_logging(), error)
    }
}

impl RuntimeOps for NativeOps {
    fn rules_add_inline(&self, rules_set: &mut RuleSet, rules: &str) -> bool {
        rules_set.add_plain(rules).is_ok()
    }

    fn rules_add_file(&self, rules_set: &mut RuleSet, path: &str) -> bool {
        rules_set.add_file(path).is_ok()
    }

    fn request_body_length(&self, transaction: &NativeTransaction<'_>) -> usize {
        transaction.inner.request_body_length()
    }

    fn request_partial_observed(&self, transaction: &NativeTransaction<'_>) -> bool {
        transaction.request_partial_observed
    }
}
