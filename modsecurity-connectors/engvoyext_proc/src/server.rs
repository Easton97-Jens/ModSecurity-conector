//! tonic service adapter: `envoy.service.ext_proc.v3.ExternalProcessor`.
//!
//! One response per inbound message, in order. An `ImmediateResponse`
//! finishes the stream (the data plane stops the request); everything else
//! keeps reading. Stream errors surface as tonic `Status` items.

use std::pin::Pin;
use std::sync::Arc;

use envoy_types::pb::envoy::service::ext_proc::v3::external_processor_server::ExternalProcessor;
use envoy_types::pb::envoy::service::ext_proc::v3::{ProcessingRequest, ProcessingResponse};
use futures_util::Stream;
use tonic::{Request, Response, Status, Streaming};

use crate::{handle_processing_request, RequestInspector};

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

/// Unfold state: the inbound stream, the shared inspector, and whether the
/// stream is finished.
type UnfoldState = (
    Streaming<ProcessingRequest>,
    Arc<dyn RequestInspector>,
    bool,
);

#[tonic::async_trait]
impl ExternalProcessor for ExtProcProcessor {
    type ProcessStream = ProcessStream;

    async fn process(
        &self,
        request: Request<Streaming<ProcessingRequest>>,
    ) -> Result<Response<Self::ProcessStream>, Status> {
        let state: UnfoldState = (request.into_inner(), Arc::clone(&self.inspector), false);

        let stream = futures_util::stream::unfold(state, |state| async move {
            let (mut inbound, inspector, done) = state;
            if done {
                return None;
            }
            loop {
                match inbound.message().await {
                    Ok(Some(request)) => {
                        let response = handle_processing_request(inspector.as_ref(), &request);
                        let terminal = matches!(
                            response.response,
                            Some(envoy_types::pb::envoy::service::ext_proc::v3::processing_response::Response::ImmediateResponse(_))
                        );
                        return Some((Ok(response), (inbound, inspector, terminal)));
                    }
                    Ok(None) => return None,
                    Err(status) => return Some((Err(status), (inbound, inspector, true))),
                }
            }
        });

        Ok(Response::new(Box::pin(stream)))
    }
}
