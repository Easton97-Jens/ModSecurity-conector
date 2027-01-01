// SPDX-License-Identifier: BSD-3-Clause
// Port of lighttpd 1.4.85 http-header-glue.c append control, with ABI2 close.
use super::super::policy::{self, AppendKind};
use super::*;
use std::ffi::{c_char, c_int};
#[cfg(feature = "host-splice")]
unsafe extern "C" {
    pub(crate) fn __ltt_c_http_response_append_splice(
        r: *mut ffi::request_st,
        opts: *mut ffi::http_response_opts,
        b: *mut ffi::buffer,
        fd: c_int,
        n: u32,
    ) -> c_int;
}
unsafe fn temp_last(r: *mut ffi::request_st) -> bool {
    let last = unsafe { (*r).write_queue.last };
    !last.is_null() && unsafe { (*last).file.is_temp != 0 }
}
/// Apply response-length policy before appending or accumulating an SDK buffer.
///
/// # Safety
/// `r` and its connection/queues must be live mutable ABI-2 objects on the host thread. `b` must be
/// a live mutable SDK buffer with valid length/capacity, writable terminator space and compatible
/// allocation. The path may clear, truncate, reallocate or transfer storage. Decoder/response
/// callbacks and their data must stay valid and preserve lent state on Continue. Hold no Rust
/// references conflicting with these mutations or the delegate.
#[no_mangle]
pub unsafe extern "C" fn http_response_append_buffer(
    r: *mut ffi::request_st,
    b: *mut ffi::buffer,
    accumulate: c_int,
) -> c_int {
    guard_int(|| unsafe {
        validate(r)?;
        let n = blen(b)?;
        if (*r).resp_decode_chunked != 0 {
            return Ok(http_chunk_decode_append_buffer(r, b));
        }
        let plan = policy::append_plan(
            (*r).resp_body_scratchpad,
            n,
            accumulate != 0,
            temp_last(r),
            false,
        )?;
        (*r).resp_body_scratchpad = plan.remaining;
        if plan.eos {
            (*r).resp_body_finished = 1;
        }
        match plan.kind {
            AppendKind::Discard => {
                (*b).used = 0;
                return Ok(0);
            }
            AppendKind::Accumulate => return Ok(0),
            _ => (),
        }
        if plan.take < n {
            if (*b).ptr.is_null() {
                return Err(Fault::Range);
            }
            *(*b).ptr.add(plan.take) = 0;
            (*b).used = u32::try_from(plan.take + 1).map_err(|_| Fault::Range)?;
        }
        policy::append_execute(
            plan,
            |_| rc(http_chunk_append_buffer(r, b)),
            || rc(http_chunk_msconnector_entity_close(r)),
        )?;
        Ok(0)
    })
}
/// Apply response-length policy to borrowed bytes and signal entity completion.
///
/// # Safety
/// `r` and its connection/queues/selected decoder must be live mutable SDK objects on the host
/// thread. Nonzero `n` requires `n` readable bytes at `p` until return; an empty range may use
/// null. Callback code/data must stay live and must not retain or mutate lent bytes or reset
/// continuing request state. Hold no Rust references conflicting with response/decoder mutations.
#[no_mangle]
pub unsafe extern "C" fn http_response_append_mem(
    r: *mut ffi::request_st,
    p: *const c_char,
    n: u32,
) -> c_int {
    guard_int(|| unsafe {
        validate(r)?;
        if n != 0 && p.is_null() {
            return Err(Fault::Range);
        }
        if (*r).resp_decode_chunked != 0 {
            return Ok(http_chunk_decode_append_mem(r, p, n));
        }
        let plan = policy::append_plan((*r).resp_body_scratchpad, n as usize, false, false, false)?;
        (*r).resp_body_scratchpad = plan.remaining;
        if plan.eos {
            (*r).resp_body_finished = 1;
        }
        policy::append_execute(
            plan,
            |take| rc(http_chunk_append_mem(r, p, take)),
            || rc(http_chunk_msconnector_entity_close(r)),
        )?;
        Ok(0)
    })
}
/// Try the original splice path when entity inspection permits it.
///
/// # Safety
/// `r`, its connection/queues, `opts` and `b` must be live mutable objects from the same SDK on the
/// host thread. `fd` is an open readable backend descriptor borrowed for this call; do not close or
/// reuse it concurrently. The selected splice delegate may mutate/reallocate `b` and queue data.
/// Hold no conflicting Rust references and keep matching SDK callbacks/data valid.
#[no_mangle]
pub unsafe extern "C" fn http_response_append_splice(
    r: *mut ffi::request_st,
    opts: *mut ffi::http_response_opts,
    b: *mut ffi::buffer,
    fd: c_int,
    n: u32,
) -> c_int {
    guard_int(|| unsafe {
        validate(r)?;
        if opts.is_null() || b.is_null() {
            return Err(Fault::Host);
        }
        // Genuine original non-splice read/tempfile fallback; no unobservable body.
        if plugins_response_body_hook_registered(r) != 0 {
            return Ok(0);
        }
        #[cfg(feature = "host-splice")]
        {
            Ok(__ltt_c_http_response_append_splice(r, opts, b, fd, n))
        }
        #[cfg(not(feature = "host-splice"))]
        {
            let _ = (fd, n);
            Ok(0)
        }
    })
}
