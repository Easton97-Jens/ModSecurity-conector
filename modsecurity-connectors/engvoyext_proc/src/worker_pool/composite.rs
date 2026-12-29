// SPDX-License-Identifier: Apache-2.0
//! Each authorization and response observer stay on the original private owner.
#![forbid(unsafe_code)]

use super::*;
use crate::{authz::CompositeAuthorization, native::CompositeEngine};
use envoy_types::pb::envoy::service::auth::v3::{
    authorization_client::AuthorizationClient,
    authorization_server::{Authorization, AuthorizationServer},
    CheckRequest, CheckResponse,
};
use std::thread::JoinHandle;
use tokio::sync::oneshot;

// Wire/relay accounting only: excludes decoded protobuf/native heaps and RSS.
// The pinned Tonic 0.14.10 codec batches at 32KiB; pinned Hyper 1.13.1
// caps each H2 client send buffer at 1MiB (server: 400KiB). Reserve that
// larger transport floor and a gRPC prefix in each of the eight relay slots.
pub(super) fn frame_budget(max_message: usize) -> Result<usize, Error> {
    max_message
        .checked_add(5 + 32 * 1024 + 1024 * 1024)
        .and_then(|slot| slot.checked_mul(RELAY_FRAME_SLOTS))
        .ok_or_else(|| invalid("composite wire/relay buffer budget overflow").into())
}

#[derive(Clone)]
pub(super) enum Owner {
    Direct(Engine),
    Composite(CompositeEngine),
}
impl Owner {
    pub(super) fn start(
        composite: bool,
        runtime: Option<String>,
        rules: Option<String>,
        index: usize,
        limits: StreamLimits,
        capacity: Option<composite_quotas::Capacity>,
    ) -> Result<(Self, JoinHandle<()>), Error> {
        if composite {
            let capacity =
                capacity.ok_or_else(|| invalid("composite private worker share is missing"))?;
            let (engine, worker) = if let Some(path) = runtime {
                CompositeEngine::start_process_worker(
                    path,
                    index,
                    limits,
                    capacity.pending,
                    capacity.total,
                )?
            } else {
                CompositeEngine::start_rules_process_worker(
                    rules.ok_or_else(|| invalid("worker rules selection missing"))?,
                    limits,
                    capacity.pending,
                    capacity.total,
                )?
            };
            Ok((Self::Composite(engine), worker))
        } else {
            let (engine, worker) = if let Some(path) = runtime {
                Engine::start_process_worker(path, index)?
            } else {
                Engine::start(rules.ok_or_else(|| invalid("worker rules selection missing"))?)?
            };
            Ok((Self::Direct(engine), worker))
        }
    }
    pub(super) async fn probe(&self) -> Result<(), Status> {
        match self {
            Self::Direct(engine) => engine.probe().await,
            Self::Composite(engine) => engine.probe().await,
        }
    }
    pub(super) fn services(
        &self,
        limits: StreamLimits,
    ) -> (ExtProcProcessor, Option<CompositeAuthorization>) {
        match self {
            Self::Direct(engine) => (
                ExtProcProcessor::with_native_engine(engine.clone(), limits),
                None,
            ),
            Self::Composite(engine) => {
                let authorization = CompositeAuthorization::new(engine.clone(), limits);
                (
                    ExtProcProcessor::with_composite(authorization.clone(), limits),
                    Some(authorization),
                )
            }
        }
    }
}

#[derive(Clone)]
struct FrontendAuthorization {
    routes: composite_routes::Routes,
    admission: WorkerAdmission,
    gate: Arc<Mutex<()>>,
    tasks: TaskTracker,
    cancel: CancellationToken,
    max_message: usize,
}
#[tonic::async_trait]
impl Authorization for FrontendAuthorization {
    async fn check(
        &self,
        request: Request<CheckRequest>,
    ) -> Result<Response<CheckResponse>, Status> {
        let reservation = request
            .extensions()
            .get::<Arc<io_gate::Reservation>>()
            .cloned()
            .ok_or_else(|| Status::unavailable("composite RPC admission missing"))?;
        let (sender, receiver) = oneshot::channel();
        {
            let _gate = self
                .gate
                .lock()
                .map_err(|_| Status::unavailable("native worker admission gate failed"))?;
            if self.tasks.is_closed() {
                return Err(Status::unavailable("native worker relay admission closed"));
            }
            // This lease bounds only unary dispatch and chooses a ready
            // generation. The original child's native permit survives it.
            let dispatch = self.admission.try_acquire().map_err(|_| {
                Status::resource_exhausted("native authorization dispatch unavailable")
            })?;
            let selected = self.routes.selected(&dispatch)?;
            selected.bind(&reservation)?;
            // No native transaction lease is created/released here. If an
            // internal gRPC handoff cannot be delivered, the child's pending
            // Core admission remains held until its canonical cleanup/TTL.
            self.tasks.spawn(unary_job(
                self.clone(),
                request.into_inner(),
                reservation,
                selected,
                dispatch,
                sender,
            ));
        }
        receiver
            .await
            .map_err(|_| Status::unavailable("native authorization relay stopped"))?
    }
}
async fn unary_job(
    frontend: FrontendAuthorization,
    request: CheckRequest,
    reservation: Arc<io_gate::Reservation>,
    selected: composite_routes::Selected,
    dispatch: WorkerLease,
    mut reply: oneshot::Sender<Result<Response<CheckResponse>, Status>>,
) {
    let _dispatch = dispatch;
    let mut client = AuthorizationClient::new(io_gate::Transport::new(
        selected.channel.clone(),
        Some(Arc::clone(&reservation)),
    ))
    .max_decoding_message_size(frontend.max_message)
    .max_encoding_message_size(frontend.max_message);
    // Only the decoded CheckRequest is forwarded; no public administrative
    // metadata, transport extensions or health bypass crosses this boundary.
    let result = tokio::select! {
        biased;
        () = frontend.cancel.cancelled() => Err(Status::unavailable("native authorization relay shutting down")),
        () = reply.closed() => return,
        result = timeout_at(reservation.deadline, client.check(Request::new(request))) => {
            match result {
                Ok(result) => result.and_then(|response| selected.associate(response.into_inner()).map(Response::new)),
                Err(_) => Err(Status::deadline_exceeded("native authorization relay deadline exceeded")),
            }
        }
    };
    let _ = reply.send(result);
}

pub(super) async fn serve(
    listener: TcpListener,
    mut pool: Pool,
    limits: StreamLimits,
    max_message: usize,
    bytes: usize,
    frame_budget: usize,
) -> Result<bool, Error> {
    let lifetime = Duration::from_millis(u64::from(limits.max_lifetime_ms.get()));
    let io = io_gate::Gate::new(
        limits.max_active_streams.min(MAX_ACTIVE_STREAMS).get(),
        bytes,
        frame_budget,
        lifetime,
    )?;
    let routes = composite_routes::Routes::new(
        &pool.channels,
        &pool.generations,
        pool.limits,
        frame_budget,
        lifetime,
    )?;
    let relay = Relay {
        channels: Arc::new(pool.channels.clone()),
        admission: pool.admission.clone(),
        gate: Arc::clone(&pool.gate),
        tasks: pool.tasks.clone(),
        cancel: pool.cancel.clone(),
        limits,
        max_message,
        frame_budget,
        composite: true,
        routes: Some(routes.clone()),
    };
    let authorization = FrontendAuthorization {
        routes,
        admission: pool.admission.clone(),
        gate: Arc::clone(&pool.gate),
        tasks: pool.tasks.clone(),
        cancel: pool.cancel.clone(),
        max_message,
    };
    log::info!(
        "ext_authz process pool ready workers={} listener={}",
        pool.channels.len(),
        listener.local_addr()?
    );
    let (shutdown, receiver) = watch::channel(false);
    let grpc = Server::builder()
        .layer(io.clone())
        // A peer that stops consuming HTTP/2 frames can prevent body polling.
        // The connection's finite age/grace also bounds that ownership case.
        .max_connection_age(lifetime)
        .max_connection_age_grace(pool.grace)
        .add_service(
            AuthorizationServer::new(authorization)
                .max_decoding_message_size(max_message)
                .max_encoding_message_size(max_message),
        )
        .add_service(
            ExternalProcessorServer::new(relay)
                .max_decoding_message_size(max_message)
                .max_encoding_message_size(max_message),
        )
        .serve_with_incoming_shutdown(
            TcpListenerStream::new(listener),
            crate::application::wait_for_shutdown(receiver),
        );
    tokio::pin!(grpc);
    let mut completed = false;
    let result: Result<(), Error> = tokio::select! {
        result = &mut grpc => { completed = true; result.map_err(Into::into) },
        failure = pool.monitor() => failure,
        () = crate::application::shutdown_signal() => Ok(()),
    };
    io.close();
    pool.drain();
    let _ = shutdown.send(true);
    let drained = if completed {
        Ok(Ok(()))
    } else {
        timeout(pool.grace, &mut grpc).await
    };
    let stopped = pool.stop().await;
    result?;
    stopped?;
    match drained {
        Ok(result) => result?,
        Err(_) => return Err(invalid("ext_authz frontend shutdown grace exceeded").into()),
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    #[test]
    fn wire_budget_includes_codec_batch_transport_floor_and_frame_prefix() {
        assert_eq!(
            super::frame_budget(1).unwrap(),
            8 * (1 + 5 + 32 * 1024 + 1024 * 1024)
        );
        assert_eq!(
            super::frame_budget(4096).unwrap(),
            8 * (4096 + 5 + 32 * 1024 + 1024 * 1024)
        );
        assert!(super::frame_budget(usize::MAX).is_err());
        assert!(super::frame_budget(usize::MAX / 2).is_err());
    }
}
