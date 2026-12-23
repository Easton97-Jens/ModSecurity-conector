// SPDX-License-Identifier: Apache-2.0
//! Shared Runtime and transaction ownership on the sidecar's local executor.

use modsecurity_connector_native_engine::NativeOps;
use modsecurity_core::{
    body_policy::BodyMode,
    decision::OwnedDecision,
    error::Error,
    profile_registry,
    request::Request,
    runtime::connector_runtime::{Runtime, RuntimeConfig, RuntimeTransaction, TransactionSnapshot},
    transaction_contract::ErrorClass,
};
use tokio::time::Instant;
use zeroize::Zeroizing;

pub(super) enum Selection {
    Rules(String),
    Configuration(String),
}

pub(super) struct Backend {
    runtime: Runtime<NativeOps>,
    run_id: Option<Zeroizing<String>>,
}

impl Backend {
    pub(super) fn configuration(&self) -> &RuntimeConfig {
        self.runtime.configuration()
    }

    pub(super) fn error_status(&self, error: &Error) -> u16 {
        eprintln!(
            "lighttpd_stock_sidecar: Runtime operation failed ({:?})",
            error.code
        );
        let status = modsecurity_core::runtime::connector_runtime::error_http_status(
            Some(self.configuration()),
            error.code,
        );
        u16::try_from(status)
            .ok()
            .filter(|status| (100..=599).contains(status))
            .unwrap_or(500)
    }

    pub(super) fn load(selection: Selection) -> Result<Self, String> {
        let run_id = match std::env::var("MSCONNECTOR_LIGHTTPD_STOCK_RUN_ID") {
            Ok(value) if value.is_empty() => None,
            Ok(value)
                if value.len() <= 80
                    && value.bytes().all(|byte| {
                        byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')
                    }) =>
            {
                Some(Zeroizing::new(value))
            }
            Err(std::env::VarError::NotPresent) => None,
            _ => return Err("invalid operator stock-lighttpd run identifier".to_owned()),
        };
        let native = match selection {
            Selection::Rules(rules) => RuntimeConfig::from_pairs(
                "lighttpd",
                &[
                    ("enabled", "on"),
                    ("rules_file", &rules),
                    ("transaction_id_header", "x-request-id"),
                    ("request_body_mode", "streaming"),
                    ("response_body_mode", "streaming"),
                    ("phase4_mode", "off"),
                ],
            )
            .and_then(|configuration| {
                Runtime::from_configuration(configuration, |_| NativeOps::new("lighttpd"))
            }),
            Selection::Configuration(path) => {
                Runtime::create("lighttpd", &path, |_| NativeOps::new("lighttpd"))
            }
        };
        let mut runtime =
            native.map_err(|_| "native Runtime configuration/rules startup failed".to_owned())?;
        if runtime.configuration().request_body_mode() != BodyMode::Streaming
            || runtime.configuration().response_body_mode() != BodyMode::Streaming
        {
            return Err(
                "stock-lighttpd requires streaming request and response body modes".to_owned(),
            );
        }
        let profile = *profile_registry::find("lighttpd-stock")
            .ok_or("canonical stock-lighttpd profile is missing")?;
        if !runtime.set_event_integration_mode("stock-lighttpd-sidecar")
            || !runtime.set_transaction_profile(profile)
        {
            return Err("canonical stock-lighttpd profile setup failed".to_owned());
        }
        Ok(Self { runtime, run_id })
    }

    pub(super) fn begin<'a>(
        &'a self,
        request: &Request<'_>,
        decision: &mut OwnedDecision,
        deadline: Instant,
    ) -> Result<Session<'a>, Error> {
        let transaction = if let Some(run_id) = &self.run_id {
            self.runtime
                .transaction_begin_request_stream_with_trusted_run_id(
                    request, None, run_id, decision,
                )
        } else {
            self.runtime
                .transaction_begin_request_stream(request, None, decision)
        }?;
        Ok(Session {
            transaction: Some(transaction),
            deadline,
        })
    }
}

pub(super) struct Session<'a> {
    transaction: Option<RuntimeTransaction<'a, NativeOps>>,
    deadline: Instant,
}

impl<'a> Session<'a> {
    pub(super) fn cancel(&mut self, upstream: bool) {
        if let Some(transaction) = self.transaction.as_mut() {
            if transaction.snapshot().contract.error_class == ErrorClass::None {
                let _ = transaction.cancel(upstream);
            }
        }
    }

    pub(super) fn timeout(&mut self) {
        if let Some(transaction) = self.transaction.as_mut() {
            if transaction.snapshot().contract.error_class == ErrorClass::None {
                let _ = transaction.timeout();
            }
        }
    }

    pub(super) fn transaction(&mut self) -> &mut RuntimeTransaction<'a, NativeOps> {
        self.transaction
            .as_mut()
            .expect("stock-lighttpd session is used only before finalization")
    }

    pub(super) fn fail(&mut self, cause: ErrorClass) {
        if let Some(transaction) = self.transaction.as_mut() {
            if transaction.snapshot().contract.error_class == ErrorClass::None {
                let _ = transaction.fail(cause);
            }
        }
    }

    pub(super) fn finish(&mut self) -> Result<Option<TransactionSnapshot>, Error> {
        self.transaction
            .take()
            .map(RuntimeTransaction::finalize_and_snapshot)
            .transpose()
    }
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        if let Some(transaction) = self.transaction.as_mut() {
            if transaction.snapshot().contract.error_class == ErrorClass::None {
                if Instant::now() >= self.deadline {
                    let _ = transaction.timeout();
                } else {
                    let _ = transaction.fail(ErrorClass::Connector);
                }
            }
        }
    }
}
