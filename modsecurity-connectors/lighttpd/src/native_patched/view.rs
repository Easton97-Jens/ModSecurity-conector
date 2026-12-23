// SPDX-License-Identifier: Apache-2.0
//! Synchronous views of selected-SDK buffers; no host borrow is retained.

use super::ffi;
use modsecurity_core::{
    headers::Header,
    request::{Endpoint, Request},
    resource_limits::{self, ResourceLimits},
};
use std::{fs::File, os::fd::AsRawFd, os::unix::ffi::OsStrExt, slice, str};
use zeroize::Zeroizing;

/// The caller lends a live selected-SDK buffer and its allocation for this
/// borrow. A zero capacity is also used by the SDK's immutable constant tables.
pub(super) unsafe fn buffer(value: &ffi::buffer, maximum: usize) -> Result<&[u8], ()> {
    if value.used == 0 {
        return Ok(&[]);
    }
    let used = value.used as usize;
    if value.ptr.is_null()
        || (value.size != 0 && value.used > value.size)
        || used > isize::MAX as usize
        || used - 1 > maximum
    {
        return Err(());
    }
    // SAFETY: the callback's host buffer contract supplies `used` live bytes;
    // the checked range includes the SDK's trailing NUL, which is not content.
    let data = unsafe { slice::from_raw_parts(value.ptr.cast::<u8>(), used) };
    if data.last() != Some(&0) {
        return Err(());
    }
    Ok(&data[..used - 1])
}

/// The caller lends the array and each native data_string allocation for this
/// entire operation. Counts and byte budgets are checked before allocation.
pub(super) unsafe fn headers<'a>(
    source: &'a ffi::array,
    limits: &ResourceLimits,
) -> Result<Vec<Header<'a>>, ()> {
    if !resource_limits::validate(Some(limits))
        || source.used > source.size
        || source.used as usize > limits.max_header_count
        || (source.used != 0 && source.data.is_null())
    {
        return Err(());
    }
    let mut result = Vec::new();
    result
        .try_reserve_exact(source.used as usize)
        .map_err(|_| ())?;
    let mut total = 0usize;
    for index in 0..source.used as usize {
        // SAFETY: the SDK owns a live `used`-entry pointer array; no call into
        // the host or mutation of that array occurs while this borrow lives.
        let entry = unsafe { *source.data.add(index) };
        if entry.is_null() || unsafe { (*entry).type_ } != ffi::data_type_t_TYPE_STRING {
            return Err(());
        }
        // SAFETY: the selected SDK's checked tag identifies data_string.
        let entry = unsafe { &*entry.cast::<ffi::data_string>() };
        let name = unsafe { buffer(&entry.key, limits.max_header_name_size) }?;
        let value = unsafe { buffer(&entry.value, limits.max_header_value_size) }?;
        total = total
            .checked_add(name.len())
            .and_then(|n| n.checked_add(value.len()))
            .filter(|&n| n <= limits.max_total_header_bytes)
            .ok_or(())?;
        result.push(Header {
            name,
            value: Some(value),
        });
    }
    if !resource_limits::headers_ok(&result, Some(limits)) {
        return Err(());
    }
    Ok(result)
}

/// All pointers and method/version tables belong to the selected host. The
/// returned request is bounded by the request/header borrow, never a lifetime
/// extension of a request or a deferred callback argument.
pub(super) unsafe fn request<'a>(
    native: &'a ffi::request_st,
    headers: &'a [Header<'a>],
) -> Result<Request<'a>, ()> {
    let method = unsafe { ffi::http_method_buf(native.http_method).as_ref() }.ok_or(())?;
    let version = unsafe { ffi::http_version_buf(native.http_version).as_ref() }.ok_or(())?;
    let method = str::from_utf8(unsafe { buffer(method, 64) }?).map_err(|_| ())?;
    let version = unsafe { buffer(version, 16) }?;
    let target = unsafe { buffer(&native.target, isize::MAX as usize) }?;
    let hostname = match unsafe { native.http_host.as_ref() } {
        Some(value) => Some(unsafe { buffer(value, 8192) }?),
        None => None,
    };
    let client = match unsafe { native.dst_addr_buf.as_ref() } {
        Some(value) => Some(str::from_utf8(unsafe { buffer(value, 128) }?).map_err(|_| ())?),
        None => None,
    };
    let server = match unsafe { native.server_name.as_ref() } {
        Some(value) => Some(str::from_utf8(unsafe { buffer(value, 8192) }?).map_err(|_| ())?),
        None => None,
    };
    let client_port = if native.dst_addr.is_null() {
        0
    } else {
        i32::from(unsafe { ffi::sock_addr_get_port(native.dst_addr.cast()) })
    };
    let listener = match unsafe { native.con.as_ref() } {
        Some(connection) => match unsafe { connection.srv_socket.as_ref() } {
            Some(socket) => i32::from(unsafe { ffi::sock_addr_get_port(&socket.addr) }),
            None => 0,
        },
        None => 0,
    };
    Ok(Request {
        method: Some(method),
        uri: Some(target),
        http_version: Some(version),
        hostname,
        client: Endpoint {
            address: client,
            port: client_port,
        },
        server: Endpoint {
            address: server,
            port: listener,
        },
        headers,
        ..Request::new()
    })
}

/// Visit only the synchronously lent logical queue range. The consumer may not
/// retain slices; memory and file positions remain entirely owned by lighttpd.
pub(super) unsafe fn body_range(
    queue: &ffi::chunkqueue,
    mut offset: i64,
    mut length: i64,
    mut consume: impl FnMut(&[u8]) -> Result<(), ()>,
) -> Result<(), ()> {
    if offset < 0 || length < 0 || offset.checked_add(length).is_none() {
        return Err(());
    }
    let mut pointer = queue.first;
    while length > 0 {
        // SAFETY: a selected-SDK callback lends the live, acyclic chunk list
        // for its current range. The consumer never mutates or reenters it.
        let chunk = unsafe { pointer.as_ref() }.ok_or(())?;
        let memory = match chunk.type_ {
            ffi::chunk_MEM_CHUNK => {
                let memory = unsafe { chunk.mem.as_ref() }.ok_or(())?;
                Some(unsafe { buffer(memory, isize::MAX as usize) }?)
            }
            ffi::chunk_FILE_CHUNK => None,
            _ => return Err(()),
        };
        let end = match memory {
            Some(data) => i64::try_from(data.len()).map_err(|_| ())?,
            None => chunk.file.length,
        };
        let available = end
            .checked_sub(chunk.offset)
            .filter(|n| *n >= 0)
            .ok_or(())?;
        if offset < available {
            let take = length.min(available - offset);
            let start = chunk
                .offset
                .checked_add(offset)
                .filter(|n| *n >= 0)
                .ok_or(())?;
            if let Some(data) = memory {
                let start = usize::try_from(start).map_err(|_| ())?;
                let stop = start
                    .checked_add(usize::try_from(take).map_err(|_| ())?)
                    .ok_or(())?;
                consume(data.get(start..stop).ok_or(())?)?;
            } else {
                unsafe { file_range(chunk, start, take, &mut consume) }?;
            }
            length -= take;
            offset = 0;
        } else {
            offset -= available;
        }
        pointer = chunk.next;
    }
    Ok(())
}

unsafe fn file_range(
    chunk: &ffi::chunk,
    mut offset: i64,
    mut length: i64,
    consume: &mut impl FnMut(&[u8]) -> Result<(), ()>,
) -> Result<(), ()> {
    let opened = if chunk.file.fd < 0 {
        let name = unsafe { chunk.mem.as_ref() }.ok_or(())?;
        let name = unsafe { buffer(name, 4096) }?;
        Some(File::open(std::ffi::OsStr::from_bytes(name)).map_err(|_| ())?)
    } else {
        None
    };
    let descriptor = opened.as_ref().map_or(chunk.file.fd, AsRawFd::as_raw_fd);
    let mut scratch = Zeroizing::new([0u8; 16384]);
    while length > 0 {
        let count = usize::try_from(length.min(scratch.len() as i64)).map_err(|_| ())?;
        // SAFETY: the selected host's open file descriptor (or the owned
        // temporary File) remains live; the scratch allocation bounds count.
        let read = unsafe { libc::pread(descriptor, scratch.as_mut_ptr().cast(), count, offset) };
        if read < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
            continue;
        }
        let read = usize::try_from(read)
            .ok()
            .filter(|n| *n > 0 && *n <= count)
            .ok_or(())?;
        consume(&scratch[..read])?;
        offset = offset.checked_add(read as i64).ok_or(())?;
        length -= read as i64;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs::OpenOptions,
        io::{Seek, SeekFrom, Write},
        os::unix::fs::OpenOptionsExt,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn constant(bytes: &[u8]) -> ffi::buffer {
        assert_eq!(bytes.last(), Some(&0));
        ffi::buffer {
            ptr: bytes.as_ptr().cast_mut().cast(),
            used: u32::try_from(bytes.len()).unwrap(),
            size: 0,
        }
    }

    #[test]
    fn immutable_sdk_buffer_has_no_owned_capacity_and_excludes_only_its_terminator() {
        let native = constant(b"a\0b\0");
        // SAFETY: this test lends its live immutable byte array only to reads.
        assert_eq!(unsafe { buffer(&native, 3) }, Ok(b"a\0b".as_slice()));
        assert!(unsafe { buffer(&native, 2) }.is_err());
        assert_eq!(
            unsafe { buffer(&ffi::buffer::default(), 0) },
            Ok(b"".as_slice())
        );
    }

    #[test]
    fn generated_string_header_preserves_bytes_and_checks_budgets_before_borrow() {
        let mut entry = ffi::data_string {
            key: constant(b"X-Case\0"),
            value: constant(b"a\0b\0"),
            type_: ffi::data_type_t_TYPE_STRING,
            ..ffi::data_string::default()
        };
        let mut entries = [&mut entry as *mut ffi::data_string as *mut ffi::data_unset];
        let native = ffi::array {
            data: entries.as_mut_ptr(),
            used: 1,
            size: 1,
            ..ffi::array::default()
        };
        let mut limits = ResourceLimits::new();
        // SAFETY: generated native structs and the complete tagged string
        // allocation remain live and immutable throughout each bounded read.
        let mapped = unsafe { headers(&native, &limits) }.unwrap();
        assert_eq!(
            mapped,
            [Header {
                name: b"X-Case",
                value: Some(b"a\0b")
            }]
        );
        limits.max_total_header_bytes = 8;
        assert!(unsafe { headers(&native, &limits) }.is_err());
        let excessive = ffi::array {
            used: 257,
            size: 257,
            ..ffi::array::default()
        };
        assert!(unsafe { headers(&excessive, &ResourceLimits::new()) }.is_err());
    }

    #[test]
    fn borrowed_memory_range_observes_consumed_offset_and_does_not_move_the_queue() {
        let mut first_buffer = constant(b"012345\0");
        let mut second_buffer = constant(b"6789\0");
        let mut second = ffi::chunk {
            type_: ffi::chunk_MEM_CHUNK,
            mem: &mut second_buffer,
            ..ffi::chunk::default()
        };
        let mut first = ffi::chunk {
            type_: ffi::chunk_MEM_CHUNK,
            mem: &mut first_buffer,
            offset: 2,
            next: &mut second,
            ..ffi::chunk::default()
        };
        let queue = ffi::chunkqueue {
            first: &mut first,
            last: &mut second,
            ..ffi::chunkqueue::default()
        };
        let mut result = Vec::new();
        // SAFETY: both generated memory chunks and their buffers remain live;
        // the synchronous consumer copies each borrowed slice before return.
        unsafe {
            body_range(&queue, 1, 5, |bytes| {
                result.extend_from_slice(bytes);
                Ok(())
            })
        }
        .unwrap();
        assert_eq!(result, b"34567");
        assert_eq!(first.offset, 2);
        assert_eq!(second.offset, 0);
        assert_eq!(queue.first, &mut first as *mut _);
        assert!(unsafe { body_range(&queue, 0, 9, |_| Ok(())) }.is_err());
    }

    #[test]
    fn file_range_preserves_the_native_file_cursor() {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "lighttpd-native-file-{}-{suffix}",
            std::process::id()
        ));
        let mut file = OpenOptions::new()
            .create_new(true)
            .read(true)
            .write(true)
            .mode(0o600)
            .open(&path)
            .unwrap();
        file.write_all(b"0123456789").unwrap();
        file.seek(SeekFrom::Start(3)).unwrap();
        let mut chunk = ffi::chunk {
            type_: ffi::chunk_FILE_CHUNK,
            offset: 2,
            file: ffi::chunk__bindgen_ty_1 {
                fd: file.as_raw_fd(),
                length: 10,
                ..ffi::chunk__bindgen_ty_1::default()
            },
            ..ffi::chunk::default()
        };
        let queue = ffi::chunkqueue {
            first: &mut chunk,
            last: &mut chunk,
            ..ffi::chunkqueue::default()
        };
        let mut result = Vec::new();
        // SAFETY: the live file owns this native descriptor for the whole call;
        // no host queue mutation or deferred byte access is performed.
        let visited = unsafe {
            body_range(&queue, 1, 5, |bytes| {
                result.extend_from_slice(bytes);
                Ok(())
            })
        };
        let position = file.stream_position().unwrap();
        drop(file);
        std::fs::remove_file(path).unwrap();
        visited.unwrap();
        assert_eq!(result, b"34567");
        assert_eq!(position, 3);
    }
}
