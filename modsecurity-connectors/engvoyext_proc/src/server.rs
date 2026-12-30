// SPDX-License-Identifier: Apache-2.0
//! tonic service adapter: `envoy.service.ext_proc.v3.ExternalProcessor`.
//!
//! Messages are handled in order with one [`StreamState`] per stream. A
//! [`Reply::Send`] is forwarded; a [`Reply::Silent`] sends nothing and keeps
//! reading; a [`Reply::Reject`] ends the stream with `UNIMPLEMENTED`. An
//! `ImmediateResponse` finishes the stream. Inbound stream errors are logged
//! and passed to the peer once. The service bounds active processing streams
//! across all connections before allocating per-stream state, and bounds
//! the time spent waiting for Envoy to send further messages.

use std::num::{NonZeroU32, NonZeroUsize};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use envoy_types::pb::envoy::service::ext_proc::v3::external_processor_server::ExternalProcessor;
use envoy_types::pb::envoy::service::ext_proc::v3::{
    processing_response, ProcessingRequest, ProcessingResponse,
};
use futures_util::Stream;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::time::{sleep_until, Instant};
use tonic::{Request, Response, Status, Streaming};

use crate::{handle_processing_request, Reply, RequestInspector, StreamState};

pub(crate) const MAX_ACTIVE_STREAMS: NonZeroUsize = NonZeroUsize::new(128).unwrap();

/// Admission and receive limits for the Envoy gRPC service.
#[derive(Clone, Copy, Debug)]
pub struct StreamLimits {
    /// Active streams across connections, capped at 128 by the service.
    pub max_active_streams: NonZeroUsize,
    /// Maximum wait for the next processing message, in milliseconds.
    pub idle_timeout_ms: NonZeroU32,
    /// Overall deadline from stream admission, in milliseconds.
    pub max_lifetime_ms: NonZeroU32,
}

impl Default for StreamLimits {
    fn default() -> Self {
        // The values shipped in the legacy Envoy ext_proc service config.
        Self {
            max_active_streams: NonZeroUsize::new(64).unwrap(),
            idle_timeout_ms: NonZeroU32::new(30_000).unwrap(),
            max_lifetime_ms: NonZeroU32::new(300_000).unwrap(),
        }
    }
}

/// `ExternalProcessor` implementation around a [`RequestInspector`].
pub struct ExtProcProcessor {
    mode: Mode,
    admission: Arc<Semaphore>,
    idle_timeout: Duration,
    max_lifetime: Duration,
}

enum Mode {
    Protocol(Arc<dyn RequestInspector>),
    #[cfg(feature = "native-engine")]
    Native(crate::native::Engine),
    #[cfg(feature = "native-engine")]
    Composite(crate::authz::CompositeAuthorization),
}

impl ExtProcProcessor {
    /// Wrap any inspector with the default stream limits.
    #[must_use]
    pub fn new(inspector: Arc<dyn RequestInspector>) -> Self {
        Self::with_stream_limits(inspector, StreamLimits::default())
    }

    /// Wrap an inspector with explicit limits for this service.
    #[must_use]
    pub fn with_stream_limits(inspector: Arc<dyn RequestInspector>, limits: StreamLimits) -> Self {
        Self::with_mode(Mode::Protocol(inspector), limits)
    }

    /// Uses the native libModSecurity worker for all admitted streams.
    #[cfg(feature = "native-engine")]
    #[must_use]
    pub fn with_native_engine(engine: crate::native::Engine, limits: StreamLimits) -> Self {
        Self::with_mode(Mode::Native(engine), limits)
    }

    /// Accepts response streams for authorized transactions in the composite service.
    #[cfg(feature = "native-engine")]
    #[must_use]
    pub fn with_composite(
        service: crate::authz::CompositeAuthorization,
        limits: StreamLimits,
    ) -> Self {
        Self::with_mode(Mode::Composite(service), limits)
    }

    fn admit(&self) -> Result<OwnedSemaphorePermit, Status> {
        Arc::clone(&self.admission)
            .try_acquire_owned()
            .map_err(|_| Status::resource_exhausted("ext_proc concurrent stream limit reached"))
    }

    fn with_mode(mode: Mode, limits: StreamLimits) -> Self {
        let capacity = limits.max_active_streams.min(MAX_ACTIVE_STREAMS).get();
        Self {
            mode,
            admission: Arc::new(Semaphore::new(capacity)),
            idle_timeout: Duration::from_millis(u64::from(limits.idle_timeout_ms.get())),
            max_lifetime: Duration::from_millis(u64::from(limits.max_lifetime_ms.get())),
        }
    }
}

impl std::fmt::Debug for ExtProcProcessor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExtProcProcessor").finish_non_exhaustive()
    }
}

type ProcessStream = Pin<Box<dyn Stream<Item = Result<ProcessingResponse, Status>> + Send>>;

/// Owns the admission slot for as long as this stream can process messages.
struct StreamContext {
    inbound: Streaming<ProcessingRequest>,
    first: Option<ProcessingRequest>,
    processing: Processing,
    idle_timeout: Duration,
    lifetime_deadline: Instant,
}

enum Processing {
    Protocol {
        inspector: Arc<dyn RequestInspector>,
        state: StreamState,
        _permit: OwnedSemaphorePermit,
    },
    #[cfg(feature = "native-engine")]
    Native(crate::native::Session),
    #[cfg(feature = "native-engine")]
    LocalReply {
        headers_seen: bool,
        restore_status: Option<u16>,
        state: StreamState,
        _permit: OwnedSemaphorePermit,
    },
}

#[cfg(feature = "native-engine")]
fn local_reply_response(
    state: &mut StreamState,
    request: &ProcessingRequest,
    status: Option<u16>,
) -> Reply {
    use envoy_types::pb::envoy::config::core::v3::{
        header_value_option::HeaderAppendAction, HeaderValue, HeaderValueOption,
    };
    let mut reply = crate::protocol_reply(state, request, None);
    if let (Some(status), Reply::Send(response)) = (status, &mut reply) {
        if let Some(processing_response::Response::ResponseHeaders(headers)) =
            response.response.as_mut()
        {
            if let Some(common) = headers.response.as_mut() {
                let mut header = HeaderValue::default();
                header.key = ":status".to_owned();
                header.raw_value = status.to_string().into_bytes();
                let mut option = HeaderValueOption::default();
                option.header = Some(header);
                option.append_action = HeaderAppendAction::OverwriteIfExists as i32;
                common
                    .header_mutation
                    .get_or_insert_with(Default::default)
                    .set_headers
                    .push(option);
            }
        }
    }
    reply
}

#[tonic::async_trait]
impl ExternalProcessor for ExtProcProcessor {
    type ProcessStream = ProcessStream;

    async fn process(
        &self,
        request: Request<Streaming<ProcessingRequest>>,
    ) -> Result<Response<Self::ProcessStream>, Status> {
        let mut inbound = request.into_inner();
        let deadline = Instant::now() + self.max_lifetime;
        let (processing, lifetime_deadline, first) = match &self.mode {
            Mode::Protocol(inspector) => (
                Processing::Protocol {
                    inspector: Arc::clone(inspector),
                    state: StreamState::default(),
                    _permit: self.admit()?,
                },
                deadline,
                None,
            ),
            #[cfg(feature = "native-engine")]
            Mode::Native(engine) => (
                Processing::Native(engine.admit(self.admit()?, deadline)?),
                deadline,
                None,
            ),
            #[cfg(feature = "native-engine")]
            Mode::Composite(service) => {
                let opening_permit = self.admit()?;
                let first = tokio::time::timeout(
                    self.idle_timeout.min(self.max_lifetime),
                    inbound.message(),
                )
                .await
                .map_err(|_| Status::deadline_exceeded("Envoy response association timed out"))??
                .ok_or_else(|| Status::failed_precondition("missing Envoy composite response"))?;
                if !matches!(
                    first.request,
                    Some(envoy_types::pb::envoy::service::ext_proc::v3::processing_request::Request::ResponseHeaders(_))
                ) || first.observability_mode {
                    return Err(Status::failed_precondition("expected composite response headers"));
                }
                if let Some(local) = service.local_reply(&first) {
                    (
                        Processing::LocalReply {
                            headers_seen: false,
                            restore_status: local.restore_status,
                            state: StreamState::default(),
                            _permit: opening_permit,
                        },
                        deadline,
                        Some(first),
                    )
                } else {
                    let (session, deadline) = service.claim(&first).await?;
                    drop(opening_permit);
                    (Processing::Native(session), deadline, Some(first))
                }
            }
        };
        let context = StreamContext {
            inbound,
            first,
            processing,
            idle_timeout: self.idle_timeout,
            lifetime_deadline,
        };

        let stream = futures_util::stream::unfold(Some(context), |context| async move {
            let mut context = context?;
            loop {
                let idle_deadline = Instant::now() + context.idle_timeout;
                let deadline = idle_deadline.min(context.lifetime_deadline);
                let received = if let Some(first) = context.first.take() {
                    Ok(Some(first))
                } else {
                    tokio::select! {
                        biased;
                        () = sleep_until(deadline) => {
                            #[cfg(feature = "native-engine")]
                            if let Processing::Native(session) = &context.processing {
                                session.fail(modsecurity_core::transaction_contract::ErrorClass::EngineTimeout);
                            }
                            let reason = if context.lifetime_deadline <= idle_deadline {
                                "ext_proc stream maximum lifetime exceeded"
                            } else {
                                "ext_proc stream idle timeout"
                            };
                            return Some((Err(Status::deadline_exceeded(reason)), None));
                        }
                        received = context.inbound.message() => received,
                    }
                };
                let message = match received {
                    Ok(Some(message)) => message,
                    Ok(None) => {
                        #[cfg(feature = "native-engine")]
                        if let Processing::Native(session) = &context.processing {
                            if let Err(status) = session.inspect(None).await {
                                return Some((Err(status), None));
                            }
                        }
                        return None;
                    }
                    Err(status) => {
                        #[cfg(feature = "native-engine")]
                        if let Processing::Native(session) = &context.processing {
                            use modsecurity_core::transaction_contract::ErrorClass;
                            session.fail(if status.code() == tonic::Code::DeadlineExceeded {
                                ErrorClass::EngineTimeout
                            } else {
                                ErrorClass::Connector
                            });
                        }
                        log::warn!("engvoyext_proc: inbound stream error ({:?})", status.code());
                        return Some((Err(status), None));
                    }
                };
                let (reply, complete) = match &mut context.processing {
                    Processing::Protocol {
                        inspector, state, ..
                    } => (
                        handle_processing_request(inspector.as_ref(), state, &message),
                        false,
                    ),
                    #[cfg(feature = "native-engine")]
                    Processing::Native(session) => match session.inspect(Some(message)).await {
                        Ok(Some(response)) => (response.reply, response.complete),
                        Ok(None) => {
                            return Some((
                                Err(Status::internal("native transaction reply is missing")),
                                None,
                            ))
                        }
                        Err(status) => return Some((Err(status), None)),
                    },
                    #[cfg(feature = "native-engine")]
                    Processing::LocalReply {
                        headers_seen,
                        restore_status,
                        state,
                        ..
                    } => {
                        use envoy_types::pb::envoy::service::ext_proc::v3::processing_request::Request as Event;
                        let final_event = match &message.request {
                            Some(Event::ResponseHeaders(headers)) if !*headers_seen => {
                                *headers_seen = true;
                                headers.end_of_stream
                            }
                            Some(Event::ResponseBody(body)) if *headers_seen => body.end_of_stream,
                            Some(Event::ResponseTrailers(_)) if *headers_seen => true,
                            _ => {
                                return Some((
                                    Err(Status::failed_precondition(
                                        "invalid Envoy local reply sequence",
                                    )),
                                    None,
                                ))
                            }
                        };
                        (
                            local_reply_response(state, &message, *restore_status),
                            final_event,
                        )
                    }
                };
                match reply {
                    Reply::Silent if complete => return None,
                    Reply::Silent => continue,
                    Reply::Send(response) => {
                        let terminal = complete
                            || matches!(
                                response.response,
                                Some(processing_response::Response::ImmediateResponse(_))
                            );
                        return Some((Ok(*response), (!terminal).then_some(context)));
                    }
                    Reply::Reject(reason) => {
                        log::warn!("engvoyext_proc: ending stream: {reason}");
                        return Some((Err(Status::unimplemented(reason)), None));
                    }
                }
            }
        });

        Ok(Response::new(Box::pin(stream)))
    }
}
