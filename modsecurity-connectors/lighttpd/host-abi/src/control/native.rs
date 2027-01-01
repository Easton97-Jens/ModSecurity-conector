//! Concrete external-ABI entry points. All pointer layouts come from real SDK bindgen.
#[path = "append.rs"]
pub(crate) mod append;
#[path = "failure.rs"]
mod failure;
#[path = "abi.rs"]
pub(crate) mod ffi;
#[path = "h1_gateway.rs"]
pub(crate) mod h1_gateway;
#[path = "reader.rs"]
mod reader;
pub use self::append::*;
pub use self::failure::*;
pub use self::h1_gateway::*;
pub use self::reader::*;
use super::policy::{Fault, Handler};
use std::{
    ffi::c_int,
    panic::{catch_unwind, AssertUnwindSafe},
};

unsafe extern "C" {
    pub(crate) static mut log_monotonic_secs: ffi::unix_time64_t;
    pub(crate) fn http_chunk_append_mem(
        r: *mut ffi::request_st,
        p: *const std::ffi::c_char,
        n: usize,
    ) -> c_int;
    pub(crate) fn http_chunk_append_buffer(r: *mut ffi::request_st, b: *mut ffi::buffer) -> c_int;
    pub(crate) fn http_chunk_decode_append_mem(
        r: *mut ffi::request_st,
        p: *const std::ffi::c_char,
        n: u32,
    ) -> c_int;
    pub(crate) fn http_chunk_decode_append_buffer(
        r: *mut ffi::request_st,
        b: *mut ffi::buffer,
    ) -> c_int;
    pub(crate) fn http_chunk_msconnector_entity_close(r: *mut ffi::request_st) -> c_int;
    pub(crate) fn plugins_response_body_hook_registered(r: *const ffi::request_st) -> c_int;
    pub(crate) fn plugins_call_handle_request_body(
        r: *mut ffi::request_st,
        cq: *const ffi::chunkqueue,
        q: ffi::off_t,
        n: ffi::off_t,
        at: ffi::off_t,
        eos: c_int,
    ) -> ffi::handler_t;
    pub(crate) fn plugins_call_handle_response_abort(
        r: *mut ffi::request_st,
        reason: ffi::plugin_response_abort_reason,
    ) -> ffi::plugin_body_hook_result;
}
fn into_handler(h: Handler) -> ffi::handler_t {
    match h {
        Handler::Go => ffi::handler_t_HANDLER_GO_ON,
        Handler::Finished => ffi::handler_t_HANDLER_FINISHED,
        Handler::Wait => ffi::handler_t_HANDLER_WAIT_FOR_EVENT,
        Handler::Error => ffi::handler_t_HANDLER_ERROR,
        Handler::Comeback => ffi::handler_t_HANDLER_COMEBACK,
    }
}
fn from_handler(h: ffi::handler_t) -> Result<Handler, Fault> {
    match h {
        ffi::handler_t_HANDLER_GO_ON => Ok(Handler::Go),
        ffi::handler_t_HANDLER_FINISHED => Ok(Handler::Finished),
        ffi::handler_t_HANDLER_WAIT_FOR_EVENT => Ok(Handler::Wait),
        ffi::handler_t_HANDLER_ERROR => Ok(Handler::Error),
        ffi::handler_t_HANDLER_COMEBACK => Ok(Handler::Comeback),
        _ => Err(Fault::Host),
    }
}
fn guard_handler(f: impl FnOnce() -> Result<ffi::handler_t, Fault>) -> ffi::handler_t {
    catch_unwind(AssertUnwindSafe(f))
        .ok()
        .and_then(Result::ok)
        .unwrap_or(ffi::handler_t_HANDLER_ERROR)
}
fn guard_int(f: impl FnOnce() -> Result<c_int, Fault>) -> c_int {
    catch_unwind(AssertUnwindSafe(f))
        .ok()
        .and_then(Result::ok)
        .unwrap_or(-1)
}
fn rc(n: c_int) -> Result<(), Fault> {
    if n == 0 {
        Ok(())
    } else {
        Err(Fault::Io)
    }
}
unsafe fn blen(b: *const ffi::buffer) -> Result<usize, Fault> {
    if b.is_null() {
        return Err(Fault::Host);
    }
    let (used, size) = unsafe { ((*b).used, (*b).size) };
    if size != 0 && used > size {
        return Err(Fault::Range);
    }
    Ok(used.saturating_sub(1) as usize)
}
unsafe fn qlen(q: *const ffi::chunkqueue) -> Result<i64, Fault> {
    if q.is_null() {
        return Err(Fault::Host);
    }
    unsafe {
        (*q).bytes_in
            .checked_sub((*q).bytes_out)
            .filter(|n| *n >= 0)
            .ok_or(Fault::Range)
    }
}
unsafe fn validate(r: *mut ffi::request_st) -> Result<*mut ffi::connection, Fault> {
    if r.is_null() {
        return Err(Fault::Host);
    }
    let con = unsafe { (*r).con };
    if con.is_null() {
        return Err(Fault::Host);
    }
    Ok(con)
}
