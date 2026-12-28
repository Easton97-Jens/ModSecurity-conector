// SPDX-License-Identifier: Apache-2.0
//! Buffered request/response driving of one existing MSE1 transport.
use crate::{
    metadata::{Headers, RequestMetadata},
    AdapterError, MAX_BODY, MAX_CHUNK,
};
use modsecurity_connector_traefik::{
    engine_request::{RequestClient, RequestDecision},
    engine_response::{ResponseClient, ResponseHead},
};
use std::io::{Read, Write};

/// Owns the validated original request handoff until the response callback.
pub struct BufferedSession<T> {
    client: ResponseClient<T>,
    version: zeroize::Zeroizing<String>,
}

impl<T: Read + Write> BufferedSession<T> {
    /// Performs P1/P2 and retains the original transport; never reconnects.
    ///
    /// # Errors
    /// Rejects oversized bodies, client failures and unsupported interventions.
    pub fn begin(
        transport: T,
        metadata: &RequestMetadata,
        body: &[u8],
    ) -> Result<Self, AdapterError> {
        bounded(body)?;
        let mut client = RequestClient::new(transport);
        allowed(metadata.with_head(|head| client.begin(head))?)?;
        for chunk in body.chunks(MAX_CHUNK) {
            allowed(client.append_chunk(chunk)?)?;
        }
        allowed(client.end_request()?)?;
        Ok(Self {
            client: ResponseClient::new(client.handoff()?),
            version: zeroize::Zeroizing::new(metadata.version().to_owned()),
        })
    }

    /// Runs buffered P3/P4 and checks FINISH then DESTROY. This finalizes native
    /// inspection only, before the host releases the response to the client.
    /// No physical COMMIT or applied HostOutcome is inferred.
    ///
    /// # Errors
    /// Rejects client errors and interventions without a proved action path.
    pub fn complete(
        mut self,
        status: u16,
        headers: &Headers,
        body: &[u8],
    ) -> Result<(), AdapterError> {
        bounded(body)?;
        let headers = headers.borrowed();
        allowed(self.client.begin_response(&ResponseHead {
            status,
            http_version: &self.version,
            headers: &headers,
        })?)?;
        for chunk in body.chunks(MAX_CHUNK) {
            allowed(self.client.append_chunk(chunk)?)?;
        }
        allowed(self.client.end_response()?)?;
        self.client.finish()?;
        Ok(())
    }
}

fn bounded(body: &[u8]) -> Result<(), AdapterError> {
    if body.len() > MAX_BODY {
        Err(AdapterError::BodyLimit)
    } else {
        Ok(())
    }
}

fn allowed(decision: RequestDecision) -> Result<(), AdapterError> {
    match decision {
        RequestDecision::Allow | RequestDecision::LogOnly => Ok(()),
        RequestDecision::Deny { .. } | RequestDecision::Redirect { .. } => {
            Err(AdapterError::UnsupportedIntervention)
        }
    }
}
