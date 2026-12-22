// SPDX-License-Identifier: Apache-2.0
//! Actual Tokio socket I/O; no native transaction or worker is stored here.

use modsecurity_core::{
    error::{Error, ErrorCode},
    runtime::async_io::{AsyncFrameStream, AsyncStream, IoResult},
    transaction_contract::clock_now_ms,
};
use std::{
    io, net::TcpStream as StdTcpStream, os::unix::net::UnixStream as StdUnixStream, time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpStream, UnixStream},
    time::{timeout_at, Instant},
};

/// Owned executor transport. Construct it through the concrete TCP/Unix
/// adoption methods within an active Tokio I/O runtime. Data stays in the
/// caller's wiped buffers; Debug is deliberately absent. Native auto-traits
/// belong to the enclosing Core connection/future, not this transport.
pub struct Transport<S> {
    stream: S,
    peer: Option<(u32, u32)>,
}
/// Already checked HTTP TCP socket converted for asynchronous I/O.
pub type TcpIo = Transport<TcpStream>;
/// Private Unix socket with actual kernel peer credentials.
pub type UnixIo = Transport<UnixStream>;

fn failure(message: &'static str) -> Error {
    Error::with(ErrorCode::Io, message, "traefik_async_io")
}

impl Transport<TcpStream> {
    /// Preserve the actual owned TCP socket when registering with Tokio.
    /// Core's checked Connection supplies endpoints/admission/read deadline.
    ///
    /// # Errors
    /// Nonblocking setup or executor socket registration failed.
    pub fn adopt(stream: StdTcpStream) -> Result<Self, Error> {
        stream
            .set_nonblocking(true)
            .map_err(|_| failure("HTTP nonblocking setup failed"))?;
        Ok(Self {
            stream: TcpStream::from_std(stream)
                .map_err(|_| failure("HTTP executor registration failed"))?,
            peer: None,
        })
    }
}
impl Transport<UnixStream> {
    /// Preserve the actual owned private socket and read its kernel peer UID/GID.
    /// Core's MRC1 constructor verifies them against its explicit local profile.
    ///
    /// # Errors
    /// Nonblocking/registration/peer-credential lookup failed.
    pub fn adopt(stream: StdUnixStream) -> Result<Self, Error> {
        stream
            .set_nonblocking(true)
            .map_err(|_| failure("MRC1 nonblocking setup failed"))?;
        let stream = UnixStream::from_std(stream)
            .map_err(|_| failure("MRC1 executor registration failed"))?;
        let peer = stream
            .peer_cred()
            .map_err(|_| failure("MRC1 kernel peer lookup failed"))?;
        Ok(Self {
            stream,
            peer: Some((peer.uid(), peer.gid())),
        })
    }
}

fn remaining(deadline_ms: u64) -> Result<Duration, IoResult> {
    let now = clock_now_ms();
    if now == 0 || deadline_ms == 0 {
        return Err(IoResult::Error);
    }
    let left = deadline_ms
        .checked_sub(now)
        .filter(|left| *left != 0)
        .ok_or(IoResult::Timeout)?;
    Ok(Duration::from_millis(left))
}
fn deadline(deadline_ms: u64) -> Result<Instant, IoResult> {
    Instant::now()
        .checked_add(remaining(deadline_ms)?)
        .ok_or(IoResult::Error)
}
fn io_failure(error: &io::Error) -> IoResult {
    match error.kind() {
        io::ErrorKind::BrokenPipe
        | io::ErrorKind::ConnectionReset
        | io::ErrorKind::UnexpectedEof
        | io::ErrorKind::WriteZero => IoResult::PeerClosed,
        _ => IoResult::Error,
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> AsyncStream for Transport<S> {
    async fn receive_some(
        &mut self,
        output: &mut [u8],
        deadline_ms: u64,
    ) -> Result<usize, IoResult> {
        if output.is_empty() {
            return Ok(0);
        }
        let end = deadline(deadline_ms)?;
        loop {
            let result = timeout_at(end, self.stream.read(output)).await;
            match result {
                Err(_) => return Err(IoResult::Timeout),
                Ok(Err(failure)) if failure.kind() == io::ErrorKind::Interrupted => {}
                Ok(Err(failure)) => return Err(io_failure(&failure)),
                Ok(Ok(0)) => return Err(IoResult::PeerClosed),
                Ok(Ok(size)) => {
                    remaining(deadline_ms)?;
                    return Ok(size);
                }
            }
        }
    }
    async fn send_all(&mut self, data: &[u8], deadline_ms: u64) -> IoResult {
        if data.is_empty() {
            return IoResult::Ok;
        }
        let end = match deadline(deadline_ms) {
            Ok(end) => end,
            Err(failure) => return failure,
        };
        // Retain the offset across Pending/EINTR; never retry the whole buffer.
        // Cancellation consumes/drops the enclosing Core connection.
        let mut offset = 0;
        while offset < data.len() {
            match timeout_at(end, self.stream.write(&data[offset..])).await {
                Err(_) => return IoResult::Timeout,
                Ok(Err(failure)) if failure.kind() == io::ErrorKind::Interrupted => {}
                Ok(Err(failure)) => return io_failure(&failure),
                Ok(Ok(0)) => return IoResult::PeerClosed,
                Ok(Ok(size)) => offset += size,
            }
            if let Err(failure) = remaining(deadline_ms) {
                return failure;
            }
        }
        IoResult::Ok
    }
}
impl AsyncFrameStream for Transport<UnixStream> {
    fn peer_identity(&self) -> Option<(u32, u32)> {
        self.peer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(flavor = "current_thread")]
    async fn real_private_peer_bytes_and_absolute_partial_read_timeout() {
        let (server, client) = StdUnixStream::pair().unwrap();
        let mut server = UnixIo::adopt(server).unwrap();
        let mut client = UnixIo::adopt(client).unwrap();
        assert_eq!(
            server.peer_identity(),
            Some((
                modsecurity_core::os::effective_uid(),
                modsecurity_core::os::effective_gid()
            ))
        );
        let end = clock_now_ms() + 2000;
        assert_eq!(client.send_all(b"ab", end).await, IoResult::Ok);
        let mut input = [0; 2];
        assert_eq!(server.receive_exact(&mut input, end).await, IoResult::Ok);
        assert_eq!(input, *b"ab");
        let end = clock_now_ms() + 30;
        assert_eq!(client.send_all(b"c", end).await, IoResult::Ok);
        assert_eq!(
            server.receive_exact(&mut input, end).await,
            IoResult::Timeout
        );
        assert_eq!(input[0], b'c');
        assert!(clock_now_ms() >= end);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn empty_io_needs_no_deadline_and_peer_close_is_typed() {
        let (server, client) = StdUnixStream::pair().unwrap();
        let mut server = UnixIo::adopt(server).unwrap();
        assert_eq!(server.send_all(&[], 0).await, IoResult::Ok);
        assert_eq!(server.receive_some(&mut [], 0).await, Ok(0));
        assert_eq!(
            server.receive_some(&mut [0; 1], 0).await,
            Err(IoResult::Error)
        );
        assert_eq!(
            server.send_all(b"x", clock_now_ms()).await,
            IoResult::Timeout
        );
        drop(client);
        assert_eq!(
            server
                .receive_some(&mut [0; 1], clock_now_ms() + 2000)
                .await,
            Err(IoResult::PeerClosed)
        );
    }
}
