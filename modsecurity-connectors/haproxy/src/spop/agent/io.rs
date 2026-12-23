// SPDX-License-Identifier: Apache-2.0
//! Executor registration only; Core retains all MRC1 framing and native state.

use super::{error, Error, ErrorCode};
use modsecurity_core::{
    runtime::async_io::{AsyncFrameStream, AsyncStream, IoResult},
    transaction_contract::clock_now_ms,
};
use std::{io::ErrorKind, os::unix::net::UnixStream as StdUnixStream, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixStream,
    time::{timeout_at, Instant},
};

pub(super) struct UnixIo {
    stream: UnixStream,
    peer: (u32, u32),
}
impl UnixIo {
    pub(super) fn adopt(stream: StdUnixStream) -> Result<Self, Error> {
        stream
            .set_nonblocking(true)
            .map_err(|_| error(ErrorCode::Io, "MRC1 nonblocking setup failed"))?;
        let stream = UnixStream::from_std(stream)
            .map_err(|_| error(ErrorCode::Io, "MRC1 executor registration failed"))?;
        let peer = stream
            .peer_cred()
            .map_err(|_| error(ErrorCode::Io, "MRC1 kernel peer lookup failed"))?;
        Ok(Self {
            peer: (peer.uid(), peer.gid()),
            stream,
        })
    }
}
fn end(deadline: u64) -> Result<Instant, IoResult> {
    let now = clock_now_ms();
    if now == 0 || deadline == 0 {
        return Err(IoResult::Error);
    }
    let left = deadline
        .checked_sub(now)
        .filter(|left| *left != 0)
        .ok_or(IoResult::Timeout)?;
    Instant::now()
        .checked_add(Duration::from_millis(left))
        .ok_or(IoResult::Error)
}
fn failure(kind: ErrorKind) -> IoResult {
    match kind {
        ErrorKind::BrokenPipe
        | ErrorKind::ConnectionReset
        | ErrorKind::UnexpectedEof
        | ErrorKind::WriteZero => IoResult::PeerClosed,
        _ => IoResult::Error,
    }
}
impl AsyncStream for UnixIo {
    async fn receive_some(
        &mut self,
        output: &mut [u8],
        deadline_ms: u64,
    ) -> Result<usize, IoResult> {
        if output.is_empty() {
            return Ok(0);
        }
        let deadline = end(deadline_ms)?;
        loop {
            match timeout_at(deadline, self.stream.read(output)).await {
                Err(_) => return Err(IoResult::Timeout),
                Ok(Err(err)) if err.kind() == ErrorKind::Interrupted => {}
                Ok(Err(err)) => return Err(failure(err.kind())),
                Ok(Ok(0)) => return Err(IoResult::PeerClosed),
                Ok(Ok(count)) => {
                    end(deadline_ms)?;
                    return Ok(count);
                }
            }
        }
    }
    async fn send_all(&mut self, data: &[u8], deadline_ms: u64) -> IoResult {
        if data.is_empty() {
            return IoResult::Ok;
        }
        let deadline = match end(deadline_ms) {
            Ok(end) => end,
            Err(err) => return err,
        };
        let mut offset = 0;
        while offset < data.len() {
            match timeout_at(deadline, self.stream.write(&data[offset..])).await {
                Err(_) => return IoResult::Timeout,
                Ok(Err(err)) if err.kind() == ErrorKind::Interrupted => {}
                Ok(Err(err)) => return failure(err.kind()),
                Ok(Ok(0)) => return IoResult::PeerClosed,
                Ok(Ok(count)) => offset += count,
            }
            if let Err(err) = end(deadline_ms) {
                return err;
            }
        }
        IoResult::Ok
    }
}
impl AsyncFrameStream for UnixIo {
    fn peer_identity(&self) -> Option<(u32, u32)> {
        Some(self.peer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modsecurity_core::runtime::{
        connector_runtime::CompanionRegistry,
        response_companion_transport::{Config, Connection},
    };
    #[tokio::test(flavor = "current_thread")]
    async fn actual_kernel_peer_is_required_and_partial_bytes_keep_one_absolute_deadline() {
        let peer = (
            modsecurity_core::os::effective_uid(),
            modsecurity_core::os::effective_gid(),
        );
        let registry = CompanionRegistry::<super::super::NativeOps>::new();
        let (server, client) = StdUnixStream::pair().unwrap();
        let server = UnixIo::adopt(server).unwrap();
        assert_eq!(server.peer_identity(), Some(peer));
        let config = Config {
            expected_peer: (peer.0, peer.1.wrapping_add(1)),
            io_timeout_ms: 1000,
            max_header_count: 128,
            max_header_bytes: 65536,
        };
        assert_eq!(
            Connection::new_async(&registry, server, config)
                .err()
                .unwrap()
                .code,
            ErrorCode::Protocol
        );
        drop(client);
        let (server, client) = StdUnixStream::pair().unwrap();
        let mut server = UnixIo::adopt(server).unwrap();
        let mut client = UnixIo::adopt(client).unwrap();
        let deadline = clock_now_ms() + 30;
        assert_eq!(client.send_all(b"a", deadline).await, IoResult::Ok);
        let mut input = [0; 2];
        assert_eq!(
            server.receive_exact(&mut input, deadline).await,
            IoResult::Timeout
        );
        assert_eq!(input[0], b'a');
        drop(client);
        assert_eq!(
            server.receive_some(&mut input, clock_now_ms() + 1000).await,
            Err(IoResult::PeerClosed)
        );
    }
}
