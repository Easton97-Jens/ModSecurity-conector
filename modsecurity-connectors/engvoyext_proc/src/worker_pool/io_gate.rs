// SPDX-License-Identifier: Apache-2.0
//! Global RPC/buffer admission before decoding; independent of native TX ownership.
#![forbid(unsafe_code)]

use http_body::{Body as HttpBody, Frame, SizeHint};
use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex, PoisonError},
    task::{Context, Poll},
    time::Duration,
};
use tokio::time::{sleep_until, timeout_at, Instant, Sleep};
use tonic::{
    body::Body,
    codegen::{http, Bytes},
    Status,
};
use tower::{Layer, Service};

#[derive(Default)]
struct State {
    active: usize,
    bytes: usize,
    closed: bool,
}
struct Inner {
    state: Mutex<State>,
    active: usize,
    bytes: usize,
    per_rpc: usize,
    lifetime: Duration,
}

/// These permits cover transport buffers, not canonical native transactions.
#[derive(Clone)]
pub(super) struct Gate(Arc<Inner>);

pub(super) struct Reservation {
    owner: Arc<Inner>,
    pub(super) deadline: Instant,
    // Bind once after routing. Every already retained public/private frame then
    // keeps the selected worker share too; no parent/child Arc cycle is formed.
    worker: Mutex<Option<Arc<Reservation>>>,
}
impl Reservation {
    pub(super) fn bind_worker(&self, gate: &Gate) -> Result<(), Status> {
        let mut worker = self
            .worker
            .lock()
            .map_err(|_| Status::unavailable("composite worker buffer admission failed"))?;
        if worker.is_some() {
            return Err(Status::internal(
                "composite worker buffer share already bound",
            ));
        }
        *worker = Some(gate.reserve()?);
        Ok(())
    }
}
impl Drop for Reservation {
    fn drop(&mut self) {
        let mut state = self
            .owner
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        state.active -= 1;
        state.bytes -= self.owner.per_rpc;
    }
}
impl Gate {
    pub(super) fn new(
        active: usize,
        bytes: usize,
        per_rpc: usize,
        lifetime: Duration,
    ) -> Result<Self, super::Error> {
        if active == 0 || per_rpc == 0 || bytes < per_rpc || lifetime.is_zero() {
            return Err(
                super::invalid("composite RPC buffer limits cannot fund one request").into(),
            );
        }
        Ok(Self(Arc::new(Inner {
            state: Mutex::new(State::default()),
            active,
            bytes,
            per_rpc,
            lifetime,
        })))
    }
    fn reserve(&self) -> Result<Arc<Reservation>, Status> {
        let mut state = self
            .0
            .state
            .lock()
            .map_err(|_| Status::unavailable("composite RPC admission failed"))?;
        if state.closed {
            return Err(Status::unavailable("composite RPC admission closed"));
        }
        let bytes = state
            .bytes
            .checked_add(self.0.per_rpc)
            .filter(|bytes| *bytes <= self.0.bytes);
        if state.active >= self.0.active || bytes.is_none() {
            return Err(Status::resource_exhausted(
                "composite RPC buffer budget exhausted",
            ));
        }
        state.active += 1;
        state.bytes = bytes.expect("validated byte budget");
        Ok(Arc::new(Reservation {
            owner: Arc::clone(&self.0),
            deadline: Instant::now() + self.0.lifetime,
            worker: Mutex::new(None),
        }))
    }
    pub(super) fn close(&self) {
        self.0
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .closed = true;
    }
}
impl<S> Layer<S> for Gate {
    type Service = Gated<S>;
    fn layer(&self, inner: S) -> Self::Service {
        Gated {
            inner,
            gate: self.clone(),
        }
    }
}
#[derive(Clone)]
pub(super) struct Gated<S> {
    inner: S,
    gate: Gate,
}
impl<S> Service<http::Request<Body>> for Gated<S>
where
    S: Service<http::Request<Body>, Response = http::Response<Body>> + Send + 'static,
    S::Future: Send + 'static,
    S::Error: Send + 'static,
{
    type Response = http::Response<Body>;
    type Error = S::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;
    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }
    fn call(&mut self, mut request: http::Request<Body>) -> Self::Future {
        let reservation = match self.gate.reserve() {
            Ok(reservation) => reservation,
            Err(status) => return Box::pin(async move { Ok(status.into_http()) }),
        };
        // This is the outer HTTP service, before Tonic reads a protobuf message.
        request.extensions_mut().insert(Arc::clone(&reservation));
        let request = request.map(|body| retained(body, Arc::clone(&reservation)));
        let future = self.inner.call(request);
        Box::pin(async move {
            match timeout_at(reservation.deadline, future).await {
                Ok(result) => {
                    result.map(|response| response.map(|body| retained(body, reservation)))
                }
                Err(_) => Ok(Status::deadline_exceeded(
                    "composite RPC decoding/handler deadline exceeded",
                )
                .into_http()),
            }
        })
    }
}
/// Carries the existing reservation into a private transport's HTTP buffers.
/// No additional admission is taken; Direct uses None and delegates unchanged.
#[derive(Clone)]
pub(super) struct Transport<S> {
    inner: S,
    lease: Option<Arc<Reservation>>,
}
impl<S> Transport<S> {
    pub(super) fn new(inner: S, lease: Option<Arc<Reservation>>) -> Self {
        Self { inner, lease }
    }
}
impl<S> Service<http::Request<Body>> for Transport<S>
where
    S: Service<http::Request<Body>, Response = http::Response<Body>> + Send + 'static,
    S::Future: Send + 'static,
    S::Error: Send + 'static,
{
    type Response = http::Response<Body>;
    type Error = S::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;
    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }
    fn call(&mut self, request: http::Request<Body>) -> Self::Future {
        let lease = self.lease.clone();
        let request = request.map(|body| match &lease {
            Some(lease) => retained(body, Arc::clone(lease)),
            None => body,
        });
        // Channel/Tower/Hyper may own this encoded body after the caller
        // future is gone. Its bytes retain the same quota until their drop.
        let future = self.inner.call(request);
        Box::pin(async move {
            future.await.map(|response| {
                response.map(|body| match lease {
                    Some(lease) => retained(body, lease),
                    None => body,
                })
            })
        })
    }
}

fn retained(inner: Body, lease: Arc<Reservation>) -> Body {
    let deadline = Box::pin(sleep_until(lease.deadline));
    Body::new(Retained {
        inner: Some(inner),
        lease: Some(lease),
        deadline,
    })
}
// A body may finish while Hyper still owns frames. Their bytes carry the
// same reservation until the last actual buffer owner drops, without copying.
struct FrameBuffer {
    bytes: Bytes,
    _lease: Arc<Reservation>,
}
impl AsRef<[u8]> for FrameBuffer {
    fn as_ref(&self) -> &[u8] {
        &self.bytes
    }
}
struct Retained {
    // Field order also drops protected buffers before the last permit on Drop.
    inner: Option<Body>,
    lease: Option<Arc<Reservation>>,
    deadline: Pin<Box<Sleep>>,
}
impl HttpBody for Retained {
    type Data = Bytes;
    type Error = Status;
    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Status>>> {
        let this = self.get_mut();
        if this.lease.is_none() {
            return Poll::Ready(None);
        }
        if this.deadline.as_mut().poll(cx).is_ready() {
            this.inner.take();
            this.lease.take();
            return Poll::Ready(Some(Err(Status::deadline_exceeded(
                "composite RPC body lifetime exceeded",
            ))));
        }
        let frame =
            Pin::new(this.inner.as_mut().expect("live body has its inner buffer")).poll_frame(cx);
        if matches!(frame, Poll::Ready(None | Some(Err(_)))) {
            this.inner.take();
            this.lease.take();
        }
        frame.map(|frame| {
            frame.map(|frame| {
                frame.map(|frame| {
                    frame.map_data(|bytes| {
                        Bytes::from_owner(FrameBuffer {
                            bytes,
                            _lease: Arc::clone(
                                this.lease
                                    .as_ref()
                                    .expect("data frame has its live reservation"),
                            ),
                        })
                    })
                })
            })
        })
    }
    fn is_end_stream(&self) -> bool {
        self.lease.is_none()
    }
    fn size_hint(&self) -> SizeHint {
        self.inner
            .as_ref()
            .map_or_else(|| SizeHint::with_exact(0), HttpBody::size_hint)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::future::poll_fn;
    use std::{
        convert::Infallible,
        sync::atomic::{AtomicUsize, Ordering},
    };
    use tower::ServiceExt;

    struct Frames(Vec<Bytes>);
    impl HttpBody for Frames {
        type Data = Bytes;
        type Error = Infallible;
        fn poll_frame(
            self: Pin<&mut Self>,
            _: &mut Context<'_>,
        ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
            Poll::Ready(self.get_mut().0.pop().map(|data| Ok(Frame::data(data))))
        }
    }
    fn body() -> Body {
        Body::new(Frames(vec![Bytes::from_static(b"bounded response")]))
    }
    fn limits(active: usize, bytes: usize) -> Gate {
        Gate::new(active, bytes, 8, Duration::from_secs(2)).unwrap()
    }
    fn available(gate: &Gate) -> (usize, usize) {
        let state = gate.0.state.lock().unwrap();
        (state.active, state.bytes)
    }
    #[test]
    fn routed_worker_share_follows_every_existing_rpc_owner_without_a_cycle() {
        let global = limits(2, 16);
        let worker = limits(1, 8);
        let permit = global.reserve().unwrap();
        let deadline = permit.deadline;
        // A public decoder/frame may already own the RPC before routing.
        let old_owner = Arc::clone(&permit);
        let weak = Arc::downgrade(&permit);
        permit.bind_worker(&worker).unwrap();
        assert_eq!(permit.deadline, deadline);
        assert_eq!(available(&worker), (1, 8));
        assert_eq!(
            permit.bind_worker(&worker).unwrap_err().code(),
            tonic::Code::Internal
        );
        let other = global.reserve().unwrap();
        assert_eq!(
            other.bind_worker(&worker).unwrap_err().code(),
            tonic::Code::ResourceExhausted
        );
        drop(other);
        drop(permit);
        assert_eq!(available(&global), (1, 8));
        assert_eq!(available(&worker), (1, 8));
        drop(old_owner);
        assert!(weak.upgrade().is_none());
        assert_eq!(available(&global), (0, 0));
        assert_eq!(available(&worker), (0, 0));
    }
    #[tokio::test]
    async fn rejects_before_decoder_and_retains_response_until_eof_or_drop() {
        for complete in [false, true] {
            let calls = Arc::new(AtomicUsize::new(0));
            let inner = tower::service_fn({
                let calls = Arc::clone(&calls);
                move |_: http::Request<Body>| {
                    calls.fetch_add(1, Ordering::SeqCst);
                    async { Ok::<_, Infallible>(http::Response::new(body())) }
                }
            });
            let gate = limits(1, 8);
            let mut service = gate.layer(inner);
            let mut first = service
                .ready()
                .await
                .unwrap()
                .call(http::Request::new(Body::empty()))
                .await
                .unwrap();
            assert_eq!(available(&gate), (1, 8));
            let rejected = service
                .ready()
                .await
                .unwrap()
                .call(http::Request::new(body()))
                .await
                .unwrap();
            assert_eq!(rejected.headers()["grpc-status"], "8");
            assert_eq!(calls.load(Ordering::SeqCst), 1);
            if complete {
                assert!(poll_fn(|cx| Pin::new(first.body_mut()).poll_frame(cx))
                    .await
                    .unwrap()
                    .is_ok());
                assert_eq!(available(&gate), (1, 8));
                assert!(poll_fn(|cx| Pin::new(first.body_mut()).poll_frame(cx))
                    .await
                    .is_none());
                assert_eq!(available(&gate), (0, 0));
            }
            drop(first);
            assert_eq!(available(&gate), (0, 0));
            let next = service
                .ready()
                .await
                .unwrap()
                .call(http::Request::new(Body::empty()))
                .await
                .unwrap();
            assert_eq!(calls.load(Ordering::SeqCst), 2);
            drop(next);
        }
    }
    #[tokio::test]
    async fn byte_budget_task_and_inbound_owners_survive_unary_completion() {
        let gate = limits(2, 8);
        let permit = gate.reserve().unwrap();
        let retained_task = Arc::clone(&permit);
        let inbound = retained(body(), Arc::clone(&permit));
        assert_eq!(
            gate.reserve().err().unwrap().code(),
            tonic::Code::ResourceExhausted
        );
        drop(permit);
        drop(inbound);
        assert_eq!(available(&gate), (1, 8));
        drop(retained_task);
        assert_eq!(available(&gate), (0, 0));
        let permit = gate.reserve().unwrap();
        gate.close();
        assert_eq!(
            gate.reserve().err().unwrap().code(),
            tonic::Code::Unavailable
        );
        drop(permit);
        assert_eq!(available(&gate), (0, 0));
    }
    #[tokio::test]
    async fn unfinished_decode_and_unconsumed_response_are_deadline_bounded() {
        let gate = Gate::new(1, 8, 8, Duration::from_millis(20)).unwrap();
        let inner = tower::service_fn(|_: http::Request<Body>| {
            futures_util::future::pending::<Result<http::Response<Body>, Infallible>>()
        });
        let response = gate
            .layer(inner)
            .oneshot(http::Request::new(body()))
            .await
            .unwrap();
        assert_eq!(response.headers()["grpc-status"], "4");
        assert_eq!(available(&gate), (0, 0));
        let permit = gate.reserve().unwrap();
        let mut response = retained(body(), permit);
        tokio::time::sleep(Duration::from_millis(30)).await;
        assert_eq!(
            poll_fn(|cx| Pin::new(&mut response).poll_frame(cx))
                .await
                .unwrap()
                .unwrap_err()
                .code(),
            tonic::Code::DeadlineExceeded
        );
        assert_eq!(available(&gate), (0, 0));
    }
    #[test]
    fn invalid_limits_fail_closed() {
        for (active, bytes, per_rpc, ms) in [(0, 8, 8, 1), (1, 8, 0, 1), (1, 7, 8, 1), (1, 8, 8, 0)]
        {
            assert!(Gate::new(active, bytes, per_rpc, Duration::from_millis(ms)).is_err());
        }
    }
    #[tokio::test]
    async fn terminal_paths_drop_buffer_before_returning_its_permit_while_outer_body_survives() {
        struct Buffered {
            gate: Gate,
            dropped: Arc<AtomicUsize>,
            covered_at_drop: Arc<AtomicUsize>,
            bytes: Vec<u8>,
        }
        impl Drop for Buffered {
            fn drop(&mut self) {
                if available(&self.gate) == (1, 8) && self.bytes.len() == 8 {
                    self.covered_at_drop.store(1, Ordering::SeqCst);
                }
                self.dropped.fetch_add(1, Ordering::SeqCst);
            }
        }
        impl HttpBody for Buffered {
            type Data = Bytes;
            type Error = Status;
            fn poll_frame(
                self: Pin<&mut Self>,
                _: &mut Context<'_>,
            ) -> Poll<Option<Result<Frame<Bytes>, Status>>> {
                Poll::Ready(Some(Err(Status::internal("controlled body error"))))
            }
        }
        for deadline in [false, true] {
            let gate = Gate::new(1, 8, 8, Duration::from_millis(20)).unwrap();
            let dropped = Arc::new(AtomicUsize::new(0));
            let covered_at_drop = Arc::new(AtomicUsize::new(0));
            let permit = gate.reserve().unwrap();
            let inner = Body::new(Buffered {
                gate: gate.clone(),
                dropped: Arc::clone(&dropped),
                covered_at_drop: Arc::clone(&covered_at_drop),
                bytes: vec![0; 8],
            });
            let mut outer = retained(inner, permit);
            if deadline {
                tokio::time::sleep(Duration::from_millis(30)).await;
            }
            let error = poll_fn(|cx| Pin::new(&mut outer).poll_frame(cx))
                .await
                .unwrap()
                .unwrap_err();
            assert_eq!(
                error.code(),
                if deadline {
                    tonic::Code::DeadlineExceeded
                } else {
                    tonic::Code::Internal
                }
            );
            assert_eq!(
                dropped.load(Ordering::SeqCst),
                1,
                "terminal outer object must not retain an unaccounted buffer"
            );
            assert_eq!(covered_at_drop.load(Ordering::SeqCst), 1);
            assert_eq!(available(&gate), (0, 0));
            assert!(outer.is_end_stream());
            assert_eq!(outer.size_hint().exact(), Some(0));
            drop(outer);
        }
    }
    #[tokio::test]
    async fn issued_frame_keeps_bytes_reserved_beyond_body_eof_and_drop() {
        let gate = limits(1, 8);
        let mut outer = retained(body(), gate.reserve().unwrap());
        let frame = poll_fn(|cx| Pin::new(&mut outer).poll_frame(cx))
            .await
            .unwrap()
            .unwrap();
        assert!(poll_fn(|cx| Pin::new(&mut outer).poll_frame(cx))
            .await
            .is_none());
        drop(outer);
        assert_eq!(available(&gate), (1, 8));
        assert_eq!(
            gate.reserve().err().unwrap().code(),
            tonic::Code::ResourceExhausted
        );
        assert_eq!(frame.data_ref().unwrap().as_ref(), b"bounded response");
        drop(frame);
        assert_eq!(available(&gate), (0, 0));
    }

    #[tokio::test]
    async fn generated_clients_private_body_and_frame_keep_reservation_after_caller_abort() {
        use envoy_types::pb::envoy::service::{
            auth::v3::{authorization_client::AuthorizationClient, CheckRequest},
            ext_proc::v3::{external_processor_client::ExternalProcessorClient, ProcessingRequest},
        };
        for unary in [true, false] {
            let gate = limits(1, 8);
            let (sender, mut receiver) = tokio::sync::mpsc::channel(1);
            let inner = tower::service_fn(move |request: http::Request<Body>| {
                assert!(sender.try_send(request.into_body()).is_ok());
                futures_util::future::pending::<Result<http::Response<Body>, Infallible>>()
            });
            let transport = Transport::new(inner, Some(gate.reserve().unwrap()));
            let caller = if unary {
                tokio::spawn(async move {
                    AuthorizationClient::new(transport)
                        .check(CheckRequest::default())
                        .await
                        .map(|_| ())
                })
            } else {
                tokio::spawn(async move {
                    ExternalProcessorClient::new(transport)
                        .process(futures_util::stream::iter([ProcessingRequest::default()]))
                        .await
                        .map(|_| ())
                })
            };
            let mut queued = receiver.recv().await.unwrap();
            caller.abort();
            assert!(caller.await.is_err());
            assert_eq!(
                available(&gate),
                (1, 8),
                "a transport-owned encoded body must retain its wire reservation"
            );
            let frame = poll_fn(|cx| Pin::new(&mut queued).poll_frame(cx))
                .await
                .unwrap()
                .unwrap();
            assert!(poll_fn(|cx| Pin::new(&mut queued).poll_frame(cx))
                .await
                .is_none());
            drop(queued);
            assert_eq!(
                available(&gate),
                (1, 8),
                "issued frame survives caller and body"
            );
            let bytes = match frame.into_data() {
                Ok(bytes) => bytes,
                Err(_) => panic!("expected generated client data frame"),
            };
            let cloned = bytes.clone();
            let sliced = cloned.slice(..1);
            drop((bytes, cloned));
            assert_eq!(
                available(&gate),
                (1, 8),
                "only a slice of issued encoded bytes remains"
            );
            drop(sliced);
            assert_eq!(available(&gate), (0, 0));
        }
    }
}
