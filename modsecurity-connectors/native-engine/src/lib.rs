// SPDX-License-Identifier: Apache-2.0
//! Binding of the Core streaming phase callbacks to the safe engine wrapper.
//!
//! This crate sits at the FFI boundary to libModSecurity (via `modsecurity-rs`)
//! and therefore contains a bounded `unsafe` exception: the `Send`/`Sync`
//! implementations for [`LoadedEngine`] are required because NGINX worker
//! processes each load the module independently and never share this value
//! across threads. All engine access is serialized by `modsecurity-rs`'s
//! process-wide `RwLock`. This is the only `unsafe` in this crate and is
//! audited as part of the FFI boundary.

#![allow(unsafe_code)]

use std::sync::{Arc, Mutex, OnceLock};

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
};
use modsecurity_rs::{Engine as NativeEngine, RuleSet, Transaction};

static ENGINE_OWNER: OnceLock<Arc<Mutex<()>>> = OnceLock::new();

/// One native engine and its loaded rules, owned by a single process.
///
/// NGINX loads this module once per worker process, so a process-wide engine
/// is correct. The struct is `Send + Sync` because NGINX worker processes are
/// separate OS processes and never share this value across threads; the
/// `modsecurity-rs` FFI layer serializes all engine access through its own
/// process-wide `RwLock`.
pub struct LoadedEngine {
    engine: Engine<NativeOps>,
    _owner: Arc<Mutex<()>>,
}

unsafe impl Send for LoadedEngine {}
unsafe impl Sync for LoadedEngine {}

impl LoadedEngine {
    /// Loads a rule file with an audit identity specific to the host connector.
    ///
    /// # Errors
    /// Fails if another engine already owns this process, the native library is
    /// incompatible, initialization fails, or the rules cannot be loaded.
    pub fn load(connector: &'static str, rules_file: &str) -> Result<Self, String> {
        let owner = ENGINE_OWNER
            .get_or_init(|| Arc::new(Mutex::new(())))
            .clone();
        // Claim exclusive ownership for this process.
        let _guard = owner
            .try_lock()
            .map_err(|_| "a connector ModSecurity engine already owns this process")?;
        // Intentionally drop the guard after claiming: the `Arc` held by
        // `LoadedEngine` is the proof of ownership, and the process-wide
        // `RwLock` in `modsecurity-rs` serializes engine access.
        drop(_guard);

        let mut loaded = Self {
            engine: Engine::new(NativeOps {
                engine: None,
                connector,
            }),
            _owner: owner,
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
    engine: Option<NativeEngine>,
    connector: &'static str,
}

/// Native transaction held by the Core phase controller.
pub struct NativeTransaction<'a> {
    inner: Transaction<'a>,
    pending_append: Option<OwnedDecision>,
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
            return Ok(OwnedDecision::new());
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
        if intervention::is_request_body_limit_rejection(phase, Some(&intervention)) {
            return Ok(OwnedDecision::from(decision::Decision::request_body_limit(
                native.status,
                None,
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
                decision::Decision::response_body_limit(None),
            ));
        }
        Ok(OwnedDecision::from(decision::from_intervention(
            Some(&intervention),
            phase,
            rule,
            None,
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
        if let Err(cause) = appended {
            return failure(error, cause.to_string());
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
        let engine = match NativeEngine::new() {
            Ok(engine) => engine,
            Err(cause) => return failure(error, cause.to_string()),
        };
        let identity = engine.who_am_i().unwrap_or_default();
        if !engine_version(&identity).is_some_and(|version| version >= (3, 0, 18)) {
            return failure(
                error,
                "loaded libModSecurity is not version 3.0.18 or newer",
            );
        }
        if let Err(cause) = engine.set_connector_info(self.connector) {
            return failure(error, cause.to_string());
        }
        log::info!("{} loaded {identity}", self.connector);
        self.engine = Some(engine);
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
        let Some(engine) = self.engine.as_ref() else {
            failure(error, "native engine is uninitialized");
            return None;
        };
        let inner = match id {
            Some(id) => Transaction::new_with_id(engine, rules, id),
            None => Transaction::new(engine, rules),
        }
        .map_err(|cause| failure(error, cause.to_string()))
        .ok()?;
        Some(NativeTransaction {
            inner,
            pending_append: None,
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
            transaction.inner.process_uri(
                uri,
                method,
                version.strip_prefix("HTTP/").unwrap_or(version),
            )?;
            transaction.inner.set_request_hostname(hostname)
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
            transaction
                .inner
                .process_response_headers(*status, version.strip_prefix("HTTP/").unwrap_or(version))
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
