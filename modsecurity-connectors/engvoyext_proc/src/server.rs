//! tonic service adapter: `envoy.service.ext_proc.v3.ExternalProcessor`.
//!
//! Messages are handled in order with one [`StreamState`] per stream. A
//! [`Reply::Send`] is forwarded; a [`Reply::Silent`] sends nothing and keeps
//! reading; a [`Reply::Reject`] ends the stream with `UNIMPLEMENTED`. An
//! `ImmediateResponse` finishes the stream. Inbound stream errors are logged
//! and passed to the peer once.

use std::pin::Pin;
use std::sync::Arc;

use envoy_types::pb::envoy::service::ext_proc::v3::external_processor_server::ExternalProcessor;
use envoy_types::pb::envoy::service::ext_proc::v3::{
    processing_response, ProcessingRequest, ProcessingResponse,
};
use futures_util::Stream;
use tonic::{Request, Response, Status, Streaming};

use crate::{handle_processing_request, Reply, RequestInspector, StreamState};

/// `ExternalProcessor` implementation around a [`RequestInspector`].
pub struct ExtProcProcessor {
    inspector: Arc<dyn RequestInspector>,
}

impl ExtProcProcessor {
    /// Wrap any inspector.
    #[must_use]
    pub fn new(inspector: Arc<dyn RequestInspector>) -> Self {
        Self { inspector }
    }
}

impl std::fmt::Debug for ExtProcProcessor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExtProcProcessor").finish_non_exhaustive()
    }
}

type ProcessStream = Pin<Box<dyn Stream<Item = Result<ProcessingResponse, Status>> + Send>>;

/// Unfold state: the inbound stream, the shared inspector, the per-stream
/// protocol state, and whether the stream is finished.
struct StreamContext {
    inbound: Streaming<ProcessingRequest>,
    inspector: Arc<dyn RequestInspector>,
    state: StreamState,
    done: bool,
}

#[tonic::async_trait]
impl ExternalProcessor for ExtProcProcessor {
    type ProcessStream = ProcessStream;

    async fn process(
        &self,
        request: Request<Streaming<ProcessingRequest>>,
    ) -> Result<Response<Self::ProcessStream>, Status> {
        let context = StreamContext {
            inbound: request.into_inner(),
            inspector: Arc::clone(&self.inspector),
            state: StreamState::default(),
            done: false,
        };

        let stream = futures_util::stream::unfold(context, |mut context| async move {
            if context.done {
                return None;
            }
            loop {
                let message = match context.inbound.message().await {
                    Ok(Some(message)) => message,
                    Ok(None) => return None,
                    Err(status) => {
                        log::warn!("engvoyext_proc: inbound stream error: {status}");
                        context.done = true;
                        return Some((Err(status), context));
                    }
                };
                match handle_processing_request(
                    context.inspector.as_ref(),
                    &mut context.state,
                    &message,
                ) {
                    Reply::Silent => continue,
                    Reply::Send(response) => {
                        context.done = matches!(
                            response.response,
                            Some(processing_response::Response::ImmediateResponse(_))
                        );
                        return Some((Ok(response), context));
                    }
                    Reply::Reject(reason) => {
                        log::warn!("engvoyext_proc: ending stream: {reason}");
                        context.done = true;
                        return Some((Err(Status::unimplemented(reason)), context));
                    }
                }
            }
        });

        Ok(Response::new(Box::pin(stream)))
    }
}
