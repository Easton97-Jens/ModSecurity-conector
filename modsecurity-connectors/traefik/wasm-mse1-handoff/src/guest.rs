// SPDX-License-Identifier: Apache-2.0
//! Actual buffered http-wasm callbacks, including precommit native actions.
use crate::{
    collect_body,
    config::Config,
    context::ContextSlot,
    metadata::{Headers, RequestMetadata},
    session::BufferedSession,
    transport::Stream,
    AdapterError,
};
use http_wasm_guest::{
    host::{admin, feature, Header, Request, Response},
    register, Guest,
};
use modsecurity_connector_traefik::engine_request::RequestDecision;
use std::cell::{Cell, RefCell};

struct Adapter {
    config: Config,
    // The SDK keeps this Guest in its module instance. req_ctx checks that the
    // response callback consumes exactly the outstanding original owner.
    contexts: RefCell<ContextSlot<BufferedSession<Stream>>>,
}

fn headers(source: &Header) -> Result<Headers, AdapterError> {
    let mut headers = Headers::default();
    for name in source.names_iter() {
        for value in source.values_iter(&name) {
            headers.push(&name, &value)?;
        }
    }
    Ok(headers)
}

fn failed(response: &Response) {
    // This is a buffered operational failure, not an acknowledged native deny.
    // The host releases it after this callback; no physical success is inferred.
    response.header.remove(b"content-length");
    response.header.remove(b"transfer-encoding");
    response
        .header
        .set(b"content-type", b"text/plain; charset=utf-8");
    response.set_status(502);
    response.body.write(b"mse1_adapter_failed\n");
}

fn apply(response: &Response, decision: &RequestDecision) -> Result<(), AdapterError> {
    let (status, location) = match decision {
        RequestDecision::Deny { status } => (*status, None),
        RequestDecision::Redirect { status, location } => (*status, Some(location.as_bytes())),
        RequestDecision::Allow | RequestDecision::LogOnly => {
            return Err(AdapterError::UnsupportedIntervention);
        }
    };
    // BufferResponse makes these mutations legal in handle_response. The first
    // body write replaces the original entity. A host failure traps before this
    // function can return and before the original native owner receives OUTCOME.
    for name in response.header.names_iter() {
        response.header.remove(&name);
    }
    if let Some(location) = location {
        response.header.set(b"location", location);
    }
    response
        .header
        .set(b"content-type", b"text/plain; charset=utf-8");
    response.set_status(i32::from(status));
    response.body.write(b"request rejected\n");
    Ok(())
}

impl Adapter {
    fn request(
        &self,
        request: &Request,
        response: &Response,
        applied: &Cell<bool>,
    ) -> Result<Option<i32>, AdapterError> {
        if !self.contexts.borrow().available() {
            return Err(AdapterError::Context);
        }
        let metadata = RequestMetadata::new(
            &self.config,
            &request.method(),
            &request.uri(),
            &request.version(),
            &request.source_addr(),
            headers(&request.header)?,
        )?;
        let body = collect_body(request.body.read_iter())?;
        let stream = Stream::connect(&self.config.unix_path).map_err(|error| {
            AdapterError::Client(
                modsecurity_connector_traefik::engine_request::ClientError::Transport(error.kind()),
            )
        })?;
        let session = BufferedSession::begin(stream, &metadata, &body)?;
        if session.intervention_pending() {
            session.finish_with(|decision| {
                apply(response, decision)?;
                applied.set(true);
                Ok(())
            })?;
            return Ok(None);
        }
        let context = self.contexts.borrow_mut().store(session)?;
        // Reading the request has consumed it. Restore the exact bytes for next.
        request.body.write(&body);
        Ok(Some(context))
    }

    fn response(
        &self,
        context: i32,
        response: &Response,
        is_error: bool,
        applied: &Cell<bool>,
    ) -> Result<(), AdapterError> {
        let session = self.contexts.borrow_mut().take(context)?;
        if is_error {
            // Drop this original owner without claiming a normal finish/outcome.
            return Err(AdapterError::Context);
        }
        let status = u16::try_from(response.status()).map_err(|_| AdapterError::Metadata)?;
        let headers = headers(&response.header)?;
        let body = collect_body(response.body.read_iter())?;
        let replaced = session.complete_with(status, &headers, &body, |decision| {
            apply(response, decision)?;
            applied.set(true);
            Ok(())
        })?;
        if !replaced {
            response.body.write(&body);
        }
        Ok(())
    }
}

impl Guest for Adapter {
    fn handle_request(&self, request: &Request, response: &Response) -> (bool, i32) {
        let applied = Cell::new(false);
        match self.request(request, response, &applied) {
            Ok(Some(context)) => (true, context),
            Ok(None) => (false, 0),
            Err(_) => {
                if !applied.get() {
                    failed(response);
                }
                (false, 0)
            }
        }
    }

    fn handle_response(
        &self,
        context: i32,
        _request: &Request,
        response: &Response,
        is_error: bool,
    ) {
        let applied = Cell::new(false);
        if self
            .response(context, response, is_error, &applied)
            .is_err()
            && !applied.get()
        {
            failed(response);
        }
        // If a later MSE1 exchange failed after the SDK mutation completed,
        // retain that denial/redirect. Another SDK body write would append to
        // it, and cannot undo the original completed API calls. Native normal
        // finalization and physical client delivery remain separately unproved.
    }
}

/// Registers the actual SDK callback implementation. The host must support both
/// request and response buffering; there is no unbuffered or Allow fallback.
pub fn initialize() {
    let config = Config::parse(&admin::config())
        .unwrap_or_else(|_| panic!("invalid MSE1 guest configuration"));
    assert_eq!(
        admin::enable(feature::BufferRequest | feature::BufferResponse) & 3,
        3,
        "MSE1 guest requires request and response buffering",
    );
    register(Adapter {
        config,
        contexts: RefCell::new(ContextSlot::default()),
    });
}
