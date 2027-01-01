// SPDX-License-Identifier: BSD-3-Clause
// Control ports from lighttpd 1.4.85 h1.c, response.c, gw_backend.c.
// Copyright (c) 2017, 2023 Glenn Strauss <gstrauss()gluelogic.com>
use super::super::policy::{self, FinishRoute, PrepareHost};
use super::*;
use std::{ffi::c_int, mem, ptr};
unsafe extern "C" {
    pub(crate) fn __ltt_c_h1_check_expect_100(
        r: *mut ffi::request_st,
        con: *mut ffi::connection,
    ) -> c_int;
    pub(crate) fn __ltt_c_h1_chunked(
        r: *mut ffi::request_st,
        src: *mut ffi::chunkqueue,
        dst: *mut ffi::chunkqueue,
    ) -> c_int;
    pub(crate) fn __ltt_c_h1_read_body_unknown(
        r: *mut ffi::request_st,
        src: *mut ffi::chunkqueue,
        dst: *mut ffi::chunkqueue,
    ) -> c_int;
    pub(crate) fn __ltt_c_gw_connection_close(
        ctx: *mut ffi::gw_handler_ctx,
        r: *mut ffi::request_st,
    );
    pub(crate) fn __ltt_c_gw_authorizer_ok(
        ctx: *mut ffi::gw_handler_ctx,
        r: *mut ffi::request_st,
    ) -> ffi::handler_t;
    pub(crate) fn __ltt_c_gw_recv_response_error(
        ctx: *mut ffi::gw_handler_ctx,
        r: *mut ffi::request_st,
        proc: *mut ffi::gw_proc,
    ) -> ffi::handler_t;
}
struct Prep {
    r: *mut ffi::request_st,
    slots: *const u8,
    first: usize,
}
impl PrepareHost for Prep {
    fn step(&self) -> u32 {
        unsafe { (*self.r).resp_fn_step }
    }
    fn set_step(&mut self, n: u32) {
        unsafe {
            (*self.r).resp_fn_step = n;
        }
    }
    fn row_size(&self) -> usize {
        mem::size_of::<ffi::msconnector_plugin_fn_req_data>()
    }
    fn invoke(&mut self, relative: u32) -> Result<Handler, Fault> {
        let at = self
            .first
            .checked_add(relative as usize)
            .ok_or(Fault::Range)?;
        let row = unsafe {
            self.slots
                .add(at)
                .cast::<ffi::msconnector_plugin_fn_req_data>()
        };
        // Host initialization supplies a live finite list whose final callback
        // never returns GO_ON. Copy fn/data before calling; no Rust borrow crosses it.
        let (callback, data) = unsafe { ((*row).callback, (*row).data) };
        from_handler(unsafe { callback.ok_or(Fault::Host)?(self.r, data) })
    }
}
/// Resume the selected SDK finite request-handler callback table.
///
/// # Safety
/// `r` and its connection must be live mutable SDK objects on the host thread. `con.plugin_slots`
/// must contain the SDK-aligned offset word and a complete aligned callback table addressed by
/// `resp_fn_step`; finite traversal must reach a callback that does not return GO_ON. Each
/// callback/data pair must stay valid and non-unwinding and preserve continuing table/request
/// state. Hold no Rust borrows conflicting with callbacks.
#[no_mangle]
pub unsafe extern "C" fn http_response_prepare(r: *mut ffi::request_st) -> ffi::handler_t {
    guard_handler(|| unsafe {
        let con = validate(r)?;
        let slots = (*con).plugin_slots.cast::<u8>();
        if slots.is_null() {
            return Err(Fault::Host);
        }
        let first = ptr::read(slots.cast::<u16>()) as usize;
        let mut host = Prep { r, slots, first };
        Ok(into_handler(policy::prepare(&mut host)?))
    })
}
/// Read and dispatch the original HTTP/1 request-body queue ranges.
///
/// # Safety
/// `r`, its connection, input/body queues and connection descriptor must be live mutable SDK state
/// on the host event-loop thread. `network_read`, decoder helpers and body callbacks/data must
/// follow the selected SDK ABI and not unwind. Queue nodes/backing bytes must stay valid through
/// callbacks; Continue must not reset the request or retain/mutate lent ranges. Hold no conflicting
/// Rust borrows.
#[no_mangle]
pub unsafe extern "C" fn h1_reqbody_read(r: *mut ffi::request_st) -> ffi::handler_t {
    guard_handler(|| unsafe {
        let con = validate(r)?;
        let src = ptr::addr_of_mut!((*r).read_queue);
        let dst = ptr::addr_of_mut!((*r).reqbody_queue);
        let before = (*dst).bytes_in;
        let mut closed = false;
        if (*con).is_readable > 0 {
            (*con).read_idle_ts = log_monotonic_secs;
            let flags = (*r).conf.stream_request_body;
            let max = if flags
                & ((ffi::MSCONNECTOR_STREAM_REQUEST | ffi::MSCONNECTOR_STREAM_REQUEST_BUFMIN)
                    as u16)
                == 0
            {
                256 * 1024
            } else if flags & (ffi::MSCONNECTOR_STREAM_REQUEST_BUFMIN as u16) != 0 {
                16384
            } else {
                65536
            };
            let read = (*con).network_read.ok_or(Fault::Host)?;
            match read(con, src, max) {
                -1 => {
                    (*r).state = ffi::request_state_t_CON_STATE_ERROR;
                    return Ok(ffi::handler_t_HANDLER_ERROR);
                }
                -2 => closed = true,
                _ => (),
            }
            ffi::chunkqueue_remove_finished_chunks(src);
        }
        let expect = ffi::http_header_e_HTTP_HEADER_EXPECT;
        let mask = 1u64.checked_shl(expect).ok_or(Fault::Range)?;
        if (*r).rqst_htags & mask != 0 && __ltt_c_h1_check_expect_100(r, con) == 0 {
            return Ok(ffi::handler_t_HANDLER_ERROR);
        }
        if (*r).reqbody_length < 0 {
            let status = if (*r).reqbody_length == -1 {
                __ltt_c_h1_chunked(r, src, dst)
            } else {
                __ltt_c_h1_read_body_unknown(r, src, dst)
            };
            if status != 0 {
                return Ok(ffi::http_response_reqbody_read_error(r, status));
            }
            ffi::chunkqueue_remove_finished_chunks(src);
        } else {
            let len = (*r)
                .reqbody_length
                .checked_sub((*dst).bytes_in)
                .filter(|n| *n >= 0)
                .ok_or(Fault::Range)?;
            let first = (*dst).first;
            if (*r).reqbody_length <= 65536
                || (qlen(dst)?.checked_add(len).ok_or(Fault::Range)? <= 65536
                    && (first.is_null() || (*first).type_ == ffi::chunk_MEM_CHUNK))
            {
                ffi::chunkqueue_steal(dst, src, len);
            } else if ffi::chunkqueue_steal_with_tempfiles(dst, src, len, (*r).conf.errh) != 0 {
                return Ok(ffi::http_response_reqbody_read_error(r, 500));
            }
            ffi::chunkqueue_remove_finished_chunks(src);
        }
        if let Some(range) = policy::request_range(
            before,
            (*dst).bytes_in,
            (*dst).bytes_out,
            (*r).reqbody_length,
            (*r).reqbody_hook_eos_sent != 0,
        )? {
            let result = plugins_call_handle_request_body(
                r,
                dst,
                range.queue,
                range.length,
                range.stream,
                i32::from(range.eos),
            );
            if result != ffi::handler_t_HANDLER_GO_ON {
                return Ok(result);
            }
            if range.eos {
                (*r).reqbody_hook_eos_sent = 1;
            }
        }
        if (*dst).bytes_in == (*r).reqbody_length {
            (*r).conf.stream_request_body &= !(ffi::MSCONNECTOR_STREAM_REQUEST_POLLIN as u16);
            if (*r).state == ffi::request_state_t_CON_STATE_READ_POST {
                (*r).state = ffi::request_state_t_CON_STATE_HANDLE_REQUEST;
            }
            Ok(ffi::handler_t_HANDLER_GO_ON)
        } else if closed {
            Ok(ffi::handler_t_HANDLER_ERROR)
        } else {
            (*r).conf.stream_request_body |= ffi::MSCONNECTOR_STREAM_REQUEST_POLLIN as u16;
            Ok(
                if (*r).conf.stream_request_body & (ffi::MSCONNECTOR_STREAM_REQUEST as u16) != 0 {
                    ffi::handler_t_HANDLER_GO_ON
                } else {
                    ffi::handler_t_HANDLER_WAIT_FOR_EVENT
                },
            )
        }
    })
}
/// Read a gateway response and perform original backend completion actions.
///
/// # Safety
/// `r` and `ctx` must be live mutable matching SDK request/backend objects on the host thread,
/// including opts, response buffer, fdnode and backend process. Parser/body callbacks and their
/// data must stay valid and preserve state that this call continues to access. Original close/error
/// delegates may tear down backend state: hold no Rust references into it across those calls.
/// Callbacks must not unwind through C, and the request must survive this wrapper.
#[no_mangle]
pub unsafe extern "C" fn gw_recv_response(
    ctx: *mut ffi::gw_handler_ctx,
    r: *mut ffi::request_st,
) -> ffi::handler_t {
    guard_handler(|| unsafe {
        validate(r)?;
        if ctx.is_null() {
            return Err(Fault::Host);
        }
        let temporary = (*ctx).opts.backend == ffi::BACKEND_FASTCGI as i32
            || (*ctx).opts.backend == ffi::BACKEND_AJP13 as i32;
        let b = if temporary {
            ffi::chunk_buffer_acquire()
        } else {
            (*ctx).response
        };
        let bytes = (*r).write_queue.bytes_in;
        let result =
            super::reader::http_response_read(r, ptr::addr_of_mut!((*ctx).opts), b, (*ctx).fdn);
        if b != (*ctx).response {
            ffi::chunk_buffer_release(b);
        }
        let proc = (*ctx).proc_;
        if proc.is_null() {
            return Err(Fault::Host);
        }
        if result == ffi::handler_t_HANDLER_FINISHED {
            (*proc).last_used = log_monotonic_secs;
            let dechunk = (*r).gw_dechunk;
            let route = policy::finish_route(
                (*r).resp_body_started != 0,
                (*r).resp_body_scratchpad,
                (*r).resp_decode_chunked != 0 && !dechunk.is_null(),
                !dechunk.is_null() && (*dechunk).done != 0,
                (*ctx).gw_mode == ffi::GW_AUTHORIZER as u16,
                (*r).http_status,
            );
            match route {
                FinishRoute::Truncated => {
                    if (*r).resp_body_entity_hook_eos_sent == 0 {
                        (*r).resp_body_entity_hook_eos_sent = 1;
                        let _ = plugins_call_handle_response_abort(
                            r,
                            ffi::plugin_response_abort_reason_PLUGIN_RESPONSE_ABORT_UPSTREAM_EOF,
                        );
                    }
                    ffi::http_response_backend_error(r);
                    __ltt_c_gw_connection_close(ctx, r);
                    Ok(ffi::handler_t_HANDLER_FINISHED)
                }
                FinishRoute::Authorize => Ok(__ltt_c_gw_authorizer_ok(ctx, r)),
                FinishRoute::Close => {
                    __ltt_c_gw_connection_close(ctx, r);
                    Ok(ffi::handler_t_HANDLER_FINISHED)
                }
            }
        } else if result == ffi::handler_t_HANDLER_ERROR
            || result == ffi::handler_t_HANDLER_COMEBACK
        {
            Ok(__ltt_c_gw_recv_response_error(ctx, r, proc))
        } else {
            if (*r).write_queue.bytes_in > bytes {
                (*ctx).read_ts = log_monotonic_secs;
                (*proc).last_used = log_monotonic_secs;
            }
            Ok(ffi::handler_t_HANDLER_GO_ON)
        }
    })
}
