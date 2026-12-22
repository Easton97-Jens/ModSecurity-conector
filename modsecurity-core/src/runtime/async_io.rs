// SPDX-License-Identifier: Apache-2.0
//! Executor-neutral, absolute-deadline I/O for native-owner futures.

use super::super::transaction_contract::clock_now_ms;
pub use super::socket_io::IoResult;
use std::future::Future;

/// Asynchronous transport data only. Implementations must yield while waiting
/// for I/O, enforce the unchanged absolute CLOCK_MONOTONIC deadline on every
/// transfer and never log data. No Send bound is imposed on the returned future:
/// a future containing a native transaction must stay on that native owner.
/// Empty transfers succeed without waiting, as in the synchronous socket API.
pub trait AsyncStream {
    /// Send the complete buffer before deadline_ms; partial/queued output is
    /// not success. Nonempty transfers with a zero/unavailable clock fail.
    fn send_all<'a>(
        &'a mut self,
        data: &'a [u8],
        deadline_ms: u64,
    ) -> impl Future<Output = IoResult> + 'a;

    /// Read a nonempty prefix before the same absolute deadline. An empty
    /// output returns zero; EOF on nonempty input returns PeerClosed. Never
    /// report more than output.len(). Implementations must be cancellation-safe
    /// when their enclosing owner operation drops the whole connection.
    fn receive_some<'a>(
        &'a mut self,
        output: &'a mut [u8],
        deadline_ms: u64,
    ) -> impl Future<Output = Result<usize, IoResult>> + 'a;

    /// Fill a bounded buffer without refreshing its deadline between fragments.
    /// A broken adapter reporting zero/excess bytes or Err(Ok) cannot cause a
    /// spin, length overflow or successful short frame.
    fn receive_exact<'a>(
        &'a mut self,
        output: &'a mut [u8],
        deadline_ms: u64,
    ) -> impl Future<Output = IoResult> + 'a {
        async move {
            let mut offset = 0;
            while offset < output.len() {
                let now = clock_now_ms();
                if now == 0 || deadline_ms == 0 {
                    return IoResult::Error;
                }
                if now >= deadline_ms {
                    return IoResult::Timeout;
                }
                match self.receive_some(&mut output[offset..], deadline_ms).await {
                    Ok(0) => return IoResult::PeerClosed,
                    Ok(size) if size <= output.len() - offset => offset += size,
                    Ok(_) | Err(IoResult::Ok) => return IoResult::Error,
                    Err(failure) => return failure,
                }
            }
            IoResult::Ok
        }
    }
}

/// A private frame transport must report its actual kernel peer credentials.
/// The adapter owns credential lookup and absolute I/O deadlines, as in the
/// synchronous FrameStream contract. HTTP fields never provide this identity.
pub trait AsyncFrameStream: AsyncStream {
    /// Kernel-reported UID/GID, or None when verification is unavailable.
    fn peer_identity(&self) -> Option<(u32, u32)>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        collections::VecDeque,
        task::{Context, Poll, Waker},
    };

    enum Transfer {
        Bytes(&'static [u8]),
        Report(usize),
        Failure(IoResult),
    }
    struct Stream {
        transfers: VecDeque<Transfer>,
        deadlines: Vec<u64>,
    }
    impl AsyncStream for Stream {
        async fn send_all(&mut self, _: &[u8], _: u64) -> IoResult {
            panic!("read-only fixture");
        }
        async fn receive_some(&mut self, output: &mut [u8], end: u64) -> Result<usize, IoResult> {
            self.deadlines.push(end);
            match self.transfers.pop_front().expect("bounded fixture input") {
                Transfer::Bytes(bytes) => {
                    output[..bytes.len()].copy_from_slice(bytes);
                    Ok(bytes.len())
                }
                Transfer::Report(size) => Ok(size),
                Transfer::Failure(failure) => Err(failure),
            }
        }
    }
    fn complete<T>(future: impl Future<Output = T>) -> T {
        let mut future = std::pin::pin!(future);
        match future
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        {
            Poll::Ready(value) => value,
            Poll::Pending => panic!("fixture must complete without waiting"),
        }
    }

    #[test]
    fn fragmented_exact_input_preserves_one_deadline_and_exact_bytes() {
        let mut stream = Stream {
            transfers: [Transfer::Bytes(b"ab"), Transfer::Bytes(b"cd")].into(),
            deadlines: Vec::new(),
        };
        let end = clock_now_ms() + 30_000;
        let mut output = [0; 4];
        assert_eq!(
            complete(stream.receive_exact(&mut output, end)),
            IoResult::Ok
        );
        assert_eq!(output, *b"abcd");
        assert_eq!(stream.deadlines, [end, end]);
    }

    #[test]
    fn incomplete_or_invalid_adapter_results_never_become_a_successful_frame() {
        for (transfer, expected) in [
            (Transfer::Report(0), IoResult::PeerClosed),
            (Transfer::Report(5), IoResult::Error),
            (Transfer::Failure(IoResult::Ok), IoResult::Error),
            (Transfer::Failure(IoResult::Timeout), IoResult::Timeout),
            (
                Transfer::Failure(IoResult::PeerClosed),
                IoResult::PeerClosed,
            ),
        ] {
            let mut stream = Stream {
                transfers: [transfer].into(),
                deadlines: Vec::new(),
            };
            assert_eq!(
                complete(stream.receive_exact(&mut [0; 4], clock_now_ms() + 30_000)),
                expected
            );
            assert_eq!(stream.deadlines.len(), 1);
        }
    }

    #[test]
    fn empty_input_needs_no_io_and_invalid_or_elapsed_deadlines_never_read() {
        let mut stream = Stream {
            transfers: VecDeque::new(),
            deadlines: Vec::new(),
        };
        assert_eq!(complete(stream.receive_exact(&mut [], 0)), IoResult::Ok);
        assert_eq!(
            complete(stream.receive_exact(&mut [0; 1], 0)),
            IoResult::Error
        );
        assert_eq!(
            complete(stream.receive_exact(&mut [0; 1], clock_now_ms())),
            IoResult::Timeout
        );
        assert!(stream.deadlines.is_empty());
    }
}
