// SPDX-License-Identifier: Apache-2.0
//! Loopback authorization connections and bounded listener admission.
//!
//! This adapter creates no native workers or controller. A bounded scheduler must
//! adopt immediately after accept, so queue time consumes the same read deadline.
//! It must preserve Runtime/transaction ownership and drain before engine teardown.

use super::{error, request_head, Reply, Service};
use crate::error::{Error, ErrorCode};
use crate::os;
use crate::request::Endpoint;
use crate::runtime::connector_runtime::RuntimeOps;
use crate::runtime::socket_io::{self, IoResult};
use crate::transaction_contract::clock_now_ms;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream};
use std::os::fd::AsFd;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use zeroize::Zeroizing;

mod asynchronous;
pub use asynchronous::AsyncConnection;

/// C's authorization connection timeout default and upper bound in milliseconds.
pub const DEFAULT_TIMEOUT_MS: u64 = 5000;
/// Largest accepted authorization connection timeout.
pub const MAX_TIMEOUT_MS: u64 = 600000;

/// Bounded listener admission and per-connection I/O deadline.
#[derive(Clone, Copy)]
pub struct Options {
    /// Connection reservations, including accepted sockets queued by a caller.
    pub maximum_connections: usize,
    /// Absolute header/body read deadline and separate reply write budget.
    pub timeout_ms: u64,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            maximum_connections: 8,
            timeout_ms: DEFAULT_TIMEOUT_MS,
        }
    }
}
impl Options {
    fn validate(self) -> Result<(), Error> {
        if !os::SUPPORTED
            || !(1..=64).contains(&self.maximum_connections)
            || !(1..=MAX_TIMEOUT_MS).contains(&self.timeout_ms)
        {
            return Err(error(
                ErrorCode::InvalidConfig,
                "invalid HTTP TCP listener limits",
            ));
        }
        Ok(())
    }
}

struct Permit(Arc<AtomicUsize>);
impl Drop for Permit {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Nonblocking loopback listener with a kernel queue of 32 and bounded accepted
/// connection reservations. It creates no scheduler, threads or native handles.
pub struct Listener {
    socket: Option<TcpListener>,
    address: SocketAddrV4,
    options: Options,
    active: Arc<AtomicUsize>,
}
impl Listener {
    /// Bind the explicitly configured literal 127.0.0.1 address, port 1..65535.
    /// Wildcards, IPv6 and ephemeral production binds are not accepted.
    ///
    /// # Errors
    /// Invalid address/limits, bind failure or socket setup failure.
    pub fn bind(address: SocketAddrV4, options: Options) -> Result<Self, Error> {
        options.validate()?;
        if *address.ip() != Ipv4Addr::LOCALHOST || address.port() == 0 {
            return Err(error(
                ErrorCode::InvalidConfig,
                "HTTP listener requires literal 127.0.0.1 and a nonzero port",
            ));
        }
        let socket =
            TcpListener::bind(address).map_err(|_| error(ErrorCode::Io, "HTTP TCP bind failed"))?;
        Self::from_socket(socket, options)
    }

    fn from_socket(socket: TcpListener, options: Options) -> Result<Self, Error> {
        options.validate()?;
        let Ok(SocketAddr::V4(address)) = socket.local_addr() else {
            return Err(error(ErrorCode::Io, "HTTP listener address is unavailable"));
        };
        if *address.ip() != Ipv4Addr::LOCALHOST || address.port() == 0 {
            return Err(error(
                ErrorCode::InvalidConfig,
                "HTTP listener endpoint is invalid",
            ));
        }
        socket
            .set_nonblocking(true)
            .map_err(|_| error(ErrorCode::Io, "HTTP listener nonblocking setup failed"))?;
        os::set_listen_backlog(socket.as_fd(), 32)
            .map_err(|_| error(ErrorCode::Io, "HTTP listener backlog setup failed"))?;
        Ok(Self {
            socket: Some(socket),
            address,
            options,
            active: Arc::new(AtomicUsize::new(0)),
        })
    }

    /// Actual listening endpoint.
    #[must_use]
    pub const fn address(&self) -> SocketAddrV4 {
        self.address
    }

    /// Accepted sockets still owned by a caller, including a running serve.
    #[must_use]
    pub fn active_connections(&self) -> usize {
        self.active.load(Ordering::Acquire)
    }

    /// Accept at most one connection, starting its read deadline immediately.
    /// Capacity remains reserved until serve returns or the socket is dropped.
    /// None means no queued peer. At capacity, leave peers in the bounded kernel
    /// queue for caller-controlled backpressure; no new worker is created.
    ///
    /// # Errors
    /// Stopped listener, exhausted admission, accept or connection setup failure.
    pub fn accept(&self) -> Result<Option<AcceptedConnection>, Error> {
        let socket = self
            .socket
            .as_ref()
            .ok_or_else(|| error(ErrorCode::RuntimeUnavailable, "HTTP listener is stopped"))?;
        // fetch_update is deprecated by current Stable; try_update is newer
        // than the MSRV. Keep the same bounded reservation with stable CAS.
        let mut count = self.active.load(Ordering::Acquire);
        loop {
            if count >= self.options.maximum_connections {
                return Err(error(
                    ErrorCode::RuntimeUnavailable,
                    "HTTP connection admission is exhausted",
                ));
            }
            match self.active.compare_exchange_weak(
                count,
                count + 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => break,
                Err(observed) => count = observed,
            }
        }
        let permit = Permit(self.active.clone());
        let stream = match socket.accept() {
            Ok((stream, _)) => stream,
            Err(failure) if failure.kind() == std::io::ErrorKind::WouldBlock => return Ok(None),
            Err(_) => return Err(error(ErrorCode::Io, "HTTP TCP accept failed")),
        };
        let connection = Connection::adopt(stream, self.options.timeout_ms)?;
        Ok(Some(AcceptedConnection { connection, permit }))
    }

    /// Stop new admission. Accepted sockets retain their permits and may drain
    /// before the controller shuts down its companion registry and native engine.
    pub fn stop_accepting(&mut self) {
        self.socket.take();
    }
}

/// An admitted socket holding one listener reservation, with no native handle.
pub struct AcceptedConnection {
    connection: Connection,
    permit: Permit,
}
impl AcceptedConnection {
    /// Serve on the caller's Runtime owner thread and release admission only
    /// after all reply I/O and request-owned cleanup have returned.
    ///
    /// # Errors
    /// The same errors as [`Connection::serve`].
    pub fn serve<O: RuntimeOps>(
        self,
        service: &Service<'_, '_, O>,
        original_uri_headers: &'static [&'static str],
    ) -> Result<Report, Error> {
        let result = self.connection.serve(service, original_uri_headers);
        drop(self.permit);
        result
    }
}

/// Accepted socket plus absolute read deadline. No native handle crosses threads
/// with this object; serve runs entirely on the caller's Runtime owner thread.
pub struct Connection {
    stream: TcpStream,
    peer: SocketAddrV4,
    local: SocketAddrV4,
    read_deadline: u64,
    timeout_ms: u64,
}

/// Payload-free observation of the authorization response, not the host outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    /// Status actually written to the authorization socket.
    pub status: i32,
    /// Technical classification, or None for a native allow/deny/redirect.
    pub error_code: ErrorCode,
}

impl Connection {
    /// Adopt immediately after accept. Require a real IPv4 socket bound to the
    /// literal 127.0.0.1 endpoint and a loopback peer. Use nonblocking I/O and
    /// the actual kernel endpoints; forwarding headers never supply identity.
    ///
    /// # Errors
    /// Unsupported platform, invalid timeout/endpoints or socket setup failure.
    pub fn adopt(stream: TcpStream, timeout_ms: u64) -> Result<Self, Error> {
        if !os::SUPPORTED || !(1..=MAX_TIMEOUT_MS).contains(&timeout_ms) {
            return Err(error(
                ErrorCode::InvalidConfig,
                "invalid HTTP TCP platform or timeout",
            ));
        }
        let read_deadline = deadline(timeout_ms)?;
        let (Ok(SocketAddr::V4(peer)), Ok(SocketAddr::V4(local))) =
            (stream.peer_addr(), stream.local_addr())
        else {
            return Err(error(ErrorCode::Io, "HTTP TCP endpoints are unavailable"));
        };
        if *local.ip() != Ipv4Addr::LOCALHOST || !peer.ip().is_loopback() {
            return Err(error(
                ErrorCode::InvalidConfig,
                "HTTP authorization requires loopback IPv4",
            ));
        }
        stream
            .set_nonblocking(true)
            .map_err(|_| error(ErrorCode::Io, "HTTP TCP nonblocking setup failed"))?;
        Ok(Self {
            stream,
            peer,
            local,
            read_deadline,
            timeout_ms,
        })
    }

    /// Read one request, evaluate the complete entity with the existing Service,
    /// write one bounded reply with a fresh write deadline, then close. No request
    /// pipeline, body prefix truncation or private header/capability logging.
    ///
    /// # Errors
    /// Invalid parser configuration, local clock failure or reply write failure.
    /// Malformed/incomplete/timed-out requests receive their explicit HTTP reply
    /// when the peer is still writable. Native transaction cleanup is RAII-owned.
    pub fn serve<O: RuntimeOps>(
        mut self,
        service: &Service<'_, '_, O>,
        original_uri_headers: &'static [&'static str],
    ) -> Result<Report, Error> {
        // Validate the fixed profile before reading client data.
        validate_uri_headers(original_uri_headers)?;
        let limits = request_head::Limits::from_configuration(service.runtime.configuration())?;
        let mut buffer = Zeroizing::new(vec![0u8; limits.capacity()]);
        let used = match self.read_head(&mut buffer) {
            Ok(used) => used,
            Err(failure) => {
                let reply = invalid_reply(service, failure.code);
                return self.write(reply);
            }
        };
        let head = match request_head::parse(&buffer[..used], limits) {
            Ok(Some(head)) => head,
            _ => return self.write(invalid_reply(service, ErrorCode::HostApiFailure)),
        };
        // Metadata errors occur before the mapping callback in the C service.
        if head.metadata(original_uri_headers).is_err() {
            return self.write(invalid_reply(service, ErrorCode::HostApiFailure));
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
                return self.write(reply);
            }
        };
        let prefix = head.body_prefix();
        let mut prefix_offset = 0;
        let reply = service.authorize_stream(&request, head.content_length() as u64, |output| {
            if prefix_offset < prefix.len() {
                let size = output.len().min(prefix.len() - prefix_offset);
                output[..size].copy_from_slice(&prefix[prefix_offset..prefix_offset + size]);
                prefix_offset += size;
                Ok(size)
            } else {
                socket_io::receive_some(&mut self.stream, output, self.read_deadline)
                    .map_err(io_error)
            }
        });
        self.write(reply)
    }

    fn read_head(&mut self, buffer: &mut [u8]) -> Result<usize, Error> {
        let mut used = 0;
        loop {
            if used == buffer.len() {
                return Err(error(
                    ErrorCode::HostApiFailure,
                    "HTTP head exceeds its receive bound",
                ));
            }
            let size =
                socket_io::receive_some(&mut self.stream, &mut buffer[used..], self.read_deadline)
                    .map_err(io_error)?;
            used += size;
            if buffer[..used].windows(4).any(|bytes| bytes == b"\r\n\r\n") {
                return Ok(used);
            }
        }
    }

    fn write<O: RuntimeOps>(self, reply: Reply<'_, '_, O>) -> Result<Report, Error> {
        let report = Report {
            status: reply.status(),
            error_code: reply.error_code(),
        };
        let end = deadline(self.timeout_ms)?;
        reply.write_with(
            |bytes| match socket_io::send_all(&self.stream, bytes, end) {
                IoResult::Ok => Ok(()),
                result => Err(io_error(result)),
            },
        )?;
        Ok(report)
    }
}

fn validate_uri_headers(headers: &[&str]) -> Result<(), Error> {
    if headers.len() > crate::limits::MAX_HEADER_COUNT
        || headers.iter().any(|name| !super::valid_name(name))
    {
        return Err(error(
            ErrorCode::InvalidConfig,
            "invalid HTTP URI mapping profile",
        ));
    }
    Ok(())
}

fn invalid_reply<'s, 'r, O: RuntimeOps>(
    service: &Service<'s, 'r, O>,
    code: ErrorCode,
) -> Reply<'s, 'r, O> {
    let mut reply = service.failure(
        code,
        Some(if code == ErrorCode::Timeout { 408 } else { 400 }),
    );
    reply.decision_name = "invalid_request";
    reply.terminal_marker = None;
    reply
}

fn deadline(timeout_ms: u64) -> Result<u64, Error> {
    let now = clock_now_ms();
    if now == 0 {
        return Err(error(ErrorCode::Io, "HTTP monotonic clock is unavailable"));
    }
    now.checked_add(timeout_ms)
        .ok_or_else(|| error(ErrorCode::Io, "HTTP deadline overflow"))
}

fn io_error(result: IoResult) -> Error {
    error(
        if result == IoResult::Timeout {
            ErrorCode::Timeout
        } else {
            ErrorCode::Io
        },
        "HTTP authorization socket transfer failed",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listener_rejects_nonlocal_endpoints_and_unbounded_options() {
        for (ip, port) in [
            (Ipv4Addr::UNSPECIFIED, 80),
            (Ipv4Addr::LOCALHOST, 0),
            (Ipv4Addr::new(127, 0, 0, 2), 80),
        ] {
            assert!(Listener::bind(SocketAddrV4::new(ip, port), Options::default()).is_err());
        }
        for options in [
            Options {
                maximum_connections: 0,
                ..Options::default()
            },
            Options {
                maximum_connections: 65,
                ..Options::default()
            },
            Options {
                timeout_ms: 0,
                ..Options::default()
            },
            Options {
                timeout_ms: MAX_TIMEOUT_MS + 1,
                ..Options::default()
            },
        ] {
            assert!(options.validate().is_err());
        }
    }

    #[test]
    fn listener_capacity_is_owned_by_accepted_sockets_and_survives_stop() {
        let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let mut listener = Listener::from_socket(
            socket,
            Options {
                maximum_connections: 1,
                ..Options::default()
            },
        )
        .unwrap();
        assert!(listener.accept().unwrap().is_none());
        assert_eq!(listener.active_connections(), 0);
        let peer = TcpStream::connect(listener.address()).unwrap();
        let accepted = listener.accept().unwrap().unwrap();
        assert_eq!(listener.active_connections(), 1);
        let waiting_peer = TcpStream::connect(listener.address()).unwrap();
        assert!(listener.accept().is_err());
        drop(accepted);
        assert_eq!(listener.active_connections(), 0);
        let draining = listener.accept().unwrap().unwrap();
        listener.stop_accepting();
        assert_eq!(listener.active_connections(), 1);
        assert!(listener.accept().is_err());
        drop(draining);
        assert_eq!(listener.active_connections(), 0);
        drop((peer, waiting_peer));
    }
}
