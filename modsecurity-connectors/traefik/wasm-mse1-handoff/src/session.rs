// SPDX-License-Identifier: Apache-2.0
//! Buffered request/response driving of one existing MSE1 transport.
use crate::{
    metadata::{Headers, RequestMetadata},
    AdapterError, MAX_BODY, MAX_CHUNK,
};
use modsecurity_connector_traefik::{
    engine_request::{RequestClient, RequestDecision},
    engine_response::{HostOutcome, ResponseClient, ResponseHead},
};
use std::io::{Read, Write};

/// Owns the original transport through a pending host action or response callback.
pub struct BufferedSession<T> {
    client: ResponseClient<T>,
    version: zeroize::Zeroizing<String>,
    pending: Option<RequestDecision>,
}

impl<T: Read + Write> BufferedSession<T> {
    /// Performs P1/P2 and retains the original transport; never reconnects.
    /// A disruptive decision stops further request processing and stays pending
    /// until the host actually completes its response mutation.
    ///
    /// # Errors
    /// Rejects oversized bodies and client failures.
    pub fn begin(
        transport: T,
        metadata: &RequestMetadata,
        body: &[u8],
    ) -> Result<Self, AdapterError> {
        bounded(body)?;
        let mut client = RequestClient::new(transport);
        let mut pending = intervention(metadata.with_head(|head| client.begin(head))?);
        if pending.is_none() {
            for chunk in body.chunks(MAX_CHUNK) {
                pending = intervention(client.append_chunk(chunk)?);
                if pending.is_some() {
                    break;
                }
            }
        }
        if pending.is_none() {
            pending = intervention(client.end_request()?);
        }
        Ok(Self {
            client: ResponseClient::new(client.handoff()?),
            version: zeroize::Zeroizing::new(metadata.version().to_owned()),
            pending,
        })
    }

    /// Whether a real native decision must be completed before calling next.
    pub fn intervention_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Runs buffered P3/P4 and FINISH/DESTROY without a disruptive host writer.
    /// Callers that can apply interventions use [`Self::complete_with`].
    ///
    /// # Errors
    /// Rejects client errors and interventions without a host action path.
    pub fn complete(self, status: u16, headers: &Headers, body: &[u8]) -> Result<(), AdapterError> {
        self.complete_with(status, headers, body, |_| {
            Err(AdapterError::UnsupportedIntervention)
        })
        .map(|_| ())
    }

    /// Runs P3/P4 on the original response bytes before host release. A pending
    /// P3/P4 action bypasses subsequent native phases and replaces the buffered
    /// response through `apply`, then validates OUTCOME, FINISH and DESTROY.
    /// Returns true only when that host callback completed an intervention.
    /// No original-response COMMIT or physical client success is inferred.
    ///
    /// # Errors
    /// Rejects bounded-input, host-action, protocol or finalization failures.
    pub fn complete_with(
        mut self,
        status: u16,
        headers: &Headers,
        body: &[u8],
        apply: impl FnOnce(&RequestDecision) -> Result<(), AdapterError>,
    ) -> Result<bool, AdapterError> {
        bounded(body)?;
        if self.pending.is_none() {
            let headers = headers.borrowed();
            self.pending = intervention(self.client.begin_response(&ResponseHead {
                status,
                http_version: &self.version,
                headers: &headers,
            })?);
            if self.pending.is_none() {
                for chunk in body.chunks(MAX_CHUNK) {
                    self.pending = intervention(self.client.append_chunk(chunk)?);
                    if self.pending.is_some() {
                        break;
                    }
                }
            }
            if self.pending.is_none() {
                self.pending = intervention(self.client.end_response()?);
            }
        }
        self.finish_with(apply)
    }

    /// Completes a pending request/response action on the same connection. The
    /// host callback must return only after all of its actual mutation calls.
    /// A failed callback drops this owner without OUTCOME or finalization.
    /// Successful API calls do not attest later delivery to the HTTP client.
    ///
    /// # Errors
    /// Rejects host-action, protocol or finalization failures. No retry/reconnect
    /// or fabricated native cleanup is attempted after a failed exchange.
    pub fn finish_with(
        mut self,
        apply: impl FnOnce(&RequestDecision) -> Result<(), AdapterError>,
    ) -> Result<bool, AdapterError> {
        let replaced = if let Some(decision) = self.pending.take() {
            if self.client.request_eos_pending() {
                self.client.acknowledge_request_eos()?;
            }
            apply(&decision)?;
            let outcome = match decision {
                RequestDecision::Deny { status } => HostOutcome::Denied { status },
                RequestDecision::Redirect { status, .. } => HostOutcome::Redirected { status },
                RequestDecision::Allow | RequestDecision::LogOnly => {
                    return Err(AdapterError::UnsupportedIntervention);
                }
            };
            self.client.acknowledge_outcome(outcome)?;
            true
        } else {
            false
        };
        self.client.finish()?;
        Ok(replaced)
    }
}

fn bounded(body: &[u8]) -> Result<(), AdapterError> {
    if body.len() > MAX_BODY {
        Err(AdapterError::BodyLimit)
    } else {
        Ok(())
    }
}

fn intervention(decision: RequestDecision) -> Option<RequestDecision> {
    match decision {
        RequestDecision::Allow | RequestDecision::LogOnly => None,
        RequestDecision::Deny { .. } | RequestDecision::Redirect { .. } => Some(decision),
    }
}
