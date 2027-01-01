//! Bounded, cursor-independent inspection of the exact range later transferred.
use super::Fault;
use std::io;

pub const FILE_BLOCK: usize = 32768;

pub fn clamp_range(size: i64, offset: i64, length: i64) -> Result<i64, Fault> {
    if size < 0 || offset < 0 || length < 0 {
        return Err(Fault::Range);
    }
    Ok(length.min(size.saturating_sub(offset).max(0)))
}

/// No cursor seek, ownership transfer, zero padding, or fabricated EOF/EOS.
pub fn inspect_file(
    offset: i64,
    length: i64,
    mut read_at: impl FnMut(i64, &mut [u8]) -> io::Result<usize>,
    mut inspect: impl FnMut(&[u8]) -> Result<(), Fault>,
) -> Result<(), Fault> {
    if offset < 0 || length < 0 || offset.checked_add(length).is_none() {
        return Err(Fault::Range);
    }
    let mut at = offset;
    let end = offset + length;
    let mut block = [0u8; FILE_BLOCK];
    while at < end {
        let wanted = ((end - at) as u64).min(FILE_BLOCK as u64) as usize;
        let n = loop {
            match read_at(at, &mut block[..wanted]) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => return Err(Fault::Io),
                Ok(0) => return Err(Fault::Io),
                Ok(n) if n <= wanted => break n,
                Ok(_) => return Err(Fault::Io),
            }
        };
        inspect(&block[..n])?;
        at += n as i64;
    }
    Ok(())
}
