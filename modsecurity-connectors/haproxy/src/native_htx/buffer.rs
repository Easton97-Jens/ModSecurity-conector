// SPDX-License-Identifier: Apache-2.0
//! Bounded borrowed views of the selected HAProxy HTX interface.
//!
//! Offsets and record sizes come from generated declarations. No host buffer
//! borrow survives a callback or a call that can alter the stream.

use super::ffi;
use modsecurity_core::{headers::Header, limits::MAX_HEADER_COUNT};
use std::mem::{offset_of, size_of};

pub(super) struct View<'a> {
    blocks: &'a [u8],
    head: usize,
    tail: usize,
    first: Option<usize>,
}

struct Block<'a> {
    kind: u32,
    info: u32,
    data: &'a [u8],
}

pub(super) struct Head<'a> {
    pub(super) status: u16,
    pub(super) version: &'a [u8],
    pub(super) headers: Vec<Header<'a>>,
}

#[cfg(any(test, feature = "native-engine"))]
pub(super) struct RequestHead<'a> {
    pub(super) method: &'a str,
    pub(super) uri: &'a [u8],
    pub(super) version: &'a [u8],
    pub(super) headers: Vec<Header<'a>>,
}

fn word(bytes: &[u8], offset: usize) -> Result<u32, ()> {
    let value = bytes
        .get(offset..offset.checked_add(4).ok_or(())?)
        .ok_or(())?;
    Ok(u32::from_ne_bytes(value.try_into().map_err(|_| ())?))
}

impl<'a> View<'a> {
    pub(super) fn from_bytes(bytes: &'a [u8]) -> Result<Self, ()> {
        let base = offset_of!(ffi::htx, blocks);
        let size = word(bytes, offset_of!(ffi::htx, size))? as usize;
        let flags = word(bytes, offset_of!(ffi::htx, flags))?;
        if flags & (ffi::HTX_FL_PARSING_ERROR | ffi::HTX_FL_PROCESSING_ERROR) != 0 {
            return Err(());
        }
        let head = word(bytes, offset_of!(ffi::htx, head))? as i32;
        let tail = word(bytes, offset_of!(ffi::htx, tail))? as i32;
        let first = word(bytes, offset_of!(ffi::htx, first))? as i32;
        if head < 0 || tail < head {
            return Err(());
        }
        let blocks = bytes
            .get(base..base.checked_add(size).ok_or(())?)
            .ok_or(())?;
        let count = (tail as usize).checked_add(1).ok_or(())?;
        if count.checked_mul(size_of::<ffi::htx_blk>()).ok_or(())? > size {
            return Err(());
        }
        Ok(Self {
            blocks,
            head: head as usize,
            tail: tail as usize,
            first: (first >= head && first <= tail).then_some(first as usize),
        })
    }

    /// SAFETY: the live HAProxy callback owns this message and its current
    /// channel allocation for the returned borrow's entire lifetime.
    pub(super) unsafe fn from_message(message: &'a ffi::http_msg) -> Result<Self, ()> {
        let channel = unsafe { message.chn.as_ref() }.ok_or(())?;
        let buffer = &channel.buf;
        // The native HTX representation occupies the entire buffer, with no
        // circular-buffer head. Empty/uninitialized buffers have no headers.
        if buffer.area.is_null()
            || buffer.head != 0
            || buffer.data == 0
            || buffer.size < size_of::<ffi::htx>()
            || buffer.size > 16 * 1024 * 1024
        {
            return Err(());
        }
        let bytes = unsafe { std::slice::from_raw_parts(buffer.area.cast::<u8>(), buffer.size) };
        Self::from_bytes(bytes)
    }

    fn block(&self, pos: usize) -> Result<Block<'a>, ()> {
        let record_size = size_of::<ffi::htx_blk>();
        let start = self
            .blocks
            .len()
            .checked_sub((pos + 1).checked_mul(record_size).ok_or(())?)
            .ok_or(())?;
        let record = self.blocks.get(start..start + record_size).ok_or(())?;
        let info = word(record, offset_of!(ffi::htx_blk, info))?;
        let kind = info >> 28;
        if kind == ffi::htx_blk_type_HTX_BLK_UNUSED {
            return Ok(Block {
                kind,
                info,
                data: &[],
            });
        }
        let len = match kind {
            ffi::htx_blk_type_HTX_BLK_HDR | ffi::htx_blk_type_HTX_BLK_TLR => {
                (info & 0xff) + ((info >> 8) & 0xfffff)
            }
            _ => info & 0x0fff_ffff,
        } as usize;
        let addr = word(record, offset_of!(ffi::htx_blk, addr))? as usize;
        let end = addr.checked_add(len).ok_or(())?;
        let metadata_start = self.blocks.len() - (self.tail + 1) * record_size;
        if end > metadata_start {
            return Err(());
        }
        let data = self.blocks.get(addr..end).ok_or(())?;
        Ok(Block { kind, info, data })
    }

    pub(super) fn request_is_http1(&self) -> Result<bool, ()> {
        for pos in self.first.ok_or(())?..=self.tail {
            let block = self.block(pos)?;
            if block.kind == ffi::htx_blk_type_HTX_BLK_UNUSED {
                continue;
            }
            if block.kind != ffi::htx_blk_type_HTX_BLK_REQ_SL {
                return Err(());
            }
            let lengths = offset_of!(ffi::htx_sl, len);
            let first = word(block.data, lengths)? as usize;
            let second = word(block.data, lengths + 4)? as usize;
            let third = word(block.data, lengths + 8)? as usize;
            let start = offset_of!(ffi::htx_sl, l)
                .checked_add(first)
                .and_then(|v| v.checked_add(second))
                .ok_or(())?;
            let version = block
                .data
                .get(start..start.checked_add(third).ok_or(())?)
                .ok_or(())?;
            return Ok(matches!(version, b"HTTP/1.0" | b"HTTP/1.1"));
        }
        Err(())
    }

    #[cfg(any(test, feature = "native-engine"))]
    pub(super) fn request_head(&self) -> Result<RequestHead<'a>, ()> {
        let mut line = None;
        let mut headers = Vec::new();
        for pos in self.first.ok_or(())?..=self.tail {
            let block = self.block(pos)?;
            match block.kind {
                ffi::htx_blk_type_HTX_BLK_UNUSED => {}
                ffi::htx_blk_type_HTX_BLK_REQ_SL if line.is_none() && headers.is_empty() => {
                    let lengths = offset_of!(ffi::htx_sl, len);
                    let text = offset_of!(ffi::htx_sl, l);
                    let method_end = text
                        .checked_add(word(block.data, lengths)? as usize)
                        .ok_or(())?;
                    let uri_end = method_end
                        .checked_add(word(block.data, lengths + 4)? as usize)
                        .ok_or(())?;
                    let end = uri_end
                        .checked_add(word(block.data, lengths + 8)? as usize)
                        .ok_or(())?;
                    if method_end == text
                        || uri_end == method_end
                        || end == uri_end
                        || end != block.data.len()
                    {
                        return Err(());
                    }
                    let method = std::str::from_utf8(block.data.get(text..method_end).ok_or(())?)
                        .map_err(|_| ())?;
                    line = Some((
                        method,
                        block.data.get(method_end..uri_end).ok_or(())?,
                        block.data.get(uri_end..end).ok_or(())?,
                    ));
                }
                ffi::htx_blk_type_HTX_BLK_HDR
                    if line.is_some() && headers.len() < MAX_HEADER_COUNT =>
                {
                    let name_len = (block.info & 0xff) as usize;
                    if name_len == 0 {
                        return Err(());
                    }
                    headers.push(Header {
                        name: &block.data[..name_len],
                        value: Some(&block.data[name_len..]),
                    });
                }
                ffi::htx_blk_type_HTX_BLK_EOH => {
                    let (method, uri, version) = line.ok_or(())?;
                    return Ok(RequestHead {
                        method,
                        uri,
                        version,
                        headers,
                    });
                }
                _ => return Err(()),
            }
        }
        Err(())
    }

    pub(super) fn response_head(&self) -> Result<Head<'a>, ()> {
        let mut line = None;
        let mut headers = Vec::new();
        // HAProxy's active start line is `first`. Earlier informational
        // messages can remain at `head` in the same outgoing HTX buffer.
        for pos in self.first.ok_or(())?..=self.tail {
            let block = self.block(pos)?;
            match block.kind {
                ffi::htx_blk_type_HTX_BLK_UNUSED => {}
                ffi::htx_blk_type_HTX_BLK_RES_SL if line.is_none() && headers.is_empty() => {
                    let offset = offset_of!(ffi::htx_sl, info);
                    let status = u16::from_ne_bytes(
                        block
                            .data
                            .get(offset..offset + 2)
                            .ok_or(())?
                            .try_into()
                            .map_err(|_| ())?,
                    );
                    let text = offset_of!(ffi::htx_sl, l);
                    let lengths = offset_of!(ffi::htx_sl, len);
                    let first = word(block.data, lengths)? as usize;
                    let second = word(block.data, lengths + 4)? as usize;
                    let third = word(block.data, lengths + 8)? as usize;
                    let total = first
                        .checked_add(second)
                        .and_then(|v| v.checked_add(third))
                        .and_then(|v| v.checked_add(text))
                        .ok_or(())?;
                    if total != block.data.len() || !(100..=599).contains(&status) {
                        return Err(());
                    }
                    line = Some((status, block.data.get(text..text + first).ok_or(())?));
                }
                ffi::htx_blk_type_HTX_BLK_HDR
                    if line.is_some() && headers.len() < MAX_HEADER_COUNT =>
                {
                    let name_len = (block.info & 0xff) as usize;
                    if name_len == 0 {
                        return Err(());
                    }
                    headers.push(Header {
                        name: &block.data[..name_len],
                        value: Some(&block.data[name_len..]),
                    });
                }
                ffi::htx_blk_type_HTX_BLK_EOH => {
                    let (status, version) = line.ok_or(())?;
                    return Ok(Head {
                        status,
                        version,
                        headers,
                    });
                }
                _ => return Err(()),
            }
        }
        Err(())
    }

    /// Callback offsets count every HTX block's logical size, including
    /// markers. Only DATA bytes enter the existing Core body client.
    pub(super) fn payload(
        &self,
        offset: u32,
        length: u32,
        mut append: impl FnMut(&[u8]) -> Result<(), ()>,
    ) -> Result<(), ()> {
        let mut skip = offset as usize;
        let mut remaining = length as usize;
        for pos in self.head..=self.tail {
            if remaining == 0 {
                break;
            }
            let block = self.block(pos)?;
            if block.kind == ffi::htx_blk_type_HTX_BLK_UNUSED {
                continue;
            }
            if skip >= block.data.len() {
                skip -= block.data.len();
                continue;
            }
            let available = (block.data.len() - skip).min(remaining);
            if block.kind == ffi::htx_blk_type_HTX_BLK_DATA {
                append(&block.data[skip..skip + available])?;
            } else if skip != 0 || available != block.data.len() {
                return Err(());
            }
            remaining -= available;
            skip = 0;
        }
        if remaining == 0 {
            Ok(())
        } else {
            Err(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set_word(bytes: &mut [u8], offset: usize, value: u32) {
        bytes[offset..offset + 4].copy_from_slice(&value.to_ne_bytes());
    }

    fn fixture() -> Vec<u8> {
        let base = offset_of!(ffi::htx, blocks);
        let mut bytes = vec![0; base + 256];
        set_word(&mut bytes, offset_of!(ffi::htx, size), 256);
        set_word(&mut bytes, offset_of!(ffi::htx, head), 0);
        set_word(&mut bytes, offset_of!(ffi::htx, tail), 3);
        // DATA / UNUSED / DATA / EOT: offsets count the marker, never the
        // stale unused entry. Deliberately separate payload addresses.
        for (pos, kind, value, addr) in [
            (0, ffi::htx_blk_type_HTX_BLK_DATA, b"abc".as_slice(), 0),
            (1, ffi::htx_blk_type_HTX_BLK_UNUSED, b"".as_slice(), 0),
            (2, ffi::htx_blk_type_HTX_BLK_DATA, b"defg".as_slice(), 16),
            (3, ffi::htx_blk_type_HTX_BLK_EOT, b"x".as_slice(), 32),
        ] {
            let record = base + 256 - (pos + 1) * size_of::<ffi::htx_blk>();
            set_word(
                &mut bytes,
                record + offset_of!(ffi::htx_blk, info),
                (kind << 28) | value.len() as u32,
            );
            set_word(
                &mut bytes,
                record + offset_of!(ffi::htx_blk, addr),
                addr as u32,
            );
            bytes[base + addr..base + addr + value.len()].copy_from_slice(value);
        }
        bytes
    }

    fn request_fixture() -> Vec<u8> {
        let base = offset_of!(ffi::htx, blocks);
        let mut bytes = vec![0; base + 512];
        set_word(&mut bytes, offset_of!(ffi::htx, size), 512);
        set_word(&mut bytes, offset_of!(ffi::htx, head), 0);
        set_word(&mut bytes, offset_of!(ffi::htx, tail), 2);
        set_word(&mut bytes, offset_of!(ffi::htx, first), 0);
        let mut text = offset_of!(ffi::htx_sl, l);
        for (index, value) in [b"POST".as_slice(), b"/submit?q=1", b"HTTP/1.1"]
            .into_iter()
            .enumerate()
        {
            set_word(
                &mut bytes,
                base + offset_of!(ffi::htx_sl, len) + index * 4,
                value.len() as u32,
            );
            bytes[base + text..base + text + value.len()].copy_from_slice(value);
            text += value.len();
        }
        bytes[base + 128..base + 144].copy_from_slice(b"hostexample.test");
        for (pos, kind, info, addr) in [
            (0, ffi::htx_blk_type_HTX_BLK_REQ_SL, text as u32, 0),
            (1, ffi::htx_blk_type_HTX_BLK_HDR, 4 | (12 << 8), 128),
            (2, ffi::htx_blk_type_HTX_BLK_EOH, 1, 192),
        ] {
            let record = base + 512 - (pos + 1) * size_of::<ffi::htx_blk>();
            set_word(
                &mut bytes,
                record + offset_of!(ffi::htx_blk, info),
                (kind << 28) | info,
            );
            set_word(&mut bytes, record + offset_of!(ffi::htx_blk, addr), addr);
        }
        bytes
    }

    #[test]
    fn borrows_current_native_request_method_raw_uri_version_and_headers() {
        let bytes = request_fixture();
        let head = View::from_bytes(&bytes).unwrap().request_head().unwrap();
        assert_eq!(head.method, "POST");
        assert_eq!(head.uri, b"/submit?q=1");
        assert_eq!(head.version, b"HTTP/1.1");
        assert_eq!(head.headers.len(), 1);
        assert_eq!(head.headers[0].name, b"host");
        assert_eq!(head.headers[0].value, Some(b"example.test".as_slice()));
    }

    #[test]
    fn refuses_request_start_line_lengths_outside_its_native_record() {
        let mut bytes = request_fixture();
        let base = offset_of!(ffi::htx, blocks);
        set_word(&mut bytes, base + offset_of!(ffi::htx_sl, len), u32::MAX);
        assert!(View::from_bytes(&bytes).unwrap().request_head().is_err());
        let mut bytes = request_fixture();
        set_word(&mut bytes, offset_of!(ffi::htx, first), u32::MAX);
        assert!(View::from_bytes(&bytes).unwrap().request_head().is_err());
    }

    #[test]
    fn clips_callback_ranges_and_skips_markers_without_replaying_data() {
        let bytes = fixture();
        let view = View::from_bytes(&bytes).unwrap();
        let mut seen = Vec::new();
        for (offset, length) in [(0, 2), (2, 4), (6, 2)] {
            view.payload(offset, length, |data| {
                seen.extend_from_slice(data);
                Ok(())
            })
            .unwrap();
        }
        assert_eq!(seen, b"abcdefg");
        assert!(view.payload(6, 3, |_| Ok(())).is_err());
        assert!(view.payload(100, 1, |_| Ok(())).is_err());
    }

    #[test]
    fn rejects_native_error_and_record_payload_outside_allocation() {
        let mut bytes = fixture();
        set_word(
            &mut bytes,
            offset_of!(ffi::htx, flags),
            ffi::HTX_FL_PARSING_ERROR,
        );
        assert!(View::from_bytes(&bytes).is_err());
        set_word(&mut bytes, offset_of!(ffi::htx, flags), 0);
        let base = offset_of!(ffi::htx, blocks);
        let record = base + 256 - size_of::<ffi::htx_blk>();
        set_word(&mut bytes, record + offset_of!(ffi::htx_blk, addr), 255);
        let view = View::from_bytes(&bytes).unwrap();
        assert!(view.payload(0, 3, |_| Ok(())).is_err());
        bytes.truncate(base + 255);
        assert!(View::from_bytes(&bytes).is_err());
    }

    #[test]
    fn reads_current_final_headers_after_a_retained_informational_message() {
        let base = offset_of!(ffi::htx, blocks);
        let mut bytes = vec![0; base + 512];
        set_word(&mut bytes, offset_of!(ffi::htx, size), 512);
        set_word(&mut bytes, offset_of!(ffi::htx, head), 0);
        set_word(&mut bytes, offset_of!(ffi::htx, tail), 3);
        set_word(&mut bytes, offset_of!(ffi::htx, first), 2);
        for (pos, status) in [(0usize, 100u16), (2usize, 200u16)] {
            let address = pos * 64;
            let text = offset_of!(ffi::htx_sl, l);
            let length = text + 8 + 3 + 2;
            let line = base + address;
            let code = status.to_string();
            let offset = line + offset_of!(ffi::htx_sl, info);
            bytes[offset..offset + 2].copy_from_slice(&status.to_ne_bytes());
            for (index, size) in [8, 3, 2].into_iter().enumerate() {
                set_word(
                    &mut bytes,
                    line + offset_of!(ffi::htx_sl, len) + index * 4,
                    size,
                );
            }
            bytes[line + text..line + text + 8].copy_from_slice(b"HTTP/1.1");
            bytes[line + text + 8..line + text + 11].copy_from_slice(code.as_bytes());
            bytes[line + text + 11..line + text + 13].copy_from_slice(b"OK");
            let record = base + 512 - (pos + 1) * size_of::<ffi::htx_blk>();
            set_word(
                &mut bytes,
                record + offset_of!(ffi::htx_blk, info),
                (ffi::htx_blk_type_HTX_BLK_RES_SL << 28) | length as u32,
            );
            set_word(
                &mut bytes,
                record + offset_of!(ffi::htx_blk, addr),
                address as u32,
            );
            let marker = base + 512 - (pos + 2) * size_of::<ffi::htx_blk>();
            set_word(
                &mut bytes,
                marker + offset_of!(ffi::htx_blk, info),
                (ffi::htx_blk_type_HTX_BLK_EOH << 28) | 1,
            );
            set_word(
                &mut bytes,
                marker + offset_of!(ffi::htx_blk, addr),
                (address + 63) as u32,
            );
        }
        let view = View::from_bytes(&bytes).unwrap();
        let head = view.response_head().unwrap();
        assert_eq!(head.status, 200);
        assert_eq!(head.version, b"HTTP/1.1");
        set_word(&mut bytes, offset_of!(ffi::htx, first), u32::MAX);
        assert!(View::from_bytes(&bytes).unwrap().response_head().is_err());
    }
}
