// SPDX-License-Identifier: Apache-2.0
//! MSE1 wire framing for the Traefik native UDS engine protocol.

use std::io::{self, Read, Write};
use zeroize::{Zeroize, Zeroizing};

const MAGIC: &[u8; 4] = b"MSE1";
const VERSION: u8 = 1;
const HEADER_SIZE: usize = 12;
const MAX_PAYLOAD: usize = 64 * 1024;

/// A complete frame. The session validates the operation and its payload.
#[derive(Debug, PartialEq, Eq)]
pub struct Frame {
    /// Wire opcode interpreted by the session.
    pub opcode: u8,
    /// Payload bytes following the fixed-size header.
    pub payload: Vec<u8>,
}

impl Drop for Frame {
    fn drop(&mut self) {
        self.payload.zeroize();
    }
}

/// Reads one frame from a transport with a caller-managed deadline. A clean
/// EOF between frames returns `Ok(None)`.
///
/// # Errors
/// Returns a transport error, including `UnexpectedEof` in a partial frame,
/// or `InvalidData` for an invalid frame header.
pub fn read_frame(reader: &mut impl Read) -> io::Result<Option<Frame>> {
    let mut header = [0; HEADER_SIZE];
    loop {
        match reader.read(&mut header[..1]) {
            Ok(0) => return Ok(None),
            Ok(_) => break,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    reader.read_exact(&mut header[1..])?;
    let (opcode, length) = decode_header(&header)?;
    let mut payload = Zeroizing::new(vec![0; length]);
    reader.read_exact(&mut payload)?;
    Ok(Some(Frame {
        opcode,
        payload: std::mem::take(&mut *payload),
    }))
}

fn decode_header(header: &[u8; HEADER_SIZE]) -> io::Result<(u8, usize)> {
    if &header[..4] != MAGIC || header[4] != VERSION || header[6..8] != [0, 0] {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid MSE1 frame header",
        ));
    }
    let length = u32::from_be_bytes([header[8], header[9], header[10], header[11]]);
    let length = usize::try_from(length)
        .ok()
        .filter(|length| *length <= MAX_PAYLOAD)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "MSE1 payload exceeds 64 KiB"))?;
    Ok((header[5], length))
}

/// Writes one frame to a transport with a caller-managed deadline.
///
/// # Errors
/// Returns a transport error or `InvalidInput` if the payload exceeds 64 KiB.
pub fn write_frame(writer: &mut impl Write, opcode: u8, payload: &[u8]) -> io::Result<()> {
    writer.write_all(&encode_header(opcode, payload.len())?)?;
    writer.write_all(payload)
}

fn encode_header(opcode: u8, length: usize) -> io::Result<[u8; HEADER_SIZE]> {
    if length > MAX_PAYLOAD {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "MSE1 payload exceeds 64 KiB",
        ));
    }
    let mut header = [0; HEADER_SIZE];
    header[..4].copy_from_slice(MAGIC);
    header[4] = VERSION;
    header[5] = opcode;
    header[8..].copy_from_slice(&(length as u32).to_be_bytes());
    Ok(header)
}

/// Reads the same framing as [`read_frame`] on an async transport.
///
/// # Errors
/// Returns an error for partial, invalid or unreadable frames.
#[cfg(feature = "native-engine")]
pub async fn read_async(
    reader: &mut (impl tokio::io::AsyncRead + Unpin),
) -> io::Result<Option<Frame>> {
    use tokio::io::AsyncReadExt;

    let mut header = [0; HEADER_SIZE];
    if reader.read(&mut header[..1]).await? == 0 {
        return Ok(None);
    }
    reader.read_exact(&mut header[1..]).await?;
    let (opcode, length) = decode_header(&header)?;
    let mut payload = Zeroizing::new(vec![0; length]);
    reader.read_exact(&mut payload).await?;
    Ok(Some(Frame {
        opcode,
        payload: std::mem::take(&mut *payload),
    }))
}

/// Writes the same framing as [`write_frame`] on an async transport.
///
/// # Errors
/// Returns an error for oversized frames or if writing fails.
#[cfg(feature = "native-engine")]
pub async fn write_async(
    writer: &mut (impl tokio::io::AsyncWrite + Unpin),
    opcode: u8,
    payload: &[u8],
) -> io::Result<()> {
    use tokio::io::AsyncWriteExt;

    writer
        .write_all(&encode_header(opcode, payload.len())?)
        .await?;
    writer.write_all(payload).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_legacy_request_chunk_and_empty_eos_bytes() {
        let chunk = b"MSE1\x01\x02\0\0\0\0\0\x03abc";
        let eos = b"MSE1\x01\x03\0\0\0\0\0\0";
        let mut encoded = Vec::new();
        write_frame(&mut encoded, 2, b"abc").unwrap();
        write_frame(&mut encoded, 3, &[]).unwrap();
        assert_eq!(encoded, [chunk.as_slice(), eos.as_slice()].concat());
        let mut wire = encoded.as_slice();
        assert_eq!(
            read_frame(&mut wire).unwrap(),
            Some(Frame {
                opcode: 2,
                payload: b"abc".to_vec()
            })
        );
        assert_eq!(
            read_frame(&mut wire).unwrap(),
            Some(Frame {
                opcode: 3,
                payload: Vec::new()
            })
        );
        assert_eq!(read_frame(&mut wire).unwrap(), None);
    }

    #[test]
    fn maximum_legacy_payload_is_representable_in_the_length_field() {
        let payload = vec![b'x'; MAX_PAYLOAD];
        let mut encoded = Vec::new();
        write_frame(&mut encoded, 2, &payload).unwrap();
        assert_eq!(&encoded[8..12], &[0, 1, 0, 0]);
        assert_eq!(
            read_frame(&mut encoded.as_slice())
                .unwrap()
                .unwrap()
                .payload,
            payload
        );
    }

    #[test]
    fn eof_after_a_frame_has_started_is_an_error() {
        let frame = b"MSE1\x01\x02\0\0\0\0\0\x03abc";
        for mut partial in [
            &frame[..1],
            &frame[..HEADER_SIZE],
            &frame[..frame.len() - 1],
        ] {
            assert_eq!(
                read_frame(&mut partial).unwrap_err().kind(),
                io::ErrorKind::UnexpectedEof
            );
        }
    }
}
