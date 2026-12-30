// SPDX-License-Identifier: Apache-2.0
//! Controlled future cancellation over actual Runtime registry leases.

use super::*;
use crate::runtime::{
    async_io::{AsyncFrameStream, AsyncStream, IoResult},
    response_companion_client::FrameStream,
    response_companion_protocol::{
        self as wire, FRAME_HEADER_SIZE, OPCODE_CANCEL, OPCODE_CLAIM, OPCODE_COMMIT,
        OPCODE_RELEASE, OPCODE_RESPONSE_BODY, OPCODE_RESPONSE_EOS, OPCODE_RESPONSE_HEADERS,
    },
    response_companion_transport::{Config, Connection},
};
use std::{
    cell::Cell,
    future::Future,
    pin::Pin,
    task::{Context, Poll, Waker},
};

/// In-memory frame fixtures deliberately pause only where the test polls once
/// then drops the consuming future. They qualify ownership, not socket timing.
struct Peer {
    input: Zeroizing<Vec<u8>>,
    offset: usize,
    output: Rc<RefCell<Vec<u8>>>,
    read_until: usize,
    pause_write: Rc<Cell<bool>>,
    write_failure: Option<IoResult>,
    peer: Option<(u32, u32)>,
}
impl Peer {
    fn new(input: Zeroizing<Vec<u8>>) -> Self {
        Self {
            input,
            offset: 0,
            output: Rc::default(),
            read_until: usize::MAX,
            pause_write: Rc::default(),
            write_failure: None,
            peer: Some((10, 20)),
        }
    }
    fn receive(&mut self, output: &mut [u8]) -> Result<usize, IoResult> {
        let size = output.len().min(self.input.len() - self.offset).min(3);
        if size == 0 {
            return Err(IoResult::PeerClosed);
        }
        output[..size].copy_from_slice(&self.input[self.offset..self.offset + size]);
        self.offset += size;
        Ok(size)
    }
    fn send(&mut self, data: &[u8]) -> IoResult {
        if let Some(failure) = self.write_failure {
            return failure;
        }
        self.output.borrow_mut().extend_from_slice(data);
        IoResult::Ok
    }
}
impl AsyncStream for Peer {
    async fn receive_some(&mut self, output: &mut [u8], _: u64) -> Result<usize, IoResult> {
        if self.offset >= self.read_until {
            std::future::pending::<()>().await;
        }
        self.receive(output)
    }
    async fn send_all(&mut self, data: &[u8], _: u64) -> IoResult {
        if self.pause_write.get() {
            self.output.borrow_mut().extend_from_slice(&data[..1]);
            std::future::pending::<()>().await;
        }
        self.send(data)
    }
}
impl AsyncFrameStream for Peer {
    fn peer_identity(&self) -> Option<(u32, u32)> {
        self.peer
    }
}
impl FrameStream for Peer {
    fn receive_exact(&mut self, output: &mut [u8], _: u64) -> IoResult {
        let mut offset = 0;
        while offset < output.len() {
            match self.receive(&mut output[offset..]) {
                Ok(size) => offset += size,
                Err(failure) => return failure,
            }
        }
        IoResult::Ok
    }
    fn send_all(&mut self, data: &[u8], _: u64) -> IoResult {
        self.send(data)
    }
    fn peer_identity(&self) -> Option<(u32, u32)> {
        self.peer
    }
}
fn config() -> Config {
    Config {
        expected_peer: (10, 20),
        io_timeout_ms: 30_000,
        max_header_count: 256,
        max_header_bytes: 65_536,
    }
}
fn frame(output: &mut Vec<u8>, opcode: u8, payload: &[u8]) {
    output.extend_from_slice(wire::MAGIC);
    output.extend_from_slice(&[wire::PROTOCOL_VERSION, opcode, 0, 0]);
    output.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    output.extend_from_slice(payload);
}
fn poll_once<F: Future>(future: Pin<&mut F>) -> Poll<F::Output> {
    future.poll(&mut Context::from_waker(Waker::noop()))
}
fn complete<T>(future: impl Future<Output = T>) -> T {
    match poll_once(std::pin::pin!(future)) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("unpaused fixture must complete"),
    }
}

#[test]
fn asynchronous_reuse_matches_sync_result_bytes_and_original_p3_p4_callbacks() {
    let scratch = Scratch::new();
    let runtime = companion_runtime(&scratch);
    let registry = CompanionRegistry::new();
    let mut previous = None;
    for asynchronous in [false, true] {
        let mut input = Zeroizing::new(Vec::new());
        for _ in 0..2 {
            let handle = registry.handoff(pending(&runtime), 30_000).unwrap();
            frame(&mut input, OPCODE_CLAIM, handle.as_str().as_bytes());
            // status200, HTTP/1.1, zero headers; ordinary P3/P4 allow.
            let mut headers = Vec::new();
            headers.extend_from_slice(&200u16.to_be_bytes());
            headers.extend_from_slice(&8u16.to_be_bytes());
            headers.extend_from_slice(b"HTTP/1.1");
            headers.extend_from_slice(&0u16.to_be_bytes());
            frame(&mut input, OPCODE_RESPONSE_HEADERS, &headers);
            frame(&mut input, OPCODE_COMMIT, &[1, 0]);
            frame(&mut input, OPCODE_RESPONSE_BODY, b"one");
            frame(&mut input, OPCODE_RESPONSE_BODY, b"two");
            frame(&mut input, OPCODE_RESPONSE_EOS, &[]);
            frame(&mut input, OPCODE_RELEASE, &[]);
        }
        let peer = Peer::new(input);
        let output = Rc::clone(&peer.output);
        if asynchronous {
            let mut connection = Connection::new_async(&registry, peer, config()).unwrap();
            for _ in 0..14 {
                connection = complete(connection.serve_next_async()).unwrap();
            }
            drop(connection);
            assert_eq!(output.borrow().as_slice(), previous.as_ref().unwrap());
        } else {
            let mut connection = Connection::new(&registry, peer, config()).unwrap();
            for _ in 0..14 {
                connection.serve_next().unwrap();
            }
            previous = Some(output.borrow().clone());
        }
        assert_eq!(registry.stats().unwrap().occupied, 0);
    }
    let calls = ops(&runtime).calls.borrow();
    assert_eq!(
        calls
            .iter()
            .filter(|call| *call == "append response")
            .count(),
        8
    );
    assert_eq!(
        calls
            .iter()
            .filter(|call| *call == "finish response")
            .count(),
        4
    );
    assert_eq!(calls.iter().filter(|call| *call == "free").count(), 4);
}

#[test]
fn cancelling_partial_claim_never_claims_or_revokes_the_unrelated_pending_handle() {
    let scratch = Scratch::new();
    let runtime = companion_runtime(&scratch);
    let registry = CompanionRegistry::new();
    let handle = registry.handoff(pending(&runtime), 30_000).unwrap();
    let mut input = Zeroizing::new(Vec::new());
    frame(&mut input, OPCODE_CLAIM, handle.as_str().as_bytes());
    let mut peer = Peer::new(input);
    peer.read_until = FRAME_HEADER_SIZE + 3;
    let output = Rc::clone(&peer.output);
    let connection = Connection::new_async(&registry, peer, config()).unwrap();
    let mut operation = Box::pin(connection.serve_next_async());
    assert!(poll_once(operation.as_mut()).is_pending());
    assert_eq!(registry.stats().unwrap().pending, 1);
    drop(operation);
    assert!(output.borrow().is_empty());
    assert_eq!(registry.stats().unwrap().pending, 1);
    assert!(!ops(&runtime)
        .calls
        .borrow()
        .iter()
        .any(|call| call == "free"));
    registry.revoke_handle(&handle).unwrap();
    assert_eq!(registry.stats().unwrap().occupied, 0);
    assert_eq!(
        ops(&runtime)
            .calls
            .borrow()
            .iter()
            .filter(|call| *call == "free")
            .count(),
        1
    );
}

#[test]
fn cancelling_a_partial_result_or_next_frame_releases_the_claimed_original_once() {
    for partial_result in [false, true] {
        let scratch = Scratch::new();
        let runtime = companion_runtime(&scratch);
        let registry = CompanionRegistry::new();
        let handle = registry.handoff(pending(&runtime), 30_000).unwrap();
        let mut input = Zeroizing::new(Vec::new());
        frame(&mut input, OPCODE_CLAIM, handle.as_str().as_bytes());
        let mut peer = Peer::new(input);
        peer.read_until = peer.input.len();
        peer.pause_write.set(partial_result);
        let output = Rc::clone(&peer.output);
        let connection = Connection::new_async(&registry, peer, config()).unwrap();
        let connection = if partial_result {
            connection
        } else {
            complete(connection.serve_next_async()).unwrap()
        };
        let mut operation = Box::pin(connection.serve_next_async());
        assert!(poll_once(operation.as_mut()).is_pending());
        assert_eq!(registry.stats().unwrap().pending, 0);
        assert_eq!(registry.stats().unwrap().occupied, 1);
        assert!(registry.claim_handle(&handle).is_err());
        if partial_result {
            assert_eq!(output.borrow().len(), 1);
        }
        drop(operation);
        assert_eq!(registry.stats().unwrap().occupied, 0);
        assert!(registry.claim_handle(&handle).is_err());
        assert_eq!(
            ops(&runtime)
                .calls
                .borrow()
                .iter()
                .filter(|call| *call == "free")
                .count(),
            1
        );
    }
}

#[test]
fn async_peer_refusal_and_result_timeouts_preserve_typed_ownership() {
    for rejected_peer in [true, false] {
        let scratch = Scratch::new();
        let runtime = companion_runtime(&scratch);
        let registry = CompanionRegistry::new();
        let handle = registry.handoff(pending(&runtime), 30_000).unwrap();
        let mut input = Zeroizing::new(Vec::new());
        frame(&mut input, OPCODE_CLAIM, handle.as_str().as_bytes());
        frame(
            &mut input,
            OPCODE_CANCEL,
            &[wire::CancelCause::ClientCancel as u8],
        );
        let mut peer = Peer::new(input);
        if rejected_peer {
            peer.peer = None;
        } else {
            peer.write_failure = Some(IoResult::Timeout);
        }
        let connection = Connection::new_async(&registry, peer, config());
        if rejected_peer {
            assert_eq!(connection.err().unwrap().code, ErrorCode::Protocol);
            assert_eq!(registry.stats().unwrap().pending, 1);
            registry.revoke_handle(&handle).unwrap();
        } else {
            let failure = complete(connection.unwrap().serve_next_async())
                .err()
                .unwrap();
            assert_eq!(failure.code, ErrorCode::Timeout);
        }
        assert_eq!(registry.stats().unwrap().occupied, 0);
        assert_eq!(
            ops(&runtime)
                .calls
                .borrow()
                .iter()
                .filter(|call| *call == "free")
                .count(),
            1
        );
    }
}
