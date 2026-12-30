// SPDX-License-Identifier: Apache-2.0
//! Bounded MTP1 v1 codec matching traefik_provenance.c/provenance.go.
//! This is separate from MRC1 and never authenticates an HTTP header by itself.
//! Identifiers originate at a peer-verified private reservation listener. A
//! positive connection-reuse assertion requires host evidence and is refused.

use modsecurity_core::{memory, runtime::connector_runtime::valid_trusted_provenance_text};

/// Fixed MTP1 header length.
pub const HEADER_SIZE: usize = 12;
/// Three u16-length identifiers of at most 128 bytes and one reuse byte.
pub const MAX_PAYLOAD: usize = 391;
/// Maximum complete MTP1 frame.
pub const MAX_FRAME: usize = HEADER_SIZE + MAX_PAYLOAD;

const RESERVE: u8 = 1;
const QUERY: u8 = 2;
const RESULT: u8 = 128;

/// Payload-free protocol diagnostic; values/capabilities are never included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireError {
    /// Magic, version, opcode or reserved bits differ from the expected header.
    Header,
    /// A frame/field is truncated, oversized or has trailing data.
    Length,
    /// An identifier violates the Common trusted-provenance contract.
    Identifier,
    /// Positive or malformed reuse evidence is unsupported by this version.
    Reuse,
    /// A capability is not exactly 64 lowercase hexadecimal bytes.
    Capability,
    /// A result code or HTTP reply status is invalid.
    Result,
}

/// Borrowed identifiers; parsing does not allocate or retain the input buffer.
pub struct Metadata<'a> {
    /// Launcher-owned run identifier.
    pub run_id: &'a str,
    /// Launcher-owned transport case identifier.
    pub transport_case_id: &'a str,
    /// Opaque host connection correlation identifier.
    pub connection_id: &'a str,
    /// Always false in MTP1 v1.
    pub connection_reused: bool,
}

/// An owned outgoing frame, wiped on drop and redacted when formatted.
pub struct SecretFrame {
    bytes: [u8; MAX_FRAME],
    length: usize,
}

impl SecretFrame {
    fn new(opcode: u8, size: usize) -> Result<Self, WireError> {
        if size > MAX_PAYLOAD {
            return Err(WireError::Length);
        }
        let encoded_size = u32::try_from(size).map_err(|_| WireError::Length)?;
        let mut frame = Self {
            bytes: [0; MAX_FRAME],
            length: HEADER_SIZE + size,
        };
        frame.bytes[..4].copy_from_slice(b"MTP1");
        frame.bytes[4] = 1;
        frame.bytes[5] = opcode;
        frame.bytes[8..12].copy_from_slice(&encoded_size.to_be_bytes());
        Ok(frame)
    }

    /// Borrow the complete frame for deadline-bounded private socket output.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.length]
    }
}
impl std::fmt::Debug for SecretFrame {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SecretFrame")
            .field("length", &self.length)
            .finish_non_exhaustive()
    }
}
impl Drop for SecretFrame {
    fn drop(&mut self) {
        memory::secure_zero(&mut self.bytes);
        self.length = 0;
    }
}

fn payload(frame: &[u8], opcode: u8) -> Result<&[u8], WireError> {
    if frame.len() < HEADER_SIZE || frame.len() > MAX_FRAME {
        return Err(WireError::Length);
    }
    if &frame[..4] != b"MTP1" || frame[4] != 1 || frame[5] != opcode || frame[6..8] != [0, 0] {
        return Err(WireError::Header);
    }
    let size = u32::from_be_bytes([frame[8], frame[9], frame[10], frame[11]]);
    let size = usize::try_from(size).map_err(|_| WireError::Length)?;
    if size > MAX_PAYLOAD || frame.len() - HEADER_SIZE != size {
        return Err(WireError::Length);
    }
    Ok(&frame[HEADER_SIZE..])
}

/// Validate the reservation header before allocating/reading its body.
pub(crate) fn reservation_frame_size(header: &[u8]) -> Result<usize, WireError> {
    if header.len() != HEADER_SIZE
        || &header[..4] != b"MTP1"
        || header[4] != 1
        || header[5] != RESERVE
        || header[6..8] != [0, 0]
    {
        return Err(WireError::Header);
    }
    let size = u32::from_be_bytes([header[8], header[9], header[10], header[11]]);
    let size = usize::try_from(size).map_err(|_| WireError::Length)?;
    if !(10..=MAX_PAYLOAD).contains(&size) {
        return Err(WireError::Length);
    }
    Ok(HEADER_SIZE + size)
}

fn text<'a>(input: &mut &'a [u8]) -> Result<&'a str, WireError> {
    let length = input.get(..2).ok_or(WireError::Length)?;
    let length = usize::from(u16::from_be_bytes([length[0], length[1]]));
    if !(1..=128).contains(&length) {
        return Err(WireError::Identifier);
    }
    let field = input.get(2..2 + length).ok_or(WireError::Length)?;
    let field = std::str::from_utf8(field).map_err(|_| WireError::Identifier)?;
    if !valid_trusted_provenance_text(field) {
        return Err(WireError::Identifier);
    }
    *input = &input[2 + length..];
    Ok(field)
}

fn capability(bytes: &[u8]) -> Result<&[u8; 64], WireError> {
    if bytes.len() != 64
        || !bytes
            .iter()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
    {
        return Err(WireError::Capability);
    }
    bytes.try_into().map_err(|_| WireError::Capability)
}

/// Decode exactly one reservation frame. No trailing frame/data is accepted.
///
/// # Errors
/// Invalid framing, identifiers or unsupported reuse assertion.
pub fn decode_reservation(frame: &[u8]) -> Result<Metadata<'_>, WireError> {
    let mut input = payload(frame, RESERVE)?;
    let metadata = Metadata {
        run_id: text(&mut input)?,
        transport_case_id: text(&mut input)?,
        connection_id: text(&mut input)?,
        connection_reused: false,
    };
    if input.len() != 1 {
        return Err(WireError::Length);
    }
    if input[0] != 0 {
        return Err(WireError::Reuse);
    }
    Ok(metadata)
}

/// Encode a reservation using only validated private metadata.
///
/// # Errors
/// An identifier is invalid or positive reuse is requested.
pub fn encode_reservation(metadata: &Metadata<'_>) -> Result<SecretFrame, WireError> {
    let fields = [
        metadata.run_id,
        metadata.transport_case_id,
        metadata.connection_id,
    ];
    if fields
        .iter()
        .any(|field| !valid_trusted_provenance_text(field))
    {
        return Err(WireError::Identifier);
    }
    if metadata.connection_reused {
        return Err(WireError::Reuse);
    }
    let size = fields.iter().map(|field| 2 + field.len()).sum::<usize>() + 1;
    let mut frame = SecretFrame::new(RESERVE, size)?;
    let mut offset = HEADER_SIZE;
    for field in fields {
        let length = u16::try_from(field.len()).map_err(|_| WireError::Length)?;
        frame.bytes[offset..offset + 2].copy_from_slice(&length.to_be_bytes());
        offset += 2;
        frame.bytes[offset..offset + field.len()].copy_from_slice(field.as_bytes());
        offset += field.len();
    }
    Ok(frame)
}

/// Encode the empty query frame. Server state must independently authorize it.
///
/// # Errors
/// Internal framing limits cannot represent the query.
pub fn encode_query() -> Result<SecretFrame, WireError> {
    SecretFrame::new(QUERY, 0)
}

/// Decode one exact empty query; this does not change reservation state.
///
/// # Errors
/// Invalid header or nonempty query payload.
pub fn decode_query(frame: &[u8]) -> Result<(), WireError> {
    if !payload(frame, QUERY)?.is_empty() {
        return Err(WireError::Length);
    }
    Ok(())
}

/// Encode a successful reservation result containing a private capability.
///
/// # Errors
/// The capability is not a valid fixed hexadecimal value.
pub fn encode_reservation_result(token: &[u8; 64]) -> Result<SecretFrame, WireError> {
    capability(token)?;
    let mut frame = SecretFrame::new(RESULT, 65)?;
    frame.bytes[HEADER_SIZE + 1..HEADER_SIZE + 65].copy_from_slice(token);
    Ok(frame)
}

/// Decode a successful reservation result; the capability borrows the frame.
///
/// # Errors
/// Invalid result framing, status code or capability.
pub fn decode_reservation_result(frame: &[u8]) -> Result<&[u8; 64], WireError> {
    let input = payload(frame, RESULT)?;
    if input.len() != 65 {
        return Err(WireError::Length);
    }
    if input[0] != 0 {
        return Err(WireError::Result);
    }
    capability(&input[1..])
}

/// Attested authorization reply; a missing handle represents terminal output.
pub struct Completion<'a> {
    /// HTTP authorization reply status, independent of physical client delivery.
    pub status: u16,
    /// Successful companion capability, or None for a zero-filled terminal field.
    pub handle: Option<&'a [u8; 64]>,
}

/// Encode an attested query result after the controller authorizes confirmation.
///
/// # Errors
/// Invalid HTTP status or capability.
pub fn encode_completion(completion: &Completion<'_>) -> Result<SecretFrame, WireError> {
    if !(100..=599).contains(&completion.status) {
        return Err(WireError::Result);
    }
    let mut frame = SecretFrame::new(RESULT, 67)?;
    frame.bytes[HEADER_SIZE + 1..HEADER_SIZE + 3].copy_from_slice(&completion.status.to_be_bytes());
    if let Some(handle) = completion.handle {
        capability(handle)?;
        frame.bytes[HEADER_SIZE + 3..HEADER_SIZE + 67].copy_from_slice(handle);
    }
    Ok(frame)
}

/// Decode an attested reply without claiming a companion or asserting delivery.
///
/// # Errors
/// Invalid framing, result code, HTTP status or nonzero malformed handle.
pub fn decode_completion(frame: &[u8]) -> Result<Completion<'_>, WireError> {
    let input = payload(frame, RESULT)?;
    if input.len() != 67 {
        return Err(WireError::Length);
    }
    let status = u16::from_be_bytes([input[1], input[2]]);
    if input[0] != 0 || !(100..=599).contains(&status) {
        return Err(WireError::Result);
    }
    let handle = if input[3..].iter().all(|&byte| byte == 0) {
        None
    } else {
        Some(capability(&input[3..])?)
    };
    Ok(Completion { status, handle })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metadata() -> Metadata<'static> {
        Metadata {
            run_id: "r",
            transport_case_id: "c",
            connection_id: "n",
            connection_reused: false,
        }
    }

    #[test]
    fn golden_reservation_and_query_match_mtp1_v1() {
        let expected = b"MTP1\x01\x01\0\0\0\0\0\x0a\0\x01r\0\x01c\0\x01n\0";
        let frame = encode_reservation(&metadata()).unwrap();
        assert_eq!(frame.as_bytes(), expected);
        let parsed = decode_reservation(expected).unwrap();
        assert_eq!(
            (
                parsed.run_id,
                parsed.transport_case_id,
                parsed.connection_id
            ),
            ("r", "c", "n")
        );
        assert!(!parsed.connection_reused);
        let query = b"MTP1\x01\x02\0\0\0\0\0\0";
        assert_eq!(encode_query().unwrap().as_bytes(), query);
        decode_query(query).unwrap();
        assert!(decode_reservation(query).is_err());
    }

    #[test]
    fn maximum_identifiers_fit_the_exact_protocol_bound() {
        let value = "a".repeat(128);
        let frame = encode_reservation(&Metadata {
            run_id: &value,
            transport_case_id: &value,
            connection_id: &value,
            connection_reused: false,
        })
        .unwrap();
        assert_eq!(frame.as_bytes().len(), MAX_FRAME);
        assert_eq!(
            decode_reservation(frame.as_bytes()).unwrap().run_id.len(),
            128
        );
        for value in [
            String::new(),
            "a".repeat(129),
            "bad value".into(),
            "bad\0value".into(),
            "ä".into(),
        ] {
            assert!(encode_reservation(&Metadata {
                run_id: &value,
                ..metadata()
            })
            .is_err());
        }
    }

    #[test]
    fn partial_frames_reserved_bits_and_trailing_data_are_refused() {
        let frame = encode_reservation(&metadata()).unwrap();
        for size in 0..frame.as_bytes().len() {
            assert!(decode_reservation(&frame.as_bytes()[..size]).is_err());
        }
        for (index, value) in [(0, b'X'), (4, 2), (5, QUERY), (6, 1), (7, 1), (8, 255)] {
            let mut changed = frame.as_bytes().to_vec();
            changed[index] = value;
            assert!(decode_reservation(&changed).is_err());
        }
        let mut extra = frame.as_bytes().to_vec();
        extra.push(0);
        assert!(decode_reservation(&extra).is_err());
    }

    #[test]
    fn reuse_requires_independent_host_evidence() {
        assert!(matches!(
            encode_reservation(&Metadata {
                connection_reused: true,
                ..metadata()
            }),
            Err(WireError::Reuse)
        ));
        let mut frame = encode_reservation(&metadata()).unwrap();
        frame.bytes[frame.length - 1] = 1;
        assert!(matches!(
            decode_reservation(frame.as_bytes()),
            Err(WireError::Reuse)
        ));
    }

    #[test]
    fn results_preserve_capability_and_terminal_status_layout() {
        let token = [b'a'; 64];
        let frame = encode_reservation_result(&token).unwrap();
        assert_eq!(&frame.as_bytes()[..13], b"MTP1\x01\x80\0\0\0\0\0\x41\0");
        assert_eq!(decode_reservation_result(frame.as_bytes()).unwrap(), &token);
        let allowed = encode_completion(&Completion {
            status: 204,
            handle: Some(&token),
        })
        .unwrap();
        assert_eq!(
            &allowed.as_bytes()[..15],
            b"MTP1\x01\x80\0\0\0\0\0\x43\0\0\xcc"
        );
        let parsed = decode_completion(allowed.as_bytes()).unwrap();
        assert_eq!(parsed.status, 204);
        assert_eq!(parsed.handle, Some(&token));
        let denied = encode_completion(&Completion {
            status: 403,
            handle: None,
        })
        .unwrap();
        assert_eq!(decode_completion(denied.as_bytes()).unwrap().status, 403);
        assert!(decode_completion(denied.as_bytes())
            .unwrap()
            .handle
            .is_none());
        assert!(denied.as_bytes()[15..].iter().all(|&byte| byte == 0));
    }

    #[test]
    fn malformed_results_and_debug_do_not_expose_capabilities() {
        let token = [b'a'; 64];
        let frame = encode_reservation_result(&token).unwrap();
        assert!(!format!("{frame:?}").contains(&"a".repeat(64)));
        assert!(encode_reservation_result(&[b'g'; 64]).is_err());
        for status in [0, 99, 600, u16::MAX] {
            assert!(encode_completion(&Completion {
                status,
                handle: None
            })
            .is_err());
        }
        let mut invalid = frame.as_bytes().to_vec();
        invalid[12] = 1;
        assert!(decode_reservation_result(&invalid).is_err());
        let mut invalid = encode_completion(&Completion {
            status: 200,
            handle: None,
        })
        .unwrap();
        invalid.bytes[15] = b'a';
        assert!(decode_completion(invalid.as_bytes()).is_err());
    }
}
