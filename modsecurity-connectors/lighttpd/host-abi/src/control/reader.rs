// SPDX-License-Identifier: BSD-3-Clause
// Linux control-flow port of lighttpd 1.4.85 http_response_read.
use super::super::policy::{self, AfterRead, ReadBudget};
use super::*;
use std::{
    ffi::{c_int, c_void},
    ptr,
};
unsafe extern "C" {
    fn read(fd: c_int, out: *mut c_void, n: usize) -> isize;
}
unsafe fn clear_interest(con: *mut ffi::connection, fdn: *mut ffi::fdnode) -> Result<(), Fault> {
    let srv = unsafe { (*con).srv };
    if srv.is_null() {
        return Err(Fault::Host);
    }
    unsafe {
        ffi::fdevent_fdnode_event_clr((*srv).ev, fdn, ffi::FDEVENT_IN as c_int);
    }
    Ok(())
}
/// Read a backend descriptor into SDK buffers and parse/append its response.
///
/// # Safety
/// `r`, its connection/server/event loop, `opts`, `b` and `fdn` must be live mutable objects from
/// the same SDK on the host thread. `fdn` must name the open backend descriptor belonging to that
/// event loop; it is borrowed, not transferred. `b` must support SDK allocation/reallocation/yield
/// operations. Parser/body callback code/data must stay valid and non-unwinding and preserve
/// continuing state. Hold no conflicting Rust borrows.
#[no_mangle]
pub unsafe extern "C" fn http_response_read(
    r: *mut ffi::request_st,
    opts: *mut ffi::http_response_opts,
    b: *mut ffi::buffer,
    fdn: *mut ffi::fdnode,
) -> ffi::handler_t {
    guard_handler(|| unsafe {
        let con = validate(r)?;
        if opts.is_null() || b.is_null() || fdn.is_null() {
            return Err(Fault::Host);
        }
        let fd = (*fdn).fd;
        loop {
            let size = (*b).size as usize;
            let used = (*b).used as usize;
            if used > size && size != 0 {
                return Err(Fault::Range);
            }
            let mut avail = if size == 0 {
                0
            } else {
                size.checked_sub(used | usize::from(used == 0))
                    .ok_or(Fault::Range)?
            };
            let mut pending: c_int = 0;
            let pending = if ffi::fdevent_ioctl_fionread(fd, (*opts).fdfmt, &mut pending) == 0 {
                let n = u32::try_from(pending).map_err(|_| Fault::Range)?;
                #[cfg(feature = "host-splice")]
                if (*opts).simple_accum != 0 {
                    let result = super::append::http_response_append_splice(r, opts, b, fd, n);
                    if result > 0 {
                        break;
                    }
                    if result < 0 {
                        return Ok(ffi::handler_t_HANDLER_ERROR);
                    }
                }
                Ok(n)
            } else {
                Err(())
            };
            let flags = (*r).conf.stream_response_body;
            let effective_event = (*fdn).events & (ffi::FDEVENT_IN as c_int) != 0
                || flags & (ffi::MSCONNECTOR_STREAM_RESPONSE_POLLRDHUP as u16) != 0;
            let budget = policy::read_budget_with_length(
                avail,
                blen(b)? as u32,
                qlen(ptr::addr_of!((*r).write_queue))?,
                pending,
                (*opts).max_per_read,
                (*r).resp_body_started != 0,
                (*con).is_writable != 0,
                flags & (ffi::MSCONNECTOR_STREAM_RESPONSE_BUFMIN as u16) != 0,
                effective_event,
            )?;
            match budget {
                ReadBudget::NotReady => return Ok(ffi::handler_t_HANDLER_GO_ON),
                ReadBudget::Defer {
                    clear_interest: clear,
                } => {
                    if clear {
                        clear_interest(con, fdn)?;
                    }
                    if blen(b)? == 0 {
                        ffi::chunk_buffer_yield(b);
                    }
                    return Ok(ffi::handler_t_HANDLER_GO_ON);
                }
                ReadBudget::Read {
                    prepare,
                    clear_interest: clear,
                } => {
                    if clear {
                        clear_interest(con, fdn)?;
                    }
                    if prepare != 0 {
                        avail = ffi::chunk_buffer_prepare_append(b, prepare);
                    }
                }
            }
            let at = blen(b)?;
            if avail != 0 && (*b).ptr.is_null() {
                return Err(Fault::Range);
            }
            let out = if (*b).ptr.is_null() {
                ptr::null_mut()
            } else {
                (*b).ptr.add(at)
            };
            let n = read(fd, out.cast(), avail);
            if n < 0 {
                let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
                if errno == ffi::EAGAIN as c_int || errno == ffi::EINTR as c_int {
                    if blen(b)? == 0 {
                        ffi::chunk_buffer_yield(b);
                    }
                    return Ok(ffi::handler_t_HANDLER_GO_ON);
                }
                ffi::log_perror(
                    (*r).conf.errh,
                    c"http-header-glue.c".as_ptr(),
                    line!(),
                    c"read() %d %d".as_ptr(),
                    (*con).fd,
                    fd,
                );
                return Ok(ffi::handler_t_HANDLER_ERROR);
            }
            let n = n as usize;
            if n > avail {
                return Err(Fault::Range);
            }
            ffi::buffer_commit(b, n);
            let parse = (*opts).parse;
            match policy::after_read(parse.is_some(), n, (*r).resp_body_started != 0) {
                AfterRead::CustomParse => {
                    let result = parse.ok_or(Fault::Host)?(r, opts, b, n);
                    if result != ffi::handler_t_HANDLER_GO_ON {
                        return Ok(result);
                    }
                }
                AfterRead::Eof => {
                    if blen(b)? == 0 {
                        ffi::chunk_buffer_yield(b);
                    } else if (*opts).simple_accum != 0 {
                        let result = super::append::http_response_append_buffer(r, b, 0);
                        ffi::chunk_buffer_yield(b);
                        if result != 0 {
                            return Ok(ffi::handler_t_HANDLER_ERROR);
                        }
                    }
                    return Ok(ffi::handler_t_HANDLER_FINISHED);
                }
                AfterRead::Headers => {
                    let result = ffi::http_response_parse_headers(r, opts, b);
                    if result != ffi::handler_t_HANDLER_GO_ON {
                        return Ok(result);
                    }
                    if (*r).resp_body_started != 0 {
                        (*b).used = 0;
                        if (*r).resp_body_scratchpad == 0 {
                            (*r).resp_body_finished = 1;
                            if http_chunk_msconnector_entity_close(r) != 0 {
                                return Ok(ffi::handler_t_HANDLER_ERROR);
                            }
                        } else if (*r).resp_decode_chunked == 0
                            && (*r).conf.stream_response_body
                                & (ffi::MSCONNECTOR_STREAM_RESPONSE_BUFMIN as u16)
                                == 0
                        {
                            (*opts).simple_accum = 1;
                        }
                    }
                }
                AfterRead::Body => {
                    let simple = (*opts).simple_accum != 0
                        && ((*r).conf.stream_response_body
                            & (ffi::MSCONNECTOR_STREAM_RESPONSE as u16)
                            == 0
                            || (*con).is_writable == 0);
                    if super::append::http_response_append_buffer(r, b, i32::from(simple)) != 0 {
                        return Ok(ffi::handler_t_HANDLER_ERROR);
                    }
                }
            }
            if (*r).conf.stream_response_body & (ffi::MSCONNECTOR_STREAM_RESPONSE_BUFMIN as u16)
                != 0
                && qlen(ptr::addr_of!((*r).write_queue))? > 65536 - 4096
            {
                if (*con).is_writable == 0 {
                    clear_interest(con, fdn)?;
                }
                break;
            }
            if (*r).resp_body_started != 0 {
                break;
            }
        }
        if blen(b)? == 0 {
            ffi::chunk_buffer_yield(b);
        }
        Ok(if (*r).resp_body_finished == 0 {
            ffi::handler_t_HANDLER_GO_ON
        } else {
            ffi::handler_t_HANDLER_FINISHED
        })
    })
}
