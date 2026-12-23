// SPDX-License-Identifier: Apache-2.0
//! Route-aware access to one original Core transaction on its native owner.
#![forbid(unsafe_code)]

use modsecurity_connector_native_engine::NativeOps;
use modsecurity_core::{
    decision::OwnedDecision,
    error::{Error, ErrorCode},
    response::Response,
    runtime::connector_runtime::{CompanionSession, RuntimeTransaction, TransactionSnapshot},
    transaction_contract::ErrorClass,
};

pub(super) enum Transaction<'s, 'r> {
    Direct(RuntimeTransaction<'r, NativeOps>),
    Observer(CompanionSession<'s, 'r, NativeOps>),
}

impl<'s, 'r> Transaction<'s, 'r> {
    pub(super) fn snapshot(&mut self) -> Result<TransactionSnapshot, Error> {
        match self {
            Self::Direct(transaction) => Ok(transaction.snapshot()),
            Self::Observer(session) => session.snapshot(),
        }
    }

    pub(super) fn append_request_body_chunk(&mut self, data: &[u8]) -> Result<(), Error> {
        match self {
            Self::Direct(transaction) => transaction.append_request_body_chunk(data),
            Self::Observer(_) => Err(request_route_error()),
        }
    }

    pub(super) fn finish_request_body(
        &mut self,
        decision: &mut OwnedDecision,
    ) -> Result<(), Error> {
        match self {
            Self::Direct(transaction) => transaction.finish_request_body(decision),
            Self::Observer(_) => Err(request_route_error()),
        }
    }

    pub(super) fn process_response_headers(
        &mut self,
        response: &Response<'_>,
        decision: &mut OwnedDecision,
    ) -> Result<(), Error> {
        match self {
            Self::Direct(transaction) => transaction.process_response_headers(response, decision),
            Self::Observer(session) => session.process_response_headers(response, decision),
        }
    }

    pub(super) fn append_response_body_chunk(&mut self, data: &[u8]) -> Result<(), Error> {
        match self {
            Self::Direct(transaction) => transaction.append_response_body_chunk(data),
            Self::Observer(session) => session.append_response_body_chunk(data),
        }
    }

    pub(super) fn finish_response_body(
        &mut self,
        decision: &mut OwnedDecision,
    ) -> Result<(), Error> {
        match self {
            Self::Direct(transaction) => transaction.finish_response_body(decision),
            Self::Observer(session) => session.finish_response_body(decision),
        }
    }

    pub(super) fn set_response_commit_state(
        &mut self,
        headers: bool,
        body: bool,
    ) -> Result<(), Error> {
        match self {
            Self::Direct(transaction) => transaction.set_response_commit_state(headers, body),
            Self::Observer(session) => session.set_response_commit_state(headers, body),
        }
    }

    pub(super) fn fail(&mut self, cause: ErrorClass) -> Result<(), Error> {
        match self {
            Self::Direct(transaction) => transaction.fail(cause),
            Self::Observer(session) => session.fail(cause),
        }
    }

    pub(super) fn timeout(&mut self) -> Result<(), Error> {
        match self {
            Self::Direct(transaction) => transaction.timeout(),
            Self::Observer(session) => session.fail(ErrorClass::EngineTimeout),
        }
    }

    pub(super) fn into_direct(self) -> Result<RuntimeTransaction<'r, NativeOps>, Error> {
        match self {
            Self::Direct(transaction) => Ok(transaction),
            Self::Observer(_) => Err(request_route_error()),
        }
    }

    pub(super) fn finish(self) -> Result<(), Error> {
        match self {
            Self::Direct(transaction) => {
                let snapshot = transaction.finalize_and_snapshot()?;
                if snapshot.contract.cleanup_complete {
                    Ok(())
                } else {
                    Err(Error::with(
                        ErrorCode::Internal,
                        "native transaction cleanup is incomplete",
                        "envoy",
                    ))
                }
            }
            Self::Observer(mut session) => session.release(),
        }
    }
}

fn request_route_error() -> Error {
    Error::with(
        ErrorCode::PhaseSequence,
        "response observer cannot enter the direct request route",
        "envoy",
    )
}
