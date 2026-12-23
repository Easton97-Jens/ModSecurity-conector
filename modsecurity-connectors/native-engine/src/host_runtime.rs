// SPDX-License-Identifier: Apache-2.0
//! Thread-owned Core runtime and original transaction lifetimes for native hosts.
#![forbid(unsafe_code)]

use crate::{NativeOps, NativeOpsWeak};
use modsecurity_core::{
    decision::OwnedDecision,
    error::{Error, ErrorCode},
    modsecurity_engine::Ops,
    profile_registry,
    request::Request,
    runtime::connector_runtime::{Runtime, RuntimeConfig, RuntimeTransaction},
    transaction_contract::{ErrorClass, PHASE_MASK_ALL},
};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

thread_local! {
    // Weak seeds do not keep an engine alive or resurrect process ownership.
    // Separate connector identities never reuse one another's native seed.
    static ENGINE_SEEDS: RefCell<BTreeMap<&'static str, NativeOpsWeak>> = const { RefCell::new(BTreeMap::new()) };
}

/// A configuration owner on the actual native engine thread.
/// Independent configurations retain separate rulesets; clones share a runtime.
///
/// ```compile_fail
/// fn require_send<T: Send>() {}
/// require_send::<modsecurity_connector_native_engine::host_runtime::HostRuntime>();
/// ```
/// ```compile_fail
/// fn require_sync<T: Sync>() {}
/// require_sync::<modsecurity_connector_native_engine::host_runtime::HostRuntime>();
/// ```
#[derive(Clone)]
pub struct HostRuntime {
    runtime: Rc<Runtime<NativeOps>>,
}

impl HostRuntime {
    /// Validate and load an exact canonical native profile.
    /// No engine handle is transferred to another thread or process here.
    ///
    /// # Errors
    /// Profile/configuration mismatch, Core policy, native startup or rules
    /// loading failed. Another thread's live engine cannot be borrowed.
    pub fn prepare(configuration: RuntimeConfig, profile_name: &str) -> Result<Self, String> {
        let profile =
            *profile_registry::find(profile_name).ok_or("missing canonical native host profile")?;
        if profile.direct_phase_mask != PHASE_MASK_ALL || profile.companion_phase_mask != 0 {
            return Err("native host runtime requires an entirely direct phase route".into());
        }
        let connector = profile
            .connector_id
            .ok_or("missing native connector identity")?;
        let integration = profile
            .host_adapter_id
            .ok_or("missing native adapter identity")?;
        if configuration.connector_name() != connector {
            return Err("native host configuration belongs to another connector".into());
        }
        let mut ops = ENGINE_SEEDS
            .with(|slot| {
                slot.borrow()
                    .get(connector)
                    .and_then(NativeOpsWeak::upgrade)
            })
            .unwrap_or_else(|| NativeOps::new(connector));
        let seed = if configuration.snapshot().enabled {
            let mut error = Error::new(ErrorCode::None);
            if ops.init(&mut error) == 0 {
                return Err(error
                    .message
                    .unwrap_or_else(|| "cannot initialize the native host engine".into()));
            }
            Some(ops.downgrade().map_err(str::to_owned)?)
        } else {
            None
        };
        let mut runtime = Runtime::from_configuration(configuration, |_| ops)?;
        if !runtime.set_transaction_profile(profile)
            || !runtime.set_event_integration_mode(integration)
        {
            return Err("unsupported native host runtime profile or phase-4 policy".into());
        }
        if let Some(seed) = seed {
            ENGINE_SEEDS.with(|slot| {
                slot.borrow_mut().insert(connector, seed);
            });
        }
        Ok(Self {
            runtime: Rc::new(runtime),
        })
    }

    /// The validated configuration used by this owner.
    #[must_use]
    pub fn configuration(&self) -> &RuntimeConfig {
        self.runtime.configuration()
    }

    /// Begin P1 on the original Core streaming transaction.
    /// Identity must come from the host, never an untrusted request header.
    ///
    /// # Errors
    /// Core admission, request/identity validation, native setup or P1 failed.
    pub fn begin(
        &self,
        request: &Request<'_>,
        identity: &str,
        trusted_run_id: Option<&str>,
        decision: &mut OwnedDecision,
    ) -> Result<HostSession, Error> {
        let session = Session::try_new(Rc::clone(&self.runtime), |runtime| match trusted_run_id {
            Some(run_id) => runtime.transaction_begin_request_stream_with_trusted_run_id(
                request,
                Some(identity),
                run_id,
                decision,
            ),
            None => runtime.transaction_begin_request_stream(request, Some(identity), decision),
        })?;
        Ok(HostSession { session })
    }
}

type Transaction<'a> = RuntimeTransaction<'a, NativeOps>;
self_cell::self_cell!(
    struct Session {
        owner: Rc<Runtime<NativeOps>>,
        #[not_covariant]
        dependent: Transaction,
    }
);

/// An original native transaction that retains its runtime through cleanup.
/// Core owns policy and exactly-once finalization. Dropping an unfinished owner
/// records an unknown connector failure without inventing client abort or EOS.
///
/// ```compile_fail
/// fn require_send<T: Send>() {}
/// require_send::<modsecurity_connector_native_engine::host_runtime::HostSession>();
/// ```
/// ```compile_fail
/// fn require_sync<T: Sync>() {}
/// require_sync::<modsecurity_connector_native_engine::host_runtime::HostSession>();
/// ```
pub struct HostSession {
    session: Session,
}

impl Drop for HostSession {
    fn drop(&mut self) {
        self.session.with_dependent_mut(|_, transaction| {
            let snapshot = transaction.snapshot();
            if !snapshot.finished && snapshot.contract.error_class == ErrorClass::None {
                let _ = transaction.fail(ErrorClass::Connector);
            }
        });
    }
}

impl HostSession {
    /// Inspect the original transaction on its owner thread.
    pub fn with_transaction<R>(&self, call: impl FnOnce(&Transaction<'_>) -> R) -> R {
        self.session
            .with_dependent(|_, transaction| call(transaction))
    }

    /// Run one bounded operation before any potentially reentrant host action.
    pub fn with_transaction_mut<R>(&mut self, call: impl FnOnce(&mut Transaction<'_>) -> R) -> R {
        self.session
            .with_dependent_mut(|_, transaction| call(transaction))
    }
}
