// SPDX-License-Identifier: Apache-2.0
//! Shared safe nonblocking socket I/O for MRC1 and HTTP authorization.

use crate::os::{self, Interest, PollEvents};
use std::io::{self, ErrorKind, Read};
use std::os::fd::AsFd;

/// Outcome of an absolute-deadline transfer. Re-exported by the MRC1 client
/// to preserve its public FrameStream contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IoResult {
    /// All requested bytes moved.
    Ok,
    /// The absolute deadline elapsed.
    Timeout,
    /// The peer closed its side.
    PeerClosed,
    /// Invalid clock/deadline/descriptor or another I/O failure.
    Error,
}

fn wait_with(
    deadline_ms: u64,
    mut now: impl FnMut() -> u64,
    mut poll: impl FnMut(i32) -> io::Result<Option<PollEvents>>,
) -> IoResult {
    loop {
        let current = now();
        if current == 0 || deadline_ms == 0 {
            return IoResult::Error;
        }
        if current >= deadline_ms {
            return IoResult::Timeout;
        }
        let timeout = i32::try_from(deadline_ms - current).unwrap_or(i32::MAX);
        let events = match poll(timeout) {
            Ok(Some(events)) => events,
            Ok(None) => return IoResult::Timeout,
            // An interruption consumes the original deadline, never a new one.
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(_) => return IoResult::Error,
        };
        return if events.error || events.invalid {
            IoResult::Error
        } else if events.requested {
            IoResult::Ok
        } else if events.hangup {
            IoResult::PeerClosed
        } else {
            IoResult::Error
        };
    }
}

pub(crate) fn wait(stream: &impl AsFd, interest: Interest, deadline_ms: u64) -> IoResult {
    wait_with(
        deadline_ms,
        super::super::transaction_contract::clock_now_ms,
        |timeout| os::poll(stream.as_fd(), interest, timeout),
    )
}

/// The caller must put its socket into nonblocking mode before calling.
pub(crate) fn send_all(stream: &impl AsFd, data: &[u8], deadline_ms: u64) -> IoResult {
    let mut offset = 0;
    while offset < data.len() {
        let ready = wait(stream, Interest::Write, deadline_ms);
        if ready != IoResult::Ok {
            return ready;
        }
        match os::send_no_signal(stream.as_fd(), &data[offset..]) {
            Ok(0) => return IoResult::PeerClosed,
            Ok(size) => offset += size,
            Err(error)
                if matches!(error.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock) => {}
            Err(_) => return IoResult::Error,
        }
    }
    IoResult::Ok
}

/// Read a nonempty prefix. The caller must use a nonblocking socket.
pub(crate) fn receive_some(
    stream: &mut (impl AsFd + Read),
    output: &mut [u8],
    deadline_ms: u64,
) -> Result<usize, IoResult> {
    if output.is_empty() {
        return Ok(0);
    }
    loop {
        let ready = wait(stream, Interest::Read, deadline_ms);
        if ready != IoResult::Ok {
            return Err(ready);
        }
        match stream.read(output) {
            Ok(0) => return Err(IoResult::PeerClosed),
            Ok(size) => return Ok(size),
            Err(error)
                if matches!(error.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock) => {}
            Err(_) => return Err(IoResult::Error),
        }
    }
}

pub(crate) fn receive_exact(
    stream: &mut (impl AsFd + Read),
    output: &mut [u8],
    deadline_ms: u64,
) -> IoResult {
    let mut offset = 0;
    while offset < output.len() {
        match receive_some(stream, &mut output[offset..], deadline_ms) {
            Ok(size) => offset += size,
            Err(result) => return result,
        }
    }
    IoResult::Ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_waits_consume_the_original_deadline() {
        let mut clock = [10, 30, 75, 100].into_iter();
        let mut timeouts = Vec::new();
        assert_eq!(
            wait_with(
                100,
                || clock.next().unwrap(),
                |timeout| {
                    timeouts.push(timeout);
                    Err(io::Error::from(ErrorKind::Interrupted))
                }
            ),
            IoResult::Timeout
        );
        assert_eq!(timeouts, [90, 70, 25]);
        assert_eq!(
            wait_with(0, || 10, |_| panic!("must not poll")),
            IoResult::Error
        );
        assert_eq!(
            wait_with(100, || 0, |_| panic!("must not poll")),
            IoResult::Error
        );
    }

    #[test]
    fn poll_flags_and_failures_preserve_terminal_and_ready_classification() {
        for (requested, error, invalid, hangup, expected) in [
            (true, false, false, false, IoResult::Ok),
            (true, false, false, true, IoResult::Ok),
            (true, true, false, false, IoResult::Error),
            (true, false, true, false, IoResult::Error),
            (false, false, false, true, IoResult::PeerClosed),
            (false, false, false, false, IoResult::Error),
        ] {
            assert_eq!(
                wait_with(
                    100,
                    || 10,
                    |_| Ok(Some(PollEvents {
                        requested,
                        error,
                        invalid,
                        hangup
                    }))
                ),
                expected
            );
        }
        assert_eq!(wait_with(100, || 10, |_| Ok(None)), IoResult::Timeout);
        let mut elapsed = 0;
        assert_eq!(
            wait_with(
                100,
                || {
                    elapsed += 10;
                    elapsed
                },
                |_| Err(io::Error::from(ErrorKind::BrokenPipe))
            ),
            IoResult::Error
        );
        assert_eq!(
            wait_with(
                u64::MAX,
                || 1,
                |timeout| {
                    assert_eq!(timeout, i32::MAX);
                    Ok(None)
                }
            ),
            IoResult::Timeout
        );
    }
}
