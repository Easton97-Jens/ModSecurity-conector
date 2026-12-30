// SPDX-License-Identifier: Apache-2.0
//! Consuming owner futures; cancellation drops the partial frame and live lease.

use super::*;
use crate::runtime::async_io::AsyncFrameStream;

impl<'s, 'r, O: RuntimeOps, S: AsyncFrameStream> Connection<'s, 'r, O, S> {
    /// Adopt an asynchronous transport reporting its actual kernel peer. The
    /// identity, limits and native operation rules match the synchronous API.
    /// The future must stay on the Runtime/registry owner.
    ///
    /// # Errors
    /// Invalid limits/clock or missing/mismatched peer UID/GID.
    pub fn new_async(
        registry: &'s CompanionRegistry<'r, O>,
        stream: S,
        config: Config,
    ) -> Result<Self, Error> {
        Self::with_peer(registry, stream, config, AsyncFrameStream::peer_identity)
    }

    /// Process one asynchronous frame/RESULT exchange on the native owner.
    /// This consumes the whole connection across awaits. On success, schedule
    /// the returned connection for the next frame. Dropping/cancelling the
    /// future drops the connection, wiped frame/result buffers and its native
    /// lease; partially consumed input can never be reused by its caller.
    /// Only actual complete writes constitute successful RESULT transfers.
    ///
    /// # Errors
    /// The same framing, I/O, deadline, lifecycle and backend errors as
    /// serve_next. Every error consumes and closes the connection.
    pub async fn serve_next_async(mut self) -> Result<Self, Error> {
        let (opcode, payload) = match self.receive_frame_async().await {
            Ok(frame) => frame,
            Err(failure) => {
                self.close_with(error_class(failure.code));
                return Err(failure);
            }
        };
        let reply = match self.prepare_result(opcode, &payload) {
            Ok(reply) => reply,
            Err(failure) => {
                self.close_with(error_class(failure.code));
                return Err(failure);
            }
        };
        if let Err(failure) = self.send_result_async(&reply.payload).await {
            self.close_with(error_class(failure.code));
            return Err(failure);
        }
        reply.operation?;
        Ok(self)
    }

    async fn receive_frame_async(&mut self) -> Result<(u8, Zeroizing<Vec<u8>>), Error> {
        let end = deadline(self.config.io_timeout_ms)?;
        let stream = self
            .stream
            .as_mut()
            .ok_or_else(|| error(ErrorCode::Io, "MRC1 connection is closed"))?;
        let mut header = [0; FRAME_HEADER_SIZE];
        io_result(stream.receive_exact(&mut header, end).await)?;
        let (opcode, size) = frame_payload(&header)?;
        let mut payload = Zeroizing::new(vec![0; size]);
        io_result(stream.receive_exact(&mut payload, end).await)?;
        Ok((opcode, payload))
    }

    async fn send_result_async(&mut self, payload: &[u8]) -> Result<(), Error> {
        let end = deadline(self.config.io_timeout_ms)?;
        let stream = self
            .stream
            .as_mut()
            .ok_or_else(|| error(ErrorCode::Io, "MRC1 connection is closed"))?;
        let header = result_header(payload.len());
        io_result(stream.send_all(&header, end).await)?;
        io_result(stream.send_all(payload, end).await)
    }
}
