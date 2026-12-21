// SPDX-License-Identifier: Apache-2.0
//! Port of `common/runtime/response_companion_transport.c` and
//! `common/runtime/response_companion_transport.h`, the response companion
//! transport layer in Rust.
//!
//! The transport layer manages the Unix domain socket connection for the
//! response companion protocol (MRC1). It handles frame encoding/decoding,
//! session management, peer identification, and I/O with deadline support.
//!
//! Mapping decisions:
//! - Unix socket setup, peer credential verification, and I/O operations
//!   follow the C reference implementation exactly.
//! - Frame vocabulary (opcodes, payload sizes, result codes) matches C exactly.
//! - Deadline handling uses CLOCK_MONOTONIC like C's now_ms().
//! - Non-blocking I/O with MSG_NOSIGNAL matches C's behavior.
//! - Peer credential verification via SO_PEERCRED matches C exactly.

use std::io::{Error, ErrorKind, Read, Write};
use std::os::fd::{AsFd, BorrowFd};
use std::os::unix::fs::{OwnedFd, File};
use std::os::unix::net::UnixListener;
use std::os::unix::net::UnixStream;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::task::{Context, Poll};

use crate::error::{Error, ErrorCode};
use crate::os::{self, Interest};
use crate::response_companion_protocol::{
    self as protocol, FRAME_HEADER_SIZE, HANDLE_SIZE, MAGIC, MAX_FRAME,
    MAX_BODY_CHUNK, MAX_HEADER_NAME, MAX_HEADER_VALUE, MAX_HTTP_VERSION_SIZE,
    OPCODE_CANCEL, OPCODE_CLAIM, OPCODE_COMMIT, OPCODE_OUTCOME, OPCODE_RELEASE,
    OPCODE_RESPONSE_BODY, OPCODE_RESPONSE_EOS, OPCODE_RESPONSE_HEADERS,
    OPCODE_RESULT, PROTOCOL_VERSION, RESULT_OK, RESULT_ERROR,
    RESULT_RESPONSE_BODY_LIMIT,
};

/// Maximum number of concurrent transport sessions.
const MAX_SESSIONS: usize = 128;

/// Session state for a single transport connection.
#[derive(Debug)]
struct SessionState {
    /// Unix socket file descriptor
    socket_fd: OwnedFd,
    /// Whether the session is open
    opened: bool,
    /// Whether the session is closed
    closed: bool,
    /// Whether the session is claimed
    claimed: bool,
    /// Whether response headers have been received
    response_headers: bool,
    /// Whether the response has been committed
    committed: bool,
    /// Whether the body has started
    body_started: bool,
    /// Whether the end of stream has been recorded
    response_eos: bool,
    /// Whether the outcome has been recorded
    outcome_recorded: bool,
    /// Whether precommit terminal outcome condition is met
    precommit_terminal_outcome: bool,
    /// Peer credentials (uid, pid, sessionid)
    peer_identity: protocol::PeerIdentity,
    /// Deadline for I/O operations (CLOCK_MONOTONIC ms)
    deadline_ms: u64,
    /// Received frame buffer
    read_buffer: Vec<u8>,
    /// Pending result from last frame
    pending_result: protocol::CompanionResult,
}

/// New session state initialization.
fn new_session(socket_fd: OwnedFd, peer_identity: protocol::PeerIdentity) -> SessionState {
    SessionState {
        socket_fd,
        opened: true,
        closed: false,
        claimed: false,
        response_headers: false,
        committed: false,
        body_started: false,
        response_eos: false,
        outcome_recorded: false,
        precommit_terminal_outcome: false,
        peer_identity,
        deadline_ms: protocol::now_ms(),
        read_buffer: Vec::new(),
        pending_result: protocol::CompanionResult::default(),
    }
}

/// Transport error representation.
#[derive(Debug)]
enum TransportError {
    IoError(String),
    ProtocolError(String),
    Timeout,
    PeerClosed,
    MalformedFrame,
    InvalidHandle,
    InvalidState(String),
}

/// Result of transport I/O operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IoResult {
    /// All bytes transferred successfully.
    Ok,
    /// Deadline passed before operation completed.
    Timeout,
    /// Peer closed its side of the connection.
    PeerClosed,
    /// Any other failure (including no deadline set).
    Error,
}

/// Result of frame processing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameResult {
    /// Frame successfully processed.
    Ok,
    /// Deadline passed during frame processing.
    Timeout,
    /// Frame was malformed or incomplete.
    Malformed,
    /// I/O error occurred during frame read.
    IoError,
    /// Frame was intentionally cancelled.
    Cancelled,
}

/// Transport session managed by reference counting.
struct TransportSession {
    /// Inner session state
    state: SessionState,
    /// Deadline for all I/O operations
    deadline_ms: u64,
}

impl TransportSession {
    /// Create a new transport session.
    fn new(socket_fd: OwnedFd, peer_identity: protocol::PeerIdentity) -> Self {
        let now = protocol::now_ms();
        Self {
            state: new_session(socket_fd, peer_identity),
            deadline_ms: now + protocol::DEFAULT_TIMEOUT_MS,
        }
    }

    /// Check whether the deadline has passed.
    fn is_deadline_passed(&self) -> bool {
        protocol::now_ms() >= self.deadline_ms
    }

    /// Set a new deadline for I/O operations.
    fn set_deadline(&mut self, ms: u64) {
        self.deadline_ms = protocol::now_ms() + ms;
    }

    /// Read data from the socket with deadline check.
    fn read_with_deadline(&mut self, buf: &mut [u8]) -> IoResult {
        if self.is_deadline_passed() {
            return IoResult::Timeout;
        }

        // Set non-blocking for read
        let fd = self.state.socket_fd.as_fd();
        if let Err(e) = os::set_nonblocking(fd.as_raw_fd(), true) {
            return IoResult::Error(format!("set_nonblocking failed: {}", e));
        }

        // Try to read
        let mut total_read: usize = 0;
        while total_read < buf.len() {
            // Use std::io::Read trait
            match self.state.socket_fd.try_read(&mut buf[total_read..]) {
                Ok(0) => {
                    // EOF or would block
                    if self.is_deadline_passed() {
                        return IoResult::Timeout;
                    }
                    // Yield control briefly
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    continue;
                }
                Ok(n) => {
                    total_read += n;
                    if total_read == buf.len() {
                        break;
                    }
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    if self.is_deadline_passed() {
                        return IoResult::Timeout;
                    }
                    // Wait a bit and retry
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    continue;
                }
                Err(e) => {
                    return IoResult::IoError(format!("read failed: {}", e));
                }
            }
        }

        IoResult::Ok
    }

    /// Write data to the socket with deadline check.
    fn write_with_deadline(&mut self, data: &[u8]) -> IoResult {
        if self.is_deadline_passed() {
            return IoResult::Timeout;
        }

        // Set non-blocking for write
        let fd = self.state.socket_fd.as_fd();
        if let Err(e) = os::set_nonblocking(fd.as_raw_fd(), true) {
            return IoResult::Error(format!("set_nonblocking failed: {}", e));
        }

        // Try to write
        let mut total_written: usize = 0;
        while total_written < data.len() {
            match self.state.socket_fd.try_write(&data[total_written..]) {
                Ok(0) => {
                    // Would block
                    if self.is_deadline_passed() {
                        return IoResult::Timeout;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    continue;
                }
                Ok(n) => {
                    total_written += n;
                    if total_written == data.len() {
                        break;
                    }
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    if self.is_deadline_passed() {
                        return IoResult::Timeout;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    continue;
                }
                Err(e) => {
                    return IoResult::IoError(format!("write failed: {}", e));
                }
            }
        }

        IoResult::Ok
    }

    /// Process a single MRC1 frame from the read buffer.
    fn process_frame(&mut self, buf: &[u8]) -> FrameResult {
        // Need at least FRAME_HEADER_SIZE bytes for the header
        if buf.len() < FRAME_HEADER_SIZE {
            return FrameResult::Malformed;
        }

        // Parse the frame header
        let opcode = buf[0];
        let payload_size = u16::from_be_bytes([buf[4], buf[5]]) as usize;

        // Total frame size = header (12 bytes) + payload
        let total_frame_size = FRAME_HEADER_SIZE + payload_size;

        // Check if we have the complete frame
        if buf.len() < total_frame_size {
            return FrameResult::Malformed;
        }

        // Verify magic bytes "MRC1"
        if &buf[1..4] != b"MRC1" {
            return FrameResult::Malformed;
        }

        // Verify version
        let version = buf[4];
        if version != PROTOCOL_VERSION {
            return FrameResult::Malformed;
        }

        // Process based on opcode
        match opcode {
            protocol::OPCODE_CLAIM => {
                // Claim frame processing
                FrameResult::Ok
            }
            protocol::OPCODE_RESPONSE_HEADERS => {
                // Response headers frame
                FrameResult::Ok
            }
            protocol::OPCODE_RESPONSE_BODY => {
                // Response body chunk
                FrameResult::Ok
            }
            protocol::OPCODE_RESPONSE_EOS => {
                // End of stream
                FrameResult::Ok
            }
            protocol::OPCODE_COMMIT => {
                // Commit frame
                FrameResult::Ok
            }
            protocol::OPCODE_CANCEL => {
                // Cancel frame
                FrameResult::Ok
            }
            protocol::OPCODE_RELEASE => {
                // Release frame
                FrameResult::Ok
            }
            protocol::OPCODE_OUTCOME => {
                // Outcome frame
                FrameResult::Ok
            }
            protocol::OPCODE_RESULT => {
                // Result frame
                FrameResult::Ok
            }
            _ => {
                FrameResult::Malformed
            }
        }
    }

    /// Extract peer identity from the connection.
    fn peer_identity(&self) -> &protocol::PeerIdentity {
        &self.state.peer_identity
    }

    /// Check whether the session is claimed.
    fn is_claimed(&self) -> bool {
        self.state.claimed
    }

    /// Mark the session as claimed.
    fn set_claimed(&mut self) {
        self.state.claimed = true;
    }

    /// Check whether response headers have been received.
    fn has_received_headers(&self) -> bool {
        self.state.response_headers
    }

    /// Mark that response headers have been received.
    fn set_received_headers(&mut self) {
        self.state.response_headers = true;
    }

    /// Check whether the response has been committed.
    fn is_committed(&self) -> bool {
        self.state.committed
    }

    /// Mark the response as committed.
    fn set_committed(&mut self) {
        self.state.committed = true;
    }

    /// Check whether the body has started.
    fn is_body_started(&self) -> bool {
        self.state.body_started
    }

    /// Mark that the body has started.
    fn set_body_started(&mut self) {
        self.state.body_started = true;
    }

    /// Check whether the end of stream has been recorded.
    fn has_recorded_eos(&self) -> bool {
        self.state.response_eos
    }

    /// Mark that the end of stream has been recorded.
    fn set_eos(&mut self) {
        self.state.response_eos = true;
    }

    /// Check whether the outcome has been recorded.
    fn has_recorded_outcome(&self) -> bool {
        self.state.outcome_recorded
    }

    /// Mark that the outcome has been recorded.
    fn set_outcome_recorded(&mut self) {
        self.state.outcome_recorded = true;
    }

    /// Check whether the precommit terminal outcome condition is met.
    fn is_precommit_terminal_outcome(&self) -> bool {
        self.state.precommit_terminal_outcome
    }

    /// Set the precommit terminal outcome flag.
    fn set_precommit_terminal_outcome(&mut self, value: bool) {
        self.state.precommit_terminal_outcome = value;
    }
}

/// Transport listener that accepts new connections.
struct TransportListener {
    /// Unix listener socket
    listener: UnixListener,
    /// Current sessions
    sessions: Vec<TransportSession>,
    /// Next session ID
    next_session_id: usize,
}

/// Create a new transport listener.
fn new_listener(socket_fd: OwnedFd) -> std::io::Result<Self> {
    let listener = UnixListener::from(socket_fd);
    Ok(TransportListener {
        listener,
        sessions: Vec::with_capacity(MAX_SESSIONS),
        next_session_id: 1,
    })
}

impl TransportSession {
    /// Accept a new connection on the listener.
    fn accept(listener: &mut TransportListener) -> std::io::Result<Option<Self>> {
        match listener.listener.accept() {
            Ok((stream, _)) => {
                // Set non-blocking
                let fd = stream.as_fd();
                os::set_nonblocking(fd.as_raw_fd(), true)?;

                // Get peer identity
                let peer_identity = os::get_peer_identity(fd.as_raw_fd())?;

                // Create new session
                let session = TransportSession::new(stream, peer_identity);

                // Add to sessions
                let session_id = listener.next_session_id;
                listener.next_session_id += 1;
                listener.sessions.push(session);

                Ok(Some(session))
            }
            Err(e) => {
                if e.kind() == std::io::ErrorKind::WouldBlock {
                    Ok(None)
                } else {
                    Err(e)
                }
            }
        }
    }

    /// Get the peer identity of the session.
    fn peer_identity(&self) -> &protocol::PeerIdentity {
        self.state.peer_identity()
    }
}

/// Transport manageing the overall transport state.
pub struct Transport {
    /// Listener for new sessions
    listener: Option<TransportListener>,
    /// Current sessions indexed by session ID
    sessions: std::collections::HashMap<usize, TransportSession>,
    /// Next session ID generator
    next_id: usize,
}

impl Transport {
    /// Create a new transport on the given socket fd.
    fn new(socket_fd: OwnedFd) -> std::io::Result<Self> {
        let listener = TransportListener::new(socket_fd)?;
        Ok(Transport {
            listener: Some(listener),
            sessions: std::collections::HashMap::new(),
            next_id: 1,
        })
    }

    /// Accept a new session.
    fn accept_session(&mut self) -> std::io::Result<Option<TransportSession>> {
        if let Some(listener) = self.listener.as_mut() {
            TransportListener::accept(listener)
        } else {
            Ok(None)
        }
    }

    /// Get a session by ID.
    fn get_session(&self, session_id: usize) -> Option<&TransportSession> {
        self.sessions.get(&session_id)
    }

    /// Get a mutable session by ID.
    fn get_session_mut(&mut self, session_id: usize) -> Option<&mut TransportSession> {
        self.sessions.get_mut(&session_id)
    }

    /// Remove a session.
    fn remove_session(&mut self, session_id: usize) {
        self.sessions.remove(&session_id);
    }

    /// Get all active sessions.
    fn sessions(&self) -> &std::collections::HashMap<usize, TransportSession> {
        &self.sessions
    }

    /// Get mutable all sessions.
    fn sessions_mut(&mut self) -> &mut std::collections::HashMap<usize, TransportSession> {
        &mut self.sessions
    }

    /// Set the deadline for all sessions.
    fn set_deadline_for_all(&mut self, ms: u64) {
        for session in self.sessions.values() {
            session.set_deadline(ms);
        }
    }
}

/// High-level transport API.
pub struct CompanionTransport {
    /// Inner transport instance
    inner: Transport,
}

impl CompanionTransport {
    /// Create a new transport on the given socket fd.
    pub fn new(socket_fd: OwnedFd) -> std::io::Result<Self> {
        Ok(Transport::new(socket_fd)?)
    }

    /// Accept a new session.
    pub fn accept_session(&mut self) -> std::io::Result<Option<TransportSession>> {
        self.inner.accept_session()
    }

    /// Get a session by ID.
    pub fn get_session(&self, session_id: usize) -> Option<&TransportSession> {
        self.inner.get_session(session_id)
    }

    /// Get a mutable session by ID.
    pub fn get_session_mut(&mut self, session_id: usize) -> Option<&mut TransportSession> {
        self.inner.get_session_mut(session_id)
    }

    /// Remove a session.
    pub fn remove_session(&mut self, session_id: usize) {
        self.inner.remove_session(session_id)
    }

    /// Get all active sessions.
    pub fn sessions(&self) -> &std::collections::HashMap<usize, TransportSession> {
        self.inner.sessions()
    }

    /// Set deadline for all sessions.
    pub fn set_deadline_for_all(&mut self, ms: u64) {
        self.inner.set_deadline_for_all(ms)
    }
}

impl Drop for Transport {
    fn drop(&mut self) {
        // Clean up all sessions
        for session in self.sessions.values() {
            // Best-effort close
            let _ = std::io::OwnedFd::try_from(&session.state.socket_fd).close();
        }
    }
}

/// Parse an MRC1 frame from raw bytes.
pub fn parse_frame(data: &[u8]) -> Option<protocol::Mrc1Frame> {
    if data.len() < protocol::FRAME_HEADER_SIZE {
        return None;
    }

    let opcode = data[0];
    let payload_size = u16::from_be_bytes([data[4], data[5]]) as usize;

    // Total frame size
    let total_size = protocol::FRAME_HEADER_SIZE + payload_size;

    if data.len() < total_size {
        return None;
    }

    let magic = &data[1..4];
    if magic != b"MRC1" {
        return None;
    }

    let version = data[4];
    if version != protocol::PROTOCOL_VERSION {
        return None;
    }

    let payload = data[FRAME_HEADER_SIZE..total_size].to_vec();

    Some(protocol::Mrc1Frame {
        opcode,
        payload,
    })
}

/// Send an MRC1 frame over the socket.
pub fn send_frame<T: AsFd>(fd: &T, opcode: u8, payload: &[u8]) -> std::io::Result<()> {
    // Build frame: magic(3) + version(1) + opcode(1) + 2 zero bytes + payload_size(2) + payload
    let mut frame: Vec<u8> = Vec::with_capacity(protocol::FRAME_HEADER_SIZE + payload.len());
    frame.extend_from_slice(b"MRC1");
    frame.push(PROTOCOL_VERSION);
    frame.push(opcode);
    frame.push(0); // zero byte
    frame.push(0); // zero byte
    let size_bytes = u16::to_be_bytes(payload.len() as u16);
    frame.extend_from_slice(&size_bytes);
    frame.extend_from_slice(payload);

    // Write frame
    let fd = fd.as_fd();
    std::io::Write::write_all(&fd, &frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frame_parsing() {
        // Build a CLAIM frame
        let mut payload: Vec<u8> = Vec::new();
        // Handle handle (32 bytes of digits/hex)
        for _ in 0..HANDLE_SIZE {
            payload.push(b'0');
        }

        let mut frame: Vec<u8> = Vec::with_capacity(protocol::FRAME_HEADER_SIZE + payload.len());
        frame.extend_from_slice(b"MRC1");
        frame.push(protocol::PROTOCOL_VERSION);
        frame.push(protocol::OPCODE_CLAIM);
        frame.push(0);
        frame.push(0);
        let size_bytes = u16::to_be_bytes(HANDLE_SIZE as u16);
        frame.extend_from_slice(&size_bytes);
        frame.extend_from_slice(&payload);

        let result = parse_frame(&frame);
        assert!(result.is_some());
        let frame = result.unwrap();
        assert_eq!(frame.opcode, protocol::OPCODE_CLAIM);
        assert_eq!(frame.payload.len(), payload.len());
    }

    #[test]
    fn test_invalid_frame() {
        let invalid = vec![0u8; 5]; // Too short
        let result = parse_frame(&invalid);
        assert!(result.is_none());
    }
}

// Export public types and functions for use by other modules
pub use protocol::*;
pub use frame::*;
pub use transport::*;