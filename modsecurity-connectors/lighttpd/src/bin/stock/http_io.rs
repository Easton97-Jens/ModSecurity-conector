// SPDX-License-Identifier: Apache-2.0
//! Bounded socket I/O with absolute deadlines and observed endpoint failures.

use super::wire::{self, ChunkDecoder, Framing, Limits, IO_CHUNK};
use std::{future::Future, io, net::SocketAddr, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::{sleep_until, timeout_at, Instant},
};
use zeroize::{Zeroize, Zeroizing};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Failure {
    Client,
    Upstream,
    Protocol,
    Timeout,
    Resource,
    Connector,
}

pub(super) fn check_deadline(deadline: Instant) -> Result<(), Failure> {
    if Instant::now() >= deadline {
        Err(Failure::Timeout)
    } else {
        Ok(())
    }
}

/// A successful owned shutdown is evidence of this host action, not TCP RST.
pub(super) fn stop(socket: &TcpStream) -> bool {
    rustix::net::shutdown(socket, rustix::net::Shutdown::Both).is_ok()
}

async fn wait<T>(
    operation: impl Future<Output = io::Result<T>>,
    deadline: Instant,
    monitor: Option<&TcpStream>,
    origin: Failure,
) -> Result<T, Failure> {
    check_deadline(deadline)?;
    let classify = |error: io::Error| {
        if error.kind() == io::ErrorKind::TimedOut {
            Failure::Timeout
        } else {
            origin
        }
    };
    let Some(client) = monitor else {
        return timeout_at(deadline, operation)
            .await
            .map_err(|_| Failure::Timeout)?
            .map_err(classify);
    };
    tokio::pin!(operation);
    loop {
        check_deadline(deadline)?;
        match client.take_error() {
            Ok(Some(_)) => return Err(Failure::Client),
            Err(_) => return Err(Failure::Connector),
            Ok(None) => {}
        }
        // SO_ERROR observes a reset. Read EOF/RDHUP alone can be a valid
        // request half-close; neither is an invented client disconnect.
        let next_check = (Instant::now() + Duration::from_millis(50)).min(deadline);
        tokio::select! {
            result = &mut operation => return result.map_err(classify),
            _ = sleep_until(next_check) => {},
        }
    }
}

pub(super) async fn connect(
    address: SocketAddr,
    client: &TcpStream,
    deadline: Instant,
) -> Result<TcpStream, Failure> {
    wait(
        TcpStream::connect(address),
        deadline,
        Some(client),
        Failure::Upstream,
    )
    .await
}

pub(super) async fn read(
    socket: &mut TcpStream,
    data: &mut [u8],
    deadline: Instant,
    monitor: Option<&TcpStream>,
    origin: Failure,
) -> Result<usize, Failure> {
    check_deadline(deadline)?;
    let operation = async {
        loop {
            match socket.read(data).await {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {
                    if Instant::now() >= deadline {
                        return Err(io::Error::from(io::ErrorKind::TimedOut));
                    }
                }
                result => return result,
            }
        }
    };
    let count = wait(operation, deadline, monitor, origin).await?;
    check_deadline(deadline)?;
    Ok(count)
}

/// Preserve every successful partial write in `written`, including when the
/// next write times out/fails. The caller applies actual Runtime commitment.
pub(super) async fn write(
    socket: &mut TcpStream,
    data: &[u8],
    deadline: Instant,
    monitor: Option<&TcpStream>,
    origin: Failure,
    written: &mut usize,
) -> Result<(), Failure> {
    *written = 0;
    while *written < data.len() {
        check_deadline(deadline)?;
        let operation = async {
            loop {
                match socket.write(&data[*written..]).await {
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => {
                        if Instant::now() >= deadline {
                            return Err(io::Error::from(io::ErrorKind::TimedOut));
                        }
                    }
                    result => return result,
                }
            }
        };
        let count = wait(operation, deadline, monitor, origin).await?;
        if count == 0 {
            return Err(origin);
        }
        *written = written.checked_add(count).ok_or(Failure::Connector)?;
        check_deadline(deadline)?;
    }
    Ok(())
}

pub(super) struct Reader {
    pending: Zeroizing<Vec<u8>>,
    offset: usize,
}

impl Reader {
    pub(super) fn new() -> Self {
        Self {
            pending: Zeroizing::new(Vec::new()),
            offset: 0,
        }
    }

    pub(super) async fn head(
        &mut self,
        socket: &mut TcpStream,
        limits: Limits,
        deadline: Instant,
        monitor: Option<&TcpStream>,
        origin: Failure,
    ) -> Result<Zeroizing<Vec<u8>>, Failure> {
        limits.validate().map_err(|_| Failure::Connector)?;
        let mut bytes = Zeroizing::new(Vec::with_capacity(limits.total + IO_CHUNK));
        bytes.extend_from_slice(&self.pending[self.offset..]);
        self.pending.zeroize();
        self.pending.clear();
        self.offset = 0;
        let mut block = Zeroizing::new([0; IO_CHUNK]);
        loop {
            check_deadline(deadline)?;
            if let Some(end) =
                wire::head_end(&bytes, limits.total).map_err(|_| Failure::Protocol)?
            {
                self.pending.extend_from_slice(&bytes[end..]);
                bytes[end..].zeroize();
                bytes.truncate(end);
                return Ok(bytes);
            }
            if bytes.len() >= limits.total {
                return Err(Failure::Protocol);
            }
            let count = read(socket, &mut block[..], deadline, monitor, origin).await?;
            if count == 0 {
                return Err(origin);
            }
            bytes.extend_from_slice(&block[..count]);
            block.zeroize();
        }
    }

    async fn raw(
        &mut self,
        socket: &mut TcpStream,
        data: &mut [u8],
        deadline: Instant,
        monitor: Option<&TcpStream>,
        origin: Failure,
    ) -> Result<usize, Failure> {
        check_deadline(deadline)?;
        if self.offset < self.pending.len() {
            let count = data.len().min(self.pending.len() - self.offset);
            data[..count].copy_from_slice(&self.pending[self.offset..self.offset + count]);
            self.pending[self.offset..self.offset + count].zeroize();
            self.offset += count;
            if self.offset == self.pending.len() {
                self.pending.zeroize();
                self.pending.clear();
                self.offset = 0;
            }
            return Ok(count);
        }
        read(socket, data, deadline, monitor, origin).await
    }
}

pub(super) struct Body {
    framing: Framing,
    remaining: usize,
    decoder: ChunkDecoder,
    finished: bool,
}

impl Body {
    pub(super) fn new(framing: Framing) -> Self {
        Self {
            framing,
            remaining: if let Framing::Length(size) = framing {
                size
            } else {
                0
            },
            decoder: ChunkDecoder::new(),
            finished: false,
        }
    }

    pub(super) async fn next(
        &mut self,
        reader: &mut Reader,
        socket: &mut TcpStream,
        data: &mut [u8; IO_CHUNK],
        deadline: Instant,
        monitor: Option<&TcpStream>,
        origin: Failure,
    ) -> Result<usize, Failure> {
        if self.finished {
            return Ok(0);
        }
        loop {
            check_deadline(deadline)?;
            let wanted = match self.framing {
                Framing::None => 0,
                Framing::Length(_) => self.remaining.min(data.len()),
                _ => data.len(),
            };
            if wanted == 0 {
                self.finished = true;
                return Ok(0);
            }
            let count = reader
                .raw(socket, &mut data[..wanted], deadline, monitor, origin)
                .await?;
            if count == 0 {
                if self.framing == Framing::Close {
                    self.finished = true;
                    return Ok(0);
                }
                return Err(origin);
            }
            match self.framing {
                Framing::Length(_) => {
                    self.remaining -= count;
                    return Ok(count);
                }
                Framing::Chunked => {
                    let decoded = self
                        .decoder
                        .decode(&mut data[..count])
                        .map_err(|_| Failure::Protocol)?;
                    self.finished = self.decoder.done();
                    if decoded > 0 || self.finished {
                        return Ok(decoded);
                    }
                }
                Framing::Close => return Ok(count),
                Framing::None => return Err(Failure::Connector),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Write, net::Shutdown, thread};
    use tokio::net::TcpListener;

    async fn pair() -> (TcpStream, std::net::TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let peer = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (socket, _) = listener.accept().await.unwrap();
        (socket, peer)
    }
    fn deadline() -> Instant {
        Instant::now() + Duration::from_secs(2)
    }

    #[tokio::test]
    async fn header_reader_preserves_binary_prefix_for_exact_length_body() {
        let (mut socket, mut peer) = pair().await;
        peer.write_all(b"POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 3\r\n\r\na\0bignored")
            .unwrap();
        let mut reader = Reader::new();
        let limits = Limits {
            count: 32,
            total: 4096,
        };
        let head = reader
            .head(&mut socket, limits, deadline(), None, Failure::Client)
            .await
            .unwrap();
        let mapped = wire::request(&head, limits).unwrap();
        let mut body = Body::new(mapped.framing);
        let mut bytes = [0; IO_CHUNK];
        assert_eq!(
            body.next(
                &mut reader,
                &mut socket,
                &mut bytes,
                deadline(),
                None,
                Failure::Client
            )
            .await,
            Ok(3)
        );
        assert_eq!(&bytes[..3], b"a\0b");
        assert_eq!(
            body.next(
                &mut reader,
                &mut socket,
                &mut bytes,
                deadline(),
                None,
                Failure::Client
            )
            .await,
            Ok(0)
        );
    }

    #[tokio::test]
    async fn interim_heads_and_chunked_payload_share_one_bounded_reader() {
        let (mut socket, mut peer) = pair().await;
        peer.write_all(b"HTTP/1.1 103 Early Hints\r\nLink: </a>\r\n\r\nHTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\na\0b\r\n0\r\n\r\n").unwrap();
        let mut reader = Reader::new();
        let limits = Limits {
            count: 32,
            total: 4096,
        };
        let first = reader
            .head(&mut socket, limits, deadline(), None, Failure::Upstream)
            .await
            .unwrap();
        assert_eq!(wire::response(&first, limits, false).unwrap().status, 103);
        let second = reader
            .head(&mut socket, limits, deadline(), None, Failure::Upstream)
            .await
            .unwrap();
        let mut body = Body::new(wire::response(&second, limits, false).unwrap().framing);
        let mut bytes = [0; IO_CHUNK];
        assert_eq!(
            body.next(
                &mut reader,
                &mut socket,
                &mut bytes,
                deadline(),
                None,
                Failure::Upstream
            )
            .await,
            Ok(3)
        );
        assert_eq!(&bytes[..3], b"a\0b");
        assert_eq!(
            body.next(
                &mut reader,
                &mut socket,
                &mut bytes,
                deadline(),
                None,
                Failure::Upstream
            )
            .await,
            Ok(0)
        );
    }

    #[tokio::test]
    async fn request_half_close_is_not_a_cancellation_during_upstream_wait() {
        let (front, peer) = pair().await;
        peer.shutdown(Shutdown::Write).unwrap();
        let (mut upstream, mut origin) = pair().await;
        let sender = thread::spawn(move || {
            thread::sleep(Duration::from_millis(80));
            origin.write_all(b"ok").unwrap();
        });
        let mut data = [0; 2];
        assert_eq!(
            read(
                &mut upstream,
                &mut data,
                deadline(),
                Some(&front),
                Failure::Upstream
            )
            .await,
            Ok(2)
        );
        assert_eq!(&data, b"ok");
        sender.join().unwrap();
    }

    #[tokio::test]
    async fn actual_reset_and_absolute_deadline_remain_distinct() {
        let (front, peer) = pair().await;
        rustix::net::sockopt::set_socket_linger(&peer, Some(Duration::ZERO)).unwrap();
        drop(peer);
        let (mut upstream, _origin) = pair().await;
        let mut byte = [0];
        assert_eq!(
            read(
                &mut upstream,
                &mut byte,
                deadline(),
                Some(&front),
                Failure::Upstream
            )
            .await,
            Err(Failure::Client)
        );
        let (mut socket, _peer) = pair().await;
        assert_eq!(
            read(
                &mut socket,
                &mut byte,
                Instant::now() + Duration::from_millis(80),
                None,
                Failure::Client
            )
            .await,
            Err(Failure::Timeout)
        );
        assert!(stop(&socket));
    }
}
