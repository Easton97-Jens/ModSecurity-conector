// SPDX-License-Identifier: Apache-2.0
//! Minimal ModSecurity engine binding for the ext_authz proof of concept.
//!
//! `modsecurity-rs` exposes `Engine`, `RuleSet` and `Transaction` as `!Send`/`!Sync`
//! because libModSecurity keeps process-wide state. The crate itself serializes
//! every call through a process-wide `RwLock`, so transactions on different
//! threads run in parallel. We therefore keep one engine per worker thread in a
//! `thread_local!` cell; the connector name is fixed for the process.

use std::cell::RefCell;
use std::sync::OnceLock;

use modsecurity_rs::{Engine, RuleSet, Transaction};

/// Connector identity reported to libModSecurity.
const CONNECTOR: &str = "envoy-ext-authz";

thread_local! {
    /// One engine per thread, lazily initialized on first use.
    static ENGINE: RefCell<OnceLock<Engine>> = const { RefCell::new(OnceLock::new()) };
    /// One rules set per thread, lazily initialized on first use.
    static RULES: RefCell<OnceLock<RuleSet>> = const { RefCell::new(OnceLock::new()) };
}

/// Initialize the per-thread engine and rules from `rules_file`.
///
/// Must be called once before [`inspect`] is used.
pub fn init(rules_file: &str) -> Result<(), String> {
    let engine = Engine::new().map_err(|error| format!("engine init: {error}"))?;
    engine
        .set_connector_info(CONNECTOR)
        .map_err(|error| format!("connector info: {error}"))?;
    let rules = RuleSet::new().map_err(|error| format!("rule set: {error}"))?;
    rules
        .add_file(rules_file)
        .map_err(|error| format!("load rules {rules_file}: {error}"))?;

    ENGINE.with(|cell| {
        cell.borrow_mut()
            .set(engine)
            .map_err(|_| "engine already initialized".to_string())
    })?;
    RULES.with(|cell| {
        cell.borrow_mut()
            .set(rules)
            .map_err(|_| "rules already initialized".to_string())
    })?;
    Ok(())
}

/// Borrow the per-thread engine and rules for one inspection.
fn with_engine<F, R>(f: F) -> Result<R, String>
where
    F: FnOnce(&Engine, &RuleSet) -> Result<R, String>,
{
    let mut result: Option<Result<R, String>> = None;
    ENGINE
        .with(|engine_cell| {
            let engine_binding = engine_cell.borrow();
            let engine = engine_binding.get().ok_or("engine not initialized")?;
            RULES
                .with(|rules_cell| {
                    let rules_binding = rules_cell.borrow();
                    let rules = rules_binding.get().ok_or("rules not initialized")?;
                    result = Some(f(engine, rules));
                    Ok::<(), String>(())
                })
                .map_err(|e| e.to_string())?;
            Ok::<(), String>(())
        })
        .map_err(|e| e.to_string())?;
    result.ok_or("engine not initialized".to_string())?
}

/// Decision returned by the ModSecurity inspection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Let the request through.
    Allow,
    /// Reject the request with the given HTTP status.
    Deny { status: u16 },
}

/// Inspect one request and return an Allow/Deny decision.
///
/// Runs the ModSecurity request phases (connection, URI, request headers) and
/// reports a disruptive intervention as Deny. Everything else is Allow.
pub fn inspect(uri: &str, method: &str, headers: &[(&str, &str)]) -> Result<Decision, String> {
    with_engine(|engine, rules| {
        let mut txn =
            Transaction::new(engine, rules).map_err(|error| format!("transaction: {error}"))?;
        txn.process_connection("127.0.0.1", 12345, "127.0.0.1", 80)
            .map_err(|error| format!("process_connection: {error}"))?;
        txn.process_uri(uri, method, "HTTP/1.1")
            .map_err(|error| format!("process_uri: {error}"))?;
        for (name, value) in headers {
            txn.add_request_header(name.as_bytes(), value.as_bytes())
                .map_err(|error| format!("add_request_header {name}: {error}"))?;
        }
        txn.process_request_headers()
            .map_err(|error| format!("process_request_headers: {error}"))?;

        let intervention = txn.intervention();
        if intervention.reported && intervention.disruptive {
            Ok(Decision::Deny {
                status: intervention.status as u16,
            })
        } else {
            Ok(Decision::Allow)
        }
    })
}
