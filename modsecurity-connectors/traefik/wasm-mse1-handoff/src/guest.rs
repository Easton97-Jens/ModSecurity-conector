// SPDX-License-Identifier: Apache-2.0
//! Actual http-wasm callbacks for the first explicitly buffered allow profile.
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
use std::cell::RefCell;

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

impl Adapter {
    fn request(&self, request: &Request) -> Result<i32, AdapterError> {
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
        let context = self.contexts.borrow_mut().store(session)?;
        // Reading the request has consumed it. Restore the exact bytes for next.
        request.body.write(&body);
        Ok(context)
    }

    fn response(
        &self,
        context: i32,
        response: &Response,
        is_error: bool,
    ) -> Result<(), AdapterError> {
        let session = self.contexts.borrow_mut().take(context)?;
        if is_error {
            // Drop this original owner without claiming a normal finish/outcome.
            return Err(AdapterError::Context);
        }
        let status = u16::try_from(response.status()).map_err(|_| AdapterError::Metadata)?;
        let headers = headers(&response.header)?;
        let body = collect_body(response.body.read_iter())?;
        session.complete(status, &headers, &body)?;
        response.body.write(&body);
        Ok(())
    }
}

impl Guest for Adapter {
    fn handle_request(&self, request: &Request, response: &Response) -> (bool, i32) {
        match self.request(request) {
            Ok(context) => (true, context),
            Err(_) => {
                failed(response);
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
        if self.response(context, response, is_error).is_err() {
            failed(response);
        }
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
