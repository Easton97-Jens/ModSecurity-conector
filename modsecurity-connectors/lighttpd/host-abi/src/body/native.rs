// SPDX-License-Identifier: Apache-2.0
//! Actual ABI2 body API replacements; native feature requires exact SDK bindings.
//! External lighttpd owns the request, queues, descriptors and original framing.
use super::{
    decoder::{self, Backend, State},
    ranges, Fault,
};
#[path = "abi.rs"]
mod ffi;
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashSet},
    ffi::{c_char, c_int, c_void, OsStr},
    fs::File,
    io,
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::ffi::OsStrExt,
    },
    panic::{catch_unwind, AssertUnwindSafe},
    ptr, slice,
};

unsafe extern "C" {
    pub(crate) fn __ltt_c_http_chunk_append_mem(
        r: *mut ffi::request_st,
        p: *const c_char,
        n: usize,
    ) -> c_int;
    pub(crate) fn __ltt_c_http_chunk_append_buffer(
        r: *mut ffi::request_st,
        b: *mut ffi::buffer,
    ) -> c_int;
    pub(crate) fn __ltt_c_http_chunk_append_file_fd(
        r: *mut ffi::request_st,
        name: *const ffi::buffer,
        fd: c_int,
        n: ffi::off_t,
    ) -> c_int;
    pub(crate) fn __ltt_c_http_chunk_append_file_ref(
        r: *mut ffi::request_st,
        sce: *mut ffi::stat_cache_entry,
    ) -> c_int;
    pub(crate) fn __ltt_c_http_chunk_append_file_fd_range(
        r: *mut ffi::request_st,
        name: *const ffi::buffer,
        fd: c_int,
        at: ffi::off_t,
        n: ffi::off_t,
    );
    pub(crate) fn __ltt_c_http_chunk_append_file_ref_range(
        r: *mut ffi::request_st,
        sce: *mut ffi::stat_cache_entry,
        at: ffi::off_t,
        n: ffi::off_t,
    );
    pub(crate) fn __ltt_c_http_chunk_transfer_cqlen(
        r: *mut ffi::request_st,
        src: *mut ffi::chunkqueue,
        n: usize,
    ) -> c_int;
    pub(crate) fn __ltt_c_http_chunk_close(r: *mut ffi::request_st);
    pub(crate) fn __ltt_c_http_chunk_decode_append_trailers(
        r: *mut ffi::request_st,
        p: *const c_char,
        n: u32,
        h: *mut ffi::buffer,
    ) -> c_int;
    fn chunk_file_pread(fd: c_int, out: *mut c_void, n: usize, at: ffi::off_t) -> isize;
    fn buffer_copy_string_len(b: *mut ffi::buffer, p: *const c_char, n: usize);
    fn plugins_call_handle_response_body(
        r: *mut ffi::request_st,
        p: *const u8,
        n: usize,
        at: ffi::off_t,
        eos: c_int,
    ) -> ffi::plugin_body_hook_result;

    /// REQUIRED shared Rust implementation, not a C shim or success stub.
    /// Code 1=hook/protocol, 2=I/O, 3=range/ABI, 4=panic. Must arrange genuine
    /// host error/abort and disable normal final framing. It must not replace
    /// an already handled policy response (which never calls this function).
    fn msconnector_lighttpd_host_body_error(r: *mut ffi::request_st, code: c_int);
}

// Original append_file_fd/ref may call their range entry point. Inspect once,
// then delegate the unchanged framing/queue/descriptor ownership work to C.
// No RefCell borrow survives a foreign call or a plugin callback.
thread_local! {
    static DELEGATING: RefCell<BTreeMap<usize, usize>> = const { RefCell::new(BTreeMap::new()) };
}
struct OriginalScope(usize);
impl OriginalScope {
    fn enter(r: *mut ffi::request_st) -> Self {
        DELEGATING.with(|all| {
            let mut all = all.borrow_mut();
            *all.entry(r as usize).or_default() += 1;
        });
        Self(r as usize)
    }
}
impl Drop for OriginalScope {
    fn drop(&mut self) {
        DELEGATING.with(|all| {
            let mut all = all.borrow_mut();
            if let Some(depth) = all.get_mut(&self.0) {
                *depth -= 1;
                if *depth == 0 {
                    all.remove(&self.0);
                }
            }
        });
    }
}
unsafe fn skip_inspection(r: *mut ffi::request_st) -> Result<bool, Fault> {
    if r.is_null() {
        return Err(Fault::Host);
    }
    Ok(
        DELEGATING.with(|all| all.borrow().contains_key(&(r as usize)))
            || unsafe {
                (*r).http_version > ffi::http_version_t_HTTP_VERSION_1_1
                    || (*r).resp_body_entity_hook_suppressed != 0
                    || (*r).resp_body_entity_hook_eos_sent != 0
            },
    )
}

/// Request lifetime is the synchronous host-call lifetime. No Rust reference to
/// request_st crosses the callback; a non-Continue result touches no old decoder.
unsafe fn inspect(r: *mut ffi::request_st, bytes: &[u8], eos: bool) -> Result<(), Fault> {
    if unsafe { skip_inspection(r)? } || (bytes.is_empty() && !eos) {
        return Ok(());
    }
    let before = unsafe { (*r).resp_body_entity_hook_next_offset };
    let after = before
        .checked_add(i64::try_from(bytes.len()).map_err(|_| Fault::Range)?)
        .filter(|value| before >= 0 && *value >= 0)
        .ok_or(Fault::Range)?;
    let data = if bytes.is_empty() {
        ptr::null()
    } else {
        bytes.as_ptr()
    };
    let result =
        unsafe { plugins_call_handle_response_body(r, data, bytes.len(), before, i32::from(eos)) };
    match result {
        0 => (),
        2 => return Err(Fault::Handled),
        _ => return Err(Fault::Hook),
    }
    // Continue may not reset this host request or mutate its lent ranges.
    if unsafe {
        (*r).resp_body_entity_hook_next_offset != before || (*r).resp_body_entity_hook_eos_sent != 0
    } {
        return Err(Fault::Host);
    }
    unsafe {
        (*r).resp_body_entity_hook_next_offset = after;
        if eos {
            (*r).resp_body_entity_hook_eos_sent = 1;
        }
    }
    Ok(())
}

unsafe fn bytes<'a>(p: *const u8, n: usize) -> Result<&'a [u8], Fault> {
    if n > isize::MAX as usize || (n != 0 && p.is_null()) {
        return Err(Fault::Range);
    }
    Ok(if n == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(p, n) }
    })
}
unsafe fn buffer_bytes<'a>(b: *const ffi::buffer) -> Result<&'a [u8], Fault> {
    if b.is_null() {
        return Err(Fault::Host);
    }
    let (p, used, size) = unsafe { ((*b).ptr, (*b).used, (*b).size) };
    if size != 0 && used > size {
        return Err(Fault::Range);
    }
    unsafe { bytes(p.cast(), used.saturating_sub(1) as usize) }
}
fn status(action: impl FnOnce() -> Result<(), Fault>) -> c_int {
    match catch_unwind(AssertUnwindSafe(action)) {
        Ok(Ok(())) => 0,
        _ => -1,
    }
}
unsafe fn fail_void(r: *mut ffi::request_st, action: impl FnOnce() -> Result<(), Fault>) {
    let code = match catch_unwind(AssertUnwindSafe(action)) {
        Ok(Ok(()) | Err(Fault::Handled)) => return,
        Ok(Err(Fault::Io)) => 2,
        Ok(Err(Fault::Range | Fault::Host | Fault::Overflow)) => 3,
        Ok(Err(_)) => 1,
        Err(_) => 4,
    };
    // Valid request_st is an incoming ABI precondition; no dereference here on
    // absent context. A real failure is never reported as a successful append.
    if !r.is_null() {
        unsafe {
            msconnector_lighttpd_host_body_error(r, code);
        }
    }
}
fn original_result(rc: c_int) -> Result<(), Fault> {
    if rc == 0 {
        Ok(())
    } else {
        Err(Fault::Io)
    }
}

/// Inspect and append a borrowed entity byte range.
///
/// # Safety
/// For `n > 0`, `r` must be a live mutable ABI-2 request on its host thread, and `p` must expose `n
/// <= isize::MAX` readable bytes until return. Callback code/data and SDK queues must stay valid. A
/// Continue callback must not reset `r`, retain or modify the lent range. Hold no Rust borrow
/// conflicting with callbacks or the matched external append delegate.
#[no_mangle]
pub unsafe extern "C" fn http_chunk_append_mem(
    r: *mut ffi::request_st,
    p: *const c_char,
    n: usize,
) -> c_int {
    status(|| unsafe {
        if n == 0 {
            return Ok(());
        }
        inspect(r, bytes(p.cast(), n)?, false)?;
        let _scope = OriginalScope::enter(r);
        original_result(__ltt_c_http_chunk_append_mem(r, p, n))
    })
}
/// Inspect an SDK buffer before the original append path.
///
/// # Safety
/// `b` may be null; otherwise it must be a live mutable SDK buffer with valid length/capacity and
/// backing bytes. Nonempty input requires a live request/queues on their host thread and live
/// callback code/data. Continue must not retain or mutate lent bytes. The delegate may
/// steal/reallocate the buffer storage; hold no Rust references into it across this call.
#[no_mangle]
pub unsafe extern "C" fn http_chunk_append_buffer(
    r: *mut ffi::request_st,
    b: *mut ffi::buffer,
) -> c_int {
    status(|| unsafe {
        // Stock explicitly accepts NULL as an empty buffer.
        if b.is_null() {
            return Ok(());
        }
        let data = buffer_bytes(b)?;
        if data.is_empty() {
            return Ok(());
        }
        inspect(r, data, false)?;
        let _scope = OriginalScope::enter(r);
        original_result(__ltt_c_http_chunk_append_buffer(r, b))
    })
}

/// File cursor and ownership are unchanged: chunk_file_pread, never read/seek.
unsafe fn inspect_fd(
    r: *mut ffi::request_st,
    name: *const ffi::buffer,
    fd: c_int,
    at: i64,
    n: i64,
) -> Result<(), Fault> {
    if unsafe { skip_inspection(r)? } {
        return Ok(());
    }
    let opened = if fd < 0 && n > 0 {
        let path = unsafe { buffer_bytes(name)? };
        if path.len() > 4096 || path.contains(&0) {
            return Err(Fault::Range);
        }
        Some(File::open(OsStr::from_bytes(path)).map_err(|_| Fault::Io)?)
    } else {
        None
    };
    let descriptor = opened.as_ref().map_or(fd, AsRawFd::as_raw_fd);
    ranges::inspect_file(
        at,
        n,
        |offset, block| {
            let read = unsafe {
                chunk_file_pread(descriptor, block.as_mut_ptr().cast(), block.len(), offset)
            };
            if read < 0 {
                Err(io::Error::last_os_error())
            } else {
                Ok(read as usize)
            }
        },
        |block| unsafe { inspect(r, block, false) },
    )
}

/// Inspect file data and transfer an owned descriptor to the SDK.
///
/// # Safety
/// `r`, its queues and the filename buffer `name` must be live SDK objects on their host thread. A
/// nonnegative `fd` must be an open readable exclusively owned descriptor: this call consumes it
/// even on inspection failure. Negative `fd` uses the named file. Keep file ranges and callback
/// code/data valid, with no Rust borrows conflicting with inspection or the delegate.
#[no_mangle]
pub unsafe extern "C" fn http_chunk_append_file_fd(
    r: *mut ffi::request_st,
    name: *const ffi::buffer,
    fd: c_int,
    n: ffi::off_t,
) -> c_int {
    status(|| unsafe {
        // Ownership enters this API even if inspection prevents queue transfer.
        let owned = (fd >= 0).then(|| OwnedFd::from_raw_fd(fd));
        inspect_fd(r, name, fd, 0, n)?;
        let _scope = OriginalScope::enter(r);
        // Every original path consumes fd (queue transfer or small-file close).
        if let Some(owned) = owned {
            std::mem::forget(owned);
        }
        original_result(__ltt_c_http_chunk_append_file_fd(r, name, fd, n))
    })
}
/// Inspect a stat-cache file before its SDK queue operation.
///
/// # Safety
/// `r` and `sce` must be live SDK objects on the host thread; the entry must have valid
/// filename/stat/descriptor fields for the same readable file. Keep the entry and file alive under
/// SDK rules for queued references. Callback code/data must stay valid and must not retain or
/// mutate lent ranges on Continue. Hold no Rust borrow conflicting with inspection or the delegate.
#[no_mangle]
pub unsafe extern "C" fn http_chunk_append_file_ref(
    r: *mut ffi::request_st,
    sce: *mut ffi::stat_cache_entry,
) -> c_int {
    status(|| unsafe {
        if sce.is_null() {
            return Err(Fault::Host);
        }
        let (name, fd, n) = (ptr::addr_of!((*sce).name), (*sce).fd, (*sce).st.st_size);
        inspect_fd(r, name, fd, 0, n)?;
        let _scope = OriginalScope::enter(r);
        original_result(__ltt_c_http_chunk_append_file_ref(r, sce))
    })
}
/// Inspect a file range and transfer its descriptor through the void API.
///
/// # Safety
/// `r`, its queues and `name` must be live SDK objects on their host thread. A nonnegative `fd`
/// must be open, readable and exclusively owned: it is consumed at entry, including failure paths.
/// Negative `fd` uses the filename buffer. Keep the file range and callback/failure-owner data
/// valid; callbacks must not invalidate lent state or conflict with Rust borrows.
#[no_mangle]
pub unsafe extern "C" fn http_chunk_append_file_fd_range(
    r: *mut ffi::request_st,
    name: *const ffi::buffer,
    fd: c_int,
    at: ffi::off_t,
    n: ffi::off_t,
) {
    unsafe {
        fail_void(r, || {
            let owned = (fd >= 0).then(|| OwnedFd::from_raw_fd(fd));
            inspect_fd(r, name, fd, at, n)?;
            let _scope = OriginalScope::enter(r);
            if let Some(owned) = owned {
                std::mem::forget(owned);
            }
            __ltt_c_http_chunk_append_file_fd_range(r, name, fd, at, n);
            Ok(())
        });
    }
}
/// Inspect the SDK-clamped range of a referenced stat-cache file.
///
/// # Safety
/// `r` and `sce` must be live SDK objects on the host thread with valid filename/stat/descriptor
/// fields. Keep the cache entry and file alive under SDK queue rules. Callback/failure-owner data
/// must remain valid; Continue must not retain or mutate lent ranges. The delegate may retain cache
/// references, so hold no Rust borrow conflicting with it.
#[no_mangle]
pub unsafe extern "C" fn http_chunk_append_file_ref_range(
    r: *mut ffi::request_st,
    sce: *mut ffi::stat_cache_entry,
    at: ffi::off_t,
    n: ffi::off_t,
) {
    unsafe {
        fail_void(r, || {
            if sce.is_null() {
                return Err(Fault::Host);
            }
            let (name, fd, size) = (ptr::addr_of!((*sce).name), (*sce).fd, (*sce).st.st_size);
            let actual = ranges::clamp_range(size, at, n)?;
            inspect_fd(r, name, fd, at, actual)?;
            let _scope = OriginalScope::enter(r);
            __ltt_c_http_chunk_append_file_ref_range(r, sce, at, n);
            Ok(())
        });
    }
}

unsafe fn inspect_queue(
    r: *mut ffi::request_st,
    src: *mut ffi::chunkqueue,
    n: usize,
) -> Result<(), Fault> {
    if unsafe { skip_inspection(r)? } {
        return Ok(());
    }
    if src.is_null() || n > i64::MAX as usize {
        return Err(Fault::Range);
    }
    // Source is a borrowed queue, distinct from the host output destination.
    if src == unsafe { ptr::addr_of_mut!((*r).write_queue) } {
        return Err(Fault::Range);
    }
    let mut remaining = n as i64;
    let mut node = unsafe { (*src).first };
    let mut visited = HashSet::new();
    while remaining > 0 {
        if node.is_null() || !visited.insert(node as usize) {
            return Err(Fault::Range);
        }
        // Copy scalar metadata before plugin callbacks. The callback contract
        // forbids mutating or retaining the lent queue/ranges on Continue.
        let (next, kind, mem, at, fd, file_end) = unsafe {
            (
                (*node).next,
                (*node).type_,
                (*node).mem,
                (*node).offset,
                (*node).file.fd,
                (*node).file.length,
            )
        };
        if at < 0 {
            return Err(Fault::Range);
        }
        match kind {
            ffi::chunk_MEM_CHUNK => {
                let data = unsafe { buffer_bytes(mem)? };
                let available = (data.len() as i64)
                    .checked_sub(at)
                    .filter(|n| *n >= 0)
                    .ok_or(Fault::Range)?;
                let take = remaining.min(available);
                unsafe {
                    inspect(r, &data[at as usize..(at + take) as usize], false)?;
                }
                remaining -= take;
            }
            ffi::chunk_FILE_CHUNK => {
                let available = file_end
                    .checked_sub(at)
                    .filter(|n| *n >= 0)
                    .ok_or(Fault::Range)?;
                let take = remaining.min(available);
                unsafe {
                    inspect_fd(r, mem, fd, at, take)?;
                }
                remaining -= take;
            }
            _ => return Err(Fault::Range),
        }
        node = next;
    }
    Ok(())
}
/// Inspect a borrowed queue range before the SDK transfers its chunks.
///
/// # Safety
/// For `n > 0`, `r` and `src` must be live mutable SDK objects on their host thread; `src` must
/// differ from `r.write_queue` and contain `n` valid bytes. Its nodes, backing bytes and file
/// descriptors must stay valid through callbacks. Callback code/data must be live; Continue must
/// not retain or mutate lent ranges. The delegate steals queue state: hold no conflicting Rust
/// references.
#[no_mangle]
pub unsafe extern "C" fn http_chunk_transfer_cqlen(
    r: *mut ffi::request_st,
    src: *mut ffi::chunkqueue,
    n: usize,
) -> c_int {
    status(|| unsafe {
        if n == 0 {
            return Ok(());
        }
        inspect_queue(r, src, n)?;
        let _scope = OriginalScope::enter(r);
        original_result(__ltt_c_http_chunk_transfer_cqlen(r, src, n))
    })
}

/// Raw encoded headers/trailers are appended without entity inspection or a
/// second transfer encoding layer. Restore flags on every Rust error/unwind.
struct FramingFlags {
    r: *mut ffi::request_st,
    send: c_char,
    suppressed: c_char,
}
impl FramingFlags {
    unsafe fn enter(r: *mut ffi::request_st, disable_te: bool) -> Result<Self, Fault> {
        if r.is_null() {
            return Err(Fault::Host);
        }
        let guard = Self {
            r,
            send: unsafe { (*r).resp_send_chunked },
            suppressed: unsafe { (*r).resp_body_entity_hook_suppressed },
        };
        unsafe {
            (*r).resp_body_entity_hook_suppressed = 1;
            if disable_te {
                (*r).resp_send_chunked = 0;
            }
        }
        Ok(guard)
    }
}
impl Drop for FramingFlags {
    fn drop(&mut self) {
        unsafe {
            (*self.r).resp_send_chunked = self.send;
            (*self.r).resp_body_entity_hook_suppressed = self.suppressed;
        }
    }
}

struct NativeDecoder {
    r: *mut ffi::request_st,
    input: *mut ffi::buffer,
    owner: *mut ffi::response_dechunk,
}
impl NativeDecoder {
    unsafe fn check(&self) -> Result<(), Fault> {
        if self.r.is_null() || self.owner.is_null() || unsafe { (*self.r).gw_dechunk != self.owner }
        {
            return Err(Fault::Host);
        }
        Ok(())
    }
    unsafe fn store_header(&self, header: &[u8]) -> Result<(), Fault> {
        unsafe {
            self.check()?;
            if header.is_empty() {
                (*self.owner).b.used = 0;
            } else {
                buffer_copy_string_len(
                    ptr::addr_of_mut!((*self.owner).b),
                    header.as_ptr().cast(),
                    header.len(),
                );
            }
        }
        Ok(())
    }
}
impl Backend for NativeDecoder {
    fn entity(&mut self, data: &[u8]) -> Result<(), Fault> {
        unsafe {
            self.check()?;
            inspect(self.r, data, false)?;
            self.check()
        }
    }
    fn payload(&mut self, data: &[u8]) -> Result<(), Fault> {
        self.entity(data)?;
        let _scope = OriginalScope::enter(self.r);
        original_result(unsafe {
            __ltt_c_http_chunk_append_mem(self.r, data.as_ptr().cast(), data.len())
        })
    }
    fn framing(&mut self, data: &[u8], whole: bool) -> Result<(), Fault> {
        unsafe {
            self.check()?;
            let _flags = FramingFlags::enter(self.r, true)?;
            let _scope = OriginalScope::enter(self.r);
            original_result(if whole && (*self.input).size != 0 {
                __ltt_c_http_chunk_append_buffer(self.r, self.input)
            } else {
                __ltt_c_http_chunk_append_mem(self.r, data.as_ptr().cast(), data.len())
            })
        }
    }
    fn clear_input(&mut self) {
        unsafe {
            (*self.input).used = 0;
        }
    }
    fn commit(&mut self, state: &State) -> Result<(), Fault> {
        unsafe {
            self.store_header(&state.header)?;
            (*self.owner).gw_chunked = state.chunked;
            (*self.owner).done = state.done;
            if state.done != 0 {
                (*self.r).resp_body_finished = 1;
            }
        }
        Ok(())
    }
    fn trailers(&mut self, header: &mut Vec<u8>, input: &[u8], _out: bool) -> Result<i32, Fault> {
        unsafe {
            self.store_header(header)?;
            let _flags = FramingFlags::enter(self.r, false)?;
            let _scope = OriginalScope::enter(self.r);
            original_result(__ltt_c_http_chunk_decode_append_trailers(
                self.r,
                input.as_ptr().cast(),
                u32::try_from(input.len()).map_err(|_| Fault::Range)?,
                ptr::addr_of_mut!((*self.owner).b),
            ))?;
            self.check()?;
            *header = buffer_bytes(ptr::addr_of!((*self.owner).b))?.to_vec();
            Ok((*self.owner).done)
        }
    }
    fn close_entity(&mut self) -> Result<(), Fault> {
        unsafe {
            self.check()?;
            inspect(self.r, &[], true)
        }
    }
}

unsafe fn decode_input(r: *mut ffi::request_st, input: *mut ffi::buffer) -> Result<(), Fault> {
    if r.is_null() || input.is_null() {
        return Err(Fault::Host);
    }
    let owner = unsafe { (*r).gw_dechunk };
    if owner.is_null() {
        return Err(Fault::Host);
    }
    let mut state = State {
        header: unsafe { buffer_bytes(ptr::addr_of!((*owner).b))? }.to_vec(),
        chunked: unsafe { (*owner).gw_chunked },
        done: unsafe { (*owner).done },
    };
    // The original final append may steal/reallocate the caller's buffer.
    // This one current read is Rust-owned while callbacks/foreign framing run;
    // no &[u8] into mutable C input survives those operations.
    let data = unsafe { buffer_bytes(input)? }.to_vec();
    let output_chunked = unsafe { (*r).resp_send_chunked != 0 };
    let code = unsafe { (*r).http_status };
    let mut backend = NativeDecoder { r, input, owner };
    let result = decoder::decode(&mut state, &data, output_chunked, code, &mut backend);
    let message = match result {
        Err(Fault::HeaderLong) => Some(c"chunked header line too long"),
        Err(Fault::Overflow) => Some(c"chunked data size too large"),
        Err(Fault::HeaderChars) => Some(c"chunked header invalid chars"),
        _ => None,
    };
    if let Some(message) = message {
        unsafe {
            ffi::log_error(
                (*r).conf.errh,
                c"http_chunk.c".as_ptr(),
                line!(),
                c"%s".as_ptr(),
                message.as_ptr(),
            );
        }
    }
    // Like the C parser, header accumulation survives ordinary parse/I/O errors.
    // Do not write old decoder state after a callback handled/reset a response.
    if !matches!(result, Err(Fault::Handled | Fault::Hook | Fault::Host)) {
        unsafe {
            backend.store_header(&state.header)?;
        }
    }
    result
}
/// Decode one mutable SDK buffer using the request decoder.
///
/// # Safety
/// `r`, `input` and `r.gw_dechunk` must be live mutable ABI-2 objects on their host thread, with
/// valid buffer lengths/storage and SDK-compatible allocations. Callback code/data must stay valid;
/// Continue must preserve the request/decoder. The original framing path may clear or transfer
/// input storage. Hold no Rust references conflicting with decoding or delegated mutations.
#[no_mangle]
pub unsafe extern "C" fn http_chunk_decode_append_data(
    r: *mut ffi::request_st,
    input: *mut ffi::buffer,
) -> c_int {
    status(|| unsafe { decode_input(r, input) })
}
/// Forward an SDK buffer through the mutable decoder/append entry point.
///
/// # Safety
/// `r` must own a live `gw_dechunk` decoder; `input` must be a live mutable SDK buffer with valid
/// length, capacity and backing allocation. Use the host thread with live callback code/data.
/// Continue must preserve the request/decoder and must not retain lent bytes. Decoding may clear or
/// transfer input storage; hold no Rust references into it across this call.
#[no_mangle]
pub unsafe extern "C" fn http_chunk_decode_append_buffer(
    r: *mut ffi::request_st,
    input: *mut ffi::buffer,
) -> c_int {
    unsafe { http_chunk_decode_append_data(r, input) }
}
/// Decode borrowed wire bytes without transferring the input allocation.
///
/// # Safety
/// `r` and its `gw_dechunk` decoder must be live mutable SDK objects on the host thread. Nonzero
/// `n` requires `n` readable input bytes until return; null is accepted for an empty range.
/// Callback code/data must stay valid and must not retain or modify lent bytes. Continue must
/// preserve the request/decoder; hold no Rust borrows conflicting with decoder or SDK mutations.
#[no_mangle]
pub unsafe extern "C" fn http_chunk_decode_append_mem(
    r: *mut ffi::request_st,
    data: *const c_char,
    n: u32,
) -> c_int {
    status(|| unsafe {
        bytes(data.cast(), n as usize)?;
        let mut input = ffi::buffer {
            ptr: data.cast_mut(),
            used: n.checked_add(1).ok_or(Fault::Range)?,
            size: 0,
        };
        decode_input(r, &mut input)
    })
}
/// Delegate trailer parsing while suppressing entity-body framing callbacks.
///
/// # Safety
/// `r` must be a live mutable ABI-2 request on its host thread, and `h` a valid mutable SDK
/// accumulation buffer with compatible backing storage. `p` must supply `n` readable trailer bytes
/// to the external parser. That parser may reallocate `h` or mutate queues: hold no conflicting
/// Rust references. Keep the request alive through framing-flag restoration after the delegate.
#[no_mangle]
pub unsafe extern "C" fn http_chunk_decode_append_trailers(
    r: *mut ffi::request_st,
    p: *const c_char,
    n: u32,
    h: *mut ffi::buffer,
) -> c_int {
    status(|| unsafe {
        bytes(p.cast(), n as usize)?;
        if h.is_null() {
            return Err(Fault::Host);
        }
        let _flags = FramingFlags::enter(r, false)?;
        let _scope = OriginalScope::enter(r);
        original_result(__ltt_c_http_chunk_decode_append_trailers(r, p, n, h))
    })
}
/// Finish original response framing when entity EOS conditions allow it.
///
/// # Safety
/// `r` must be a live mutable ABI-2 request on its host thread with valid queues and, when present,
/// a live `gw_dechunk` decoder. EOS/failure callbacks and their data must stay valid until return;
/// Continue must preserve request state. Close/error paths may mutate or release queued storage.
/// Hold no conflicting Rust references and do not free the request during this call.
#[no_mangle]
pub unsafe extern "C" fn http_chunk_close(r: *mut ffi::request_st) {
    unsafe {
        fail_void(r, || {
            if r.is_null() {
                return Err(Fault::Host);
            }
            let decoder = (*r).gw_dechunk;
            // Never translate incomplete TE/positive CL or a truncated response to
            // normal EOS. Gateway/reader ports must reject premature EOF upstream.
            if (decoder.is_null() || (*decoder).done != 0)
                && (*r).resp_body_scratchpad <= 0
                && (*r).resp_body_finished != 2
            {
                inspect(r, &[], true)?;
            }
            let _scope = OriginalScope::enter(r);
            __ltt_c_http_chunk_close(r);
            Ok(())
        });
    }
}
