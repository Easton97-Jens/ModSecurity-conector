// SPDX-License-Identifier: Apache-2.0
//! Bounded asynchronous HTTP input/output over the same owner-thread pipeline.

use super::*;
use crate::runtime::async_io::AsyncStream;
use std::task::Poll;

/// A checked TCP connection converted to an executor's asynchronous stream.
/// Endpoint identity, admission start and absolute read deadline come from the
/// original kernel socket, never request fields. It contains no native handle
/// until serve runs on the Runtime owner. No Debug implementation is provided.
pub struct AsyncConnection<S> {
    stream: S,
    peer: SocketAddrV4,
    local: SocketAddrV4,
    read_deadline: u64,
    timeout_ms: u64,
}

impl Connection {
    /// Convert the already nonblocking, endpoint-checked owned socket without
    /// refreshing its read deadline. The adapter must preserve this socket's
    /// identity and use its actual async I/O; no native state crosses threads.
    ///
    /// # Errors
    /// The caller's executor/socket conversion failed.
    pub fn into_async<S: AsyncStream>(
        self,
        adapt: impl FnOnce(TcpStream) -> Result<S, Error>,
    ) -> Result<AsyncConnection<S>, Error> {
        Ok(AsyncConnection {
            stream: adapt(self.stream)?,
            peer: self.peer,
            local: self.local,
            read_deadline: self.read_deadline,
            timeout_ms: self.timeout_ms,
        })
    }
}

impl AcceptedConnection {
    /// Serve one async request while retaining admission through all actual
    /// socket I/O and native cleanup. Cancelling this consuming future drops
    /// its socket, native session/write receipt and reservation on the owner.
    ///
    /// # Errors
    /// Conversion or the same configuration/write errors as AsyncConnection.
    pub async fn serve_async<S: AsyncStream>(
        self,
        service: &Service<'_, '_, impl RuntimeOps>,
        original_uri_headers: &'static [&'static str],
        adapt: impl FnOnce(TcpStream) -> Result<S, Error>,
    ) -> Result<Report, Error> {
        let connection = self.connection.into_async(adapt)?;
        let result = connection.serve(service, original_uri_headers).await;
        drop(self.permit);
        result
    }
}

impl<S: AsyncStream> AsyncConnection<S> {
    /// Consume one bounded request and write one complete authorization reply.
    /// The future retains the original wiped head across body awaits and all
    /// native state stays on its owner. Yield between chunks even when I/O is
    /// immediately ready, allowing other owner futures/private polling to run.
    /// Cancellation drops the original transaction or unpublished write lease.
    /// No pipeline or synthetic engine/metadata path is introduced.
    ///
    /// # Errors
    /// Invalid fixed mapping/configuration, unavailable clock or reply I/O
    /// failure. Malformed/timed-out requests receive their normal typed reply
    /// when the peer is still writable. This supplies no worker/controller.
    pub async fn serve<O: RuntimeOps>(
        mut self,
        service: &Service<'_, '_, O>,
        original_uri_headers: &'static [&'static str],
    ) -> Result<Report, Error> {
        validate_uri_headers(original_uri_headers)?;
        let limits = request_head::Limits::from_configuration(service.runtime.configuration())?;
        let mut buffer = Zeroizing::new(vec![0; limits.capacity()]);
        let used = match self.read_head(&mut buffer).await {
            Ok(used) => used,
            Err(failure) => return self.write(invalid_reply(service, failure.code)).await,
        };
        let head = match request_head::parse(&buffer[..used], limits) {
            Ok(Some(head)) => head,
            _ => {
                return self
                    .write(invalid_reply(service, ErrorCode::HostApiFailure))
                    .await
            }
        };
        if head.metadata(original_uri_headers).is_err() {
            return self
                .write(invalid_reply(service, ErrorCode::HostApiFailure))
                .await;
        }
        let client_address = Zeroizing::new(self.peer.ip().to_string());
        let server_address = Zeroizing::new(self.local.ip().to_string());
        let request = match head.map_request(
            original_uri_headers,
            Endpoint {
                address: Some(&client_address),
                port: i32::from(self.peer.port()),
            },
            Endpoint {
                address: Some(&server_address),
                port: i32::from(self.local.port()),
            },
            &service.runtime.configuration().request_contract(),
        ) {
            Ok(request) => request,
            Err(_) => {
                let mut reply = service.failure(ErrorCode::HostApiFailure, Some(400));
                reply.decision_name = "mapping_error";
                reply.terminal_marker = None;
                return self.write(reply).await;
            }
        };
        let mut authorization = service.begin(&request, head.content_length() as u64);
        let mut prefix = head.body_prefix();
        let mut scratch = Zeroizing::new([0; super::super::BODY_CHUNK]);
        while authorization.remaining() != 0 {
            let capacity = usize::try_from(authorization.remaining().min(scratch.len() as u64))
                .expect("bounded authorization chunk");
            let chunk = if prefix.is_empty() {
                match self
                    .stream
                    .receive_some(&mut scratch[..capacity], self.read_deadline)
                    .await
                {
                    Ok(size) if size != 0 && size <= capacity => &scratch[..size],
                    result => {
                        let failure = result.err().map_or_else(
                            || {
                                error(
                                    ErrorCode::HostApiFailure,
                                    "HTTP body reader returned invalid progress",
                                )
                            },
                            io_error,
                        );
                        return self.write(authorization.abort(failure)).await;
                    }
                }
            } else {
                let size = capacity.min(prefix.len());
                let chunk = &prefix[..size];
                prefix = &prefix[size..];
                chunk
            };
            if authorization.append(chunk).is_err() {
                break;
            }
            cooperate().await;
        }
        self.write(authorization.finish()).await
    }

    async fn read_head(&mut self, output: &mut [u8]) -> Result<usize, Error> {
        let mut used = 0;
        loop {
            if used == output.len() {
                return Err(error(
                    ErrorCode::HostApiFailure,
                    "HTTP head exceeds its receive bound",
                ));
            }
            let capacity = output.len() - used;
            let size = match self
                .stream
                .receive_some(&mut output[used..], self.read_deadline)
                .await
            {
                Ok(size) if size != 0 && size <= capacity => size,
                result => {
                    return Err(result.err().map_or_else(
                        || {
                            error(
                                ErrorCode::HostApiFailure,
                                "HTTP head reader returned invalid progress",
                            )
                        },
                        io_error,
                    ))
                }
            };
            used += size;
            if output[..used].windows(4).any(|bytes| bytes == b"\r\n\r\n") {
                return Ok(used);
            }
            cooperate().await;
        }
    }

    async fn write<O: RuntimeOps>(mut self, reply: Reply<'_, '_, O>) -> Result<Report, Error> {
        let report = Report {
            status: reply.status(),
            error_code: reply.error_code(),
        };
        let end = deadline(self.timeout_ms)?;
        let (receipt, bytes) = reply.prepare()?;
        match self.stream.send_all(bytes.as_bytes(), end).await {
            IoResult::Ok => {
                receipt.written();
                Ok(report)
            }
            failure => Err(io_error(failure)),
        }
    }
}

async fn cooperate() {
    let mut yielded = false;
    std::future::poll_fn(|context| {
        if yielded {
            Poll::Ready(())
        } else {
            yielded = true;
            context.waker().wake_by_ref();
            Poll::Pending
        }
    })
    .await;
}
