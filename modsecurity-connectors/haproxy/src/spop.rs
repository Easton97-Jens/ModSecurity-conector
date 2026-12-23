// SPDX-License-Identifier: Apache-2.0
//! HAProxy SPOP 2.0 length-prefixed frame codec. Frame-specific payloads and
//! negotiation belong to the session that uses this codec.

#[cfg(feature = "native-engine")]
pub mod agent;

const MAX_FRAME_LEN: usize = 65_536;
// Type byte, four flag bytes, and at least one byte per identifier.
const MIN_FRAME_LEN: usize = 7;
const FIN: u32 = 1;

/// A complete SPOP frame with a borrowed payload.
#[derive(Debug, PartialEq, Eq)]
pub struct Frame<'a> {
    /// Frame type, interpreted by the session.
    pub kind: u8,
    /// SPOP flags including FIN.
    pub flags: u32,
    /// Identifier of the associated HAProxy stream.
    pub stream_id: u64,
    /// Identifier of the current exchange within the stream.
    pub frame_id: u64,
    /// Bytes after the flags and identifiers.
    pub payload: &'a [u8],
}

/// A structural error while encoding or decoding a SPOP frame.
#[derive(Debug, PartialEq, Eq)]
pub enum FrameError {
    /// The frame length falls outside the supported bounds.
    Length,
    /// The frame is missing FIN, required by the SPOP 2.0 adapter.
    Fragmented,
    /// A frame or stream identifier is truncated or out of range.
    Identifier,
}

/// Decodes the first complete frame and returns the unread remainder.
/// `Ok(None)` means the transport has yet to deliver the whole frame.
///
/// # Errors
/// Returns a structural error for an invalid frame length, flags or identifier.
pub fn decode(input: &[u8]) -> Result<Option<(Frame<'_>, &[u8])>, FrameError> {
    let Some(prefix) = input.first_chunk::<4>() else {
        return Ok(None);
    };
    let len = u32::from_be_bytes(*prefix) as usize;
    if !(MIN_FRAME_LEN..=MAX_FRAME_LEN).contains(&len) {
        return Err(FrameError::Length);
    }
    let Some((frame, next)) = input[4..].split_at_checked(len) else {
        return Ok(None);
    };
    let flags = u32::from_be_bytes(frame[1..5].try_into().map_err(|_| FrameError::Length)?);
    if flags & FIN == 0 {
        return Err(FrameError::Fragmented);
    }
    let mut payload = &frame[5..];
    let stream_id = read_varint(&mut payload).ok_or(FrameError::Identifier)?;
    let frame_id = read_varint(&mut payload).ok_or(FrameError::Identifier)?;
    Ok(Some((
        Frame {
            kind: frame[0],
            flags,
            stream_id,
            frame_id,
            payload,
        },
        next,
    )))
}

/// Encodes one complete SPOP frame, including its network-order length prefix.
///
/// # Errors
/// Returns an error if FIN is missing or the complete frame exceeds the limit.
pub fn encode(frame: &Frame<'_>) -> Result<Vec<u8>, FrameError> {
    if frame.flags & FIN == 0 {
        return Err(FrameError::Fragmented);
    }
    let mut out = vec![0; 4];
    out.push(frame.kind);
    out.extend_from_slice(&frame.flags.to_be_bytes());
    push_varint(&mut out, frame.stream_id);
    push_varint(&mut out, frame.frame_id);
    let len = (out.len() - 4)
        .checked_add(frame.payload.len())
        .filter(|len| *len <= MAX_FRAME_LEN)
        .ok_or(FrameError::Length)?;
    out[..4].copy_from_slice(&(len as u32).to_be_bytes());
    out.extend_from_slice(frame.payload);
    Ok(out)
}

fn push_varint(out: &mut Vec<u8>, mut value: u64) {
    if value >= 240 {
        out.push(value as u8 | 240);
        value = (value - 240) >> 4;
        while value >= 128 {
            out.push(value as u8 | 128);
            value = (value - 128) >> 7;
        }
    }
    out.push(value as u8);
}

fn read_varint(input: &mut &[u8]) -> Option<u64> {
    let (first, mut rest) = input.split_first()?;
    let mut value = u64::from(*first);
    if value < 240 {
        *input = rest;
        return Some(value);
    }
    for shift in (4..=60).step_by(7) {
        let (&part, next) = rest.split_first()?;
        rest = next;
        let part = u64::from(part);
        if part > (u64::MAX >> shift) {
            return None;
        }
        value = value.checked_add(part << shift)?;
        if part < 128 {
            *input = rest;
            return Some(value);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_legacy_s_pop_encoding() {
        let wire = [0, 0, 0, 11, 3, 0, 0, 0, 1, 0xf0, 0, 0xfc, 0xf0, 6, 42];
        let frame = Frame {
            kind: 3,
            flags: FIN,
            stream_id: 240,
            frame_id: 16_380,
            payload: &[42],
        };
        assert_eq!(encode(&frame).unwrap(), wire);
        assert_eq!(decode(&wire[..wire.len() - 1]).unwrap(), None);
        assert_eq!(decode(&wire).unwrap(), Some((frame, &[][..])));
    }

    #[test]
    fn preserves_the_following_frame_at_the_identifier_limit() {
        let frame = Frame {
            kind: 3,
            flags: FIN,
            stream_id: u64::MAX,
            frame_id: 0,
            payload: &[],
        };
        let wire = encode(&frame).unwrap();
        let both = [wire.as_slice(), wire.as_slice()].concat();
        assert_eq!(decode(&both).unwrap(), Some((frame, wire.as_slice())));
    }
}
#[cfg(feature = "native-engine")]
pub mod diagnostic;
