// SPDX-License-Identifier: Apache-2.0
//! One native owner per Apache child. Only owned data crosses its mailbox.
#![forbid(unsafe_code)]

mod client;
mod data;
pub(crate) use client::{Client, Owner, Transaction};

use crate::config::{RuleSource, ServerPolicy};
use modsecurity_connector_native_engine::{NativeOps, PreparedRules};
use modsecurity_core::{
    decision::OwnedDecision,
    error::{Error, ErrorCode},
    request::Request,
    runtime::connector_runtime::{PreparedEvents, Runtime, RuntimeTransaction},
    transaction_contract::{ErrorClass, Profile, PHASE_MASK_ALL},
};
use std::{
    collections::BTreeMap,
    rc::Rc,
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

pub(crate) fn next_identity(counter: &std::sync::atomic::AtomicU64) -> Option<u64> {
    use std::sync::atomic::Ordering;
    let mut previous = counter.load(Ordering::Relaxed);
    loop {
        let next = previous.checked_add(1)?;
        match counter.compare_exchange_weak(previous, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return Some(next),
            Err(actual) => previous = actual,
        }
    }
}

const PROFILE: Profile<'static> = Profile {
    profile_id: 1,
    profile_name: Some("apache"),
    connector_id: Some("apache"),
    host_adapter_id: Some("native-httpd-module"),
    direct_phase_mask: PHASE_MASK_ALL,
    companion_phase_mask: 0,
    strict_post_commit_action: 1,
    private_default_binding: 0,
};
const MAX_ACTIVE: usize = 1024;
const CLEANUP_NONE: u8 = 0;
const CLEANUP_FINISH: u8 = 1;
const CLEANUP_CANCEL: u8 = 2;
const CLEANUP_FAIL: u8 = 3;

#[cfg(test)]
pub(crate) static NATIVE_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[derive(Clone)]
pub(crate) struct ServerSpec {
    pub id: u64,
    pub policy: ServerPolicy,
    pub events: BTreeMap<Option<String>, PreparedEvents>,
}

#[derive(Clone)]
pub(crate) struct Fragment {
    pub id: u64,
    pub rules: Vec<RuleSource>,
}

#[derive(Clone)]
pub(crate) struct Configuration {
    pub servers: Vec<ServerSpec>,
    pub fragments: Vec<Fragment>,
}

fn unavailable() -> Error {
    Error::with(
        ErrorCode::RuntimeUnavailable,
        "Apache native owner is unavailable",
        "apache",
    )
}

fn load(ops: &mut NativeOps, sources: &[RuleSource]) -> Result<PreparedRules, String> {
    let mut rules = ops.prepare_rules()?;
    for source in sources {
        match source {
            RuleSource::Inline(value) => rules.add_inline(value),
            RuleSource::File(path) => rules.add_file(path),
        }
        .map_err(|_| "Apache rule source was rejected".to_owned())?;
    }
    Ok(rules)
}

/// Also used by directive parsing: reject invalid fragments before serving.
pub(crate) fn validate_fragment(sources: &[RuleSource]) -> Result<(), String> {
    let mut ops = NativeOps::new("apache");
    drop(load(&mut ops, sources)?);
    Ok(())
}

fn configure(mut runtime: Runtime<NativeOps>) -> Result<Rc<Runtime<NativeOps>>, String> {
    if !runtime.set_transaction_profile(PROFILE)
        || !runtime.set_event_integration_mode(crate::INTEGRATION_MODE)
    {
        return Err("invalid Apache runtime profile".into());
    }
    Ok(Rc::new(runtime))
}

struct ServerRuntime {
    spec: ServerSpec,
    prepared: Option<PreparedRules>,
    runtime: Rc<Runtime<NativeOps>>,
}

type NativeTransaction<'a> = RuntimeTransaction<'a, NativeOps>;
self_cell::self_cell!(
    struct Session {
        owner: Rc<Runtime<NativeOps>>,
        #[not_covariant]
        dependent: NativeTransaction,
    }
);

struct Active {
    session: Session,
    budget: Duration,
    cleanup: Arc<AtomicU8>,
}

impl Active {
    fn call<T>(
        &mut self,
        call: impl FnOnce(&mut NativeTransaction<'_>) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let started = Instant::now();
        let result = self.session.with_dependent_mut(|_, tx| call(tx));
        if result.is_ok() && !self.budget.is_zero() && started.elapsed() > self.budget {
            let _ = self.session.with_dependent_mut(|_, tx| tx.timeout());
            return Err(Error::with(
                ErrorCode::Timeout,
                "engine call exceeded post-return budget",
                "apache",
            ));
        }
        result
    }
}

/// Constructed, used and destroyed only on its native owner thread.
struct State {
    // Drop transactions/rules before the last engine reference.
    active: BTreeMap<u64, Active>,
    servers: BTreeMap<u64, ServerRuntime>,
    fragments: BTreeMap<u64, PreparedRules>,
    ops: NativeOps,
}

impl State {
    fn prepare(configuration: Configuration) -> Result<Self, String> {
        let mut state = Self {
            active: BTreeMap::new(),
            servers: BTreeMap::new(),
            fragments: BTreeMap::new(),
            ops: NativeOps::new("apache"),
        };
        for source in configuration.fragments {
            let rules = load(&mut state.ops, &source.rules)?;
            if state.fragments.insert(source.id, rules).is_some() {
                return Err("duplicate Apache rule fragment".into());
            }
        }
        for spec in configuration.servers {
            let prepared = if spec.policy.rules.is_empty() {
                None
            } else {
                Some(load(&mut state.ops, &spec.policy.rules)?)
            };
            let events = spec
                .events
                .get(&spec.policy.phase4_log_path)
                .ok_or("Apache server events were not prepared")?;
            // A disabled server does not call the engine factory. An enabled
            // server necessarily initialized ops while loading its rules.
            let ops = if spec.policy.enable == Some(true) {
                state.ops.share().map_err(str::to_owned)?
            } else {
                NativeOps::new("apache")
            };
            let runtime = Runtime::from_prepared_rules(
                spec.policy.runtime_configuration()?,
                |_| ops,
                |ops, rules, _| {
                    if let Some(source) = &prepared {
                        ops.merge_prepared_rules(rules, source)?;
                    }
                    Ok(())
                },
                events,
            )?;
            let id = spec.id;
            let entry = ServerRuntime {
                spec,
                prepared,
                runtime: configure(runtime)?,
            };
            if state.servers.insert(id, entry).is_some() {
                return Err("duplicate Apache server identity".into());
            }
        }
        Ok(state)
    }

    fn runtime(
        &self,
        server: u64,
        policy: &ServerPolicy,
        fragments: &[u64],
    ) -> Result<Rc<Runtime<NativeOps>>, String> {
        let server = self
            .servers
            .get(&server)
            .ok_or("missing Apache server owner")?;
        if policy == &server.spec.policy && fragments.is_empty() {
            return Ok(Rc::clone(&server.runtime));
        }
        let events = server
            .spec
            .events
            .get(&policy.phase4_log_path)
            .ok_or("Apache scope event destination is not prepared")?;
        let ops = self.ops.share().map_err(str::to_owned)?;
        let runtime = Runtime::from_prepared_rules(
            policy.runtime_configuration()?,
            |_| ops,
            |ops, rules, _| {
                if let Some(source) = &server.prepared {
                    ops.merge_prepared_rules(rules, source)?;
                }
                for id in fragments {
                    let source = self
                        .fragments
                        .get(id)
                        .ok_or("Apache rule source is not prepared")?;
                    ops.merge_prepared_rules(rules, source)?;
                }
                Ok(())
            },
            events,
        )?;
        configure(runtime)
    }

    #[allow(clippy::too_many_arguments)]
    fn begin(
        &mut self,
        token: u64,
        server: u64,
        policy: &ServerPolicy,
        fragments: &[u64],
        request: &Request<'_>,
        identity: &str,
        run_id: Option<&str>,
        budget_ms: u32,
        cleanup: Arc<AtomicU8>,
    ) -> Result<(OwnedDecision, String), Error> {
        if self.active.len() >= MAX_ACTIVE || self.active.contains_key(&token) {
            return Err(unavailable());
        }
        let runtime = self
            .runtime(server, policy, fragments)
            .map_err(|_| unavailable())?;
        let mut decision = OwnedDecision::new();
        let started = Instant::now();
        let session = Session::try_new(runtime, |runtime| match run_id {
            Some(run) => runtime.transaction_begin_request_stream_with_trusted_run_id(
                request,
                Some(identity),
                run,
                &mut decision,
            ),
            None => {
                runtime.transaction_begin_request_stream(request, Some(identity), &mut decision)
            }
        })?;
        let mut active = Active {
            session,
            budget: Duration::from_millis(u64::from(budget_ms)),
            cleanup,
        };
        if !active.budget.is_zero() && started.elapsed() > active.budget {
            let _ = active.session.with_dependent_mut(|_, tx| tx.timeout());
            return Err(Error::with(
                ErrorCode::Timeout,
                "engine call exceeded post-return budget",
                "apache",
            ));
        }
        let identity = active
            .session
            .with_dependent(|_, tx| tx.transaction_id().to_owned());
        self.active.insert(token, active);
        Ok((decision, identity))
    }

    fn call<T>(
        &mut self,
        token: u64,
        call: impl FnOnce(&mut NativeTransaction<'_>) -> Result<T, Error>,
    ) -> Result<T, Error> {
        self.active
            .get_mut(&token)
            .ok_or_else(unavailable)?
            .call(call)
    }

    fn finish(&mut self, token: u64, cancel: bool) -> Result<(), Error> {
        let Some(mut active) = self.active.remove(&token) else {
            return Ok(());
        };
        active.session.with_dependent_mut(|_, tx| {
            if cancel {
                let _ = tx.cancel(false);
            }
            tx.finish()
        })
    }

    fn discard(&mut self, token: u64) {
        if let Some(mut active) = self.active.remove(&token) {
            active.session.with_dependent_mut(|_, tx| {
                let _ = tx.fail(ErrorClass::Connector);
                let _ = tx.finish();
            });
        }
    }

    /// One metadata intent per admitted transaction is independent of the full
    /// payload queue. Only this owner ever touches the original native session.
    fn reap_deferred(&mut self) {
        let pending: Vec<_> = self
            .active
            .iter()
            .filter_map(|(&token, active)| {
                let intent = active.cleanup.load(Ordering::Acquire);
                (intent != CLEANUP_NONE).then_some((token, intent))
            })
            .collect();
        for (token, intent) in pending {
            let result = match intent {
                CLEANUP_FINISH => self.finish(token, false),
                CLEANUP_CANCEL => self.finish(token, true),
                _ => {
                    self.discard(token);
                    Ok(())
                }
            };
            if result.is_err() {
                eprintln!("Rust ModSecurity native owner deferred cleanup failed");
            }
        }
    }
}

impl Drop for State {
    fn drop(&mut self) {
        self.reap_deferred();
        while let Some((&token, _)) = self.active.first_key_value() {
            self.discard(token);
        }
    }
}

pub(crate) fn validate_configuration(configuration: Configuration) -> Result<(), String> {
    drop(State::prepare(configuration)?);
    Ok(())
}
