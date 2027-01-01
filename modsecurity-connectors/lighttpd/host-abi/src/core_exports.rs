// SPDX-License-Identifier: Apache-2.0
//! Concrete Rust ABI-2 dispatcher/host-field adapter draft.
//! Bindgen uses the declared ABI-2 SDK projection; no C implementation shim.
//! Build integration must verify all seam providers listed in providers.json.
#![deny(unsafe_op_in_unsafe_fn)]

#[path = "abi2_hook_logic.rs"]
pub mod logic;
use self::logic::{BodyResult, BodyState, Error, Host};
use crate::ffi;
use std::{
    cell::RefCell,
    collections::BTreeMap,
    ffi::{c_int, c_void},
    panic::{catch_unwind, AssertUnwindSafe},
    ptr, slice,
};

type RequestHook = unsafe extern "C" fn(
    *mut ffi::request_st,
    *const ffi::chunkqueue,
    ffi::off_t,
    ffi::off_t,
    ffi::off_t,
    c_int,
    *mut c_void,
) -> ffi::handler_t;
type ResponseHook = unsafe extern "C" fn(
    *mut ffi::request_st,
    *const u8,
    usize,
    ffi::off_t,
    c_int,
    *mut c_void,
) -> ffi::plugin_body_hook_result;
type AbortHook = unsafe extern "C" fn(
    *mut ffi::request_st,
    ffi::plugin_response_abort_reason,
    *mut c_void,
) -> ffi::plugin_body_hook_result;
#[derive(Clone, Copy)]
struct Callback {
    request: Option<RequestHook>,
    response: Option<ResponseHook>,
    abort: Option<AbortHook>,
    data: usize,
}
thread_local! { static CALLBACKS: RefCell<BTreeMap<usize,Vec<Callback>>> = const { RefCell::new(BTreeMap::new()) }; }

unsafe extern "C" {
    pub(crate) fn __ltt_c_plugins_call_init(srv: *mut ffi::server) -> ffi::handler_t;
    pub(crate) fn __ltt_c_plugins_free(srv: *mut ffi::server);
    pub(crate) fn __ltt_c_http_response_body_clear(r: *mut ffi::request_st, preserve_length: c_int);
    pub(crate) fn __ltt_c_request_reset(r: *mut ffi::request_st);
    fn http_response_backend_error(r: *mut ffi::request_st);
}

unsafe fn key(r: *mut ffi::request_st) -> Option<usize> {
    let r = unsafe { r.as_ref() }?;
    let con = unsafe { r.con.as_ref() }?;
    (!con.plugin_slots.is_null()).then_some(con.plugin_slots as usize)
}
unsafe fn callbacks(r: *mut ffi::request_st) -> Vec<Callback> {
    unsafe { key(r) }
        .map(|k| CALLBACKS.with(|all| all.borrow().get(&k).cloned().unwrap_or_default()))
        .unwrap_or_default()
}
fn body_result(value: ffi::plugin_body_hook_result) -> BodyResult {
    match value {
        0 => BodyResult::Continue,
        2 => BodyResult::Abort,
        _ => BodyResult::Error,
    }
}
fn guard_body(action: impl FnOnce() -> Result<(), Error>) -> c_int {
    match catch_unwind(AssertUnwindSafe(action)) {
        Ok(Ok(())) => 0,
        _ => -1,
    }
}

/// Initialize external plugins and retain their ABI-2 callback/data pairs.
///
/// # Safety
/// `srv` must be a live mutable selected-SDK server on the thread that will dispatch and free its
/// callbacks. The original initializer must provide `plugins.used` valid plugin-data pointers, live
/// matching descriptors and an SDK-valid slot identity. Callback code/data must remain valid until
/// removal and all active invocations finish. Original/plugin entry points must not unwind through
/// C; hold no Rust borrows conflicting with initialization.
#[no_mangle]
pub unsafe extern "C" fn plugins_call_init(srv: *mut ffi::server) -> ffi::handler_t {
    let result = catch_unwind(AssertUnwindSafe(|| unsafe {
        if srv.is_null() {
            return ffi::handler_t_HANDLER_ERROR;
        }
        let rc = __ltt_c_plugins_call_init(srv);
        if rc != ffi::handler_t_HANDLER_GO_ON {
            return rc;
        }
        let server = &*srv;
        let mut entries = Vec::new();
        let pointers = server.plugins.ptr.cast::<*mut ffi::plugin_data_base>();
        for index in 0..server.plugins.used as usize {
            let data = *pointers.add(index);
            let Some(base) = data.as_ref() else {
                return ffi::handler_t_HANDLER_ERROR;
            };
            let Some(descriptor) = base.self_.as_ref() else {
                return ffi::handler_t_HANDLER_ERROR;
            };
            // Legacy slots and C descriptor loading remain external unchanged
            // behavior. Only extended ABI-2 callbacks are registered in Rust.
            entries.push(Callback {
                request: descriptor.handle_request_body,
                response: descriptor.handle_response_body,
                abort: descriptor.handle_response_abort,
                data: data as usize,
            });
        }
        CALLBACKS.with(|all| {
            all.borrow_mut()
                .insert(server.plugin_slots as usize, entries);
        });
        rc
    }));
    result.unwrap_or(ffi::handler_t_HANDLER_ERROR)
}
/// Remove thread-local callbacks before freeing external plugin state.
///
/// # Safety
/// `srv` must be a live SDK server on the registering thread, with request/dispatch activity using
/// its plugins already finished. The original free delegate must receive valid owned plugin state
/// and may release descriptors/data. Hold no references into those objects across this call, and do
/// not dispatch the removed callbacks afterwards.
#[no_mangle]
pub unsafe extern "C" fn plugins_free(srv: *mut ffi::server) {
    let _ = catch_unwind(AssertUnwindSafe(|| unsafe {
        if let Some(server) = srv.as_ref() {
            CALLBACKS.with(|all| {
                all.borrow_mut().remove(&(server.plugin_slots as usize));
            });
        }
        __ltt_c_plugins_free(srv);
    }));
}
/// Query the current callback table without extending plugin lifetimes.
///
/// # Safety
/// A non-null `r` and any non-null `r.con` must be readable selected-SDK objects for this call. Use
/// the thread and slot identity associated with plugin registration; the identity must not have
/// been reused for another server. Concurrent mutation must not conflict with these shared
/// request/connection reads.
#[no_mangle]
pub unsafe extern "C" fn plugins_response_body_hook_registered(r: *const ffi::request_st) -> c_int {
    i32::from(
        unsafe { callbacks(r.cast_mut()) }
            .iter()
            .any(|entry| entry.response.is_some()),
    )
}
/// Dispatch a borrowed logical request-body queue range.
///
/// # Safety
/// `r` and its connection must be live mutable SDK state on the registering thread. `cq` and the
/// range described by `q`, `n`, `o` and `eos` must satisfy the hook ABI and stay readable
/// throughout dispatch. Callback code/data must stay valid and must not unwind. Hooks must not
/// retain the borrowed queue or mutate lent ranges on GO_ON. Hold no Rust borrows conflicting with
/// callback actions.
#[no_mangle]
pub unsafe extern "C" fn plugins_call_handle_request_body(
    r: *mut ffi::request_st,
    cq: *const ffi::chunkqueue,
    q: ffi::off_t,
    n: ffi::off_t,
    o: ffi::off_t,
    eos: c_int,
) -> ffi::handler_t {
    let result = catch_unwind(AssertUnwindSafe(|| unsafe {
        for entry in callbacks(r) {
            if let Some(hook) = entry.request {
                let rc = hook(r, cq, q, n, o, eos, entry.data as *mut c_void);
                if rc != ffi::handler_t_HANDLER_GO_ON {
                    return rc;
                }
            }
        }
        ffi::handler_t_HANDLER_GO_ON
    }));
    result.unwrap_or(ffi::handler_t_HANDLER_ERROR)
}
/// Dispatch borrowed entity bytes to the registered response hooks.
///
/// # Safety
/// `r`/connection and callback code/data must be live SDK state on the registering thread. Nonzero
/// `n` requires `n <= isize::MAX` readable immutable bytes until return; null is valid for an empty
/// range. `o`/`eos` must follow the hook ABI. Hooks must not retain or mutate lent bytes,
/// invalidate continuing request state or unwind. Hold no conflicting Rust borrows.
#[no_mangle]
pub unsafe extern "C" fn plugins_call_handle_response_body(
    r: *mut ffi::request_st,
    bytes: *const u8,
    n: usize,
    o: ffi::off_t,
    eos: c_int,
) -> ffi::plugin_body_hook_result {
    let result = catch_unwind(AssertUnwindSafe(|| unsafe {
        for entry in callbacks(r) {
            if let Some(hook) = entry.response {
                let rc = hook(r, bytes, n, o, eos, entry.data as *mut c_void);
                if rc != 0 {
                    return rc;
                }
            }
        }
        0
    }));
    result.unwrap_or(1)
}
/// Dispatch an SDK abort reason to registered response-abort hooks.
///
/// # Safety
/// `r`, its connection and callback code/data must remain live on the registering host thread;
/// `reason` must follow the selected SDK hook ABI. Callbacks must not unwind through C and must
/// preserve state that continuing dispatch needs. Release Rust borrows conflicting with their
/// request/queue mutations before calling.
#[no_mangle]
pub unsafe extern "C" fn plugins_call_handle_response_abort(
    r: *mut ffi::request_st,
    reason: ffi::plugin_response_abort_reason,
) -> ffi::plugin_body_hook_result {
    let result = catch_unwind(AssertUnwindSafe(|| unsafe {
        for entry in callbacks(r) {
            if let Some(hook) = entry.abort {
                let rc = hook(r, reason, entry.data as *mut c_void);
                if rc != 0 {
                    return rc;
                }
            }
        }
        0
    }));
    result.unwrap_or(1)
}

struct Native(*mut ffi::request_st);
impl Host for Native {
    fn state(&self) -> Result<BodyState, Error> {
        let r = unsafe { self.0.as_ref() }.ok_or(Error::Host)?;
        Ok(BodyState {
            http1: r.http_version <= ffi::http_version_t_HTTP_VERSION_1_1,
            response_started: r.resp_body_started != 0,
            response_eos: r.resp_body_entity_hook_eos_sent != 0,
            suppressed: r.resp_body_entity_hook_suppressed != 0,
            response_offset: r.resp_body_entity_hook_next_offset,
            request_eos: r.reqbody_hook_eos_sent != 0,
            request_length: r.reqbody_length,
            request_bytes_in: r.reqbody_queue.bytes_in,
            request_bytes_out: r.reqbody_queue.bytes_out,
            response_remaining: r.resp_body_scratchpad,
            decoded_response: r.resp_decode_chunked != 0,
            decoder_done: unsafe { r.gw_dechunk.as_ref() }.is_some_and(|d| d.done != 0),
            written: r.write_queue.bytes_out,
        })
    }
    fn response_state(&self, offset: i64, eos: bool, suppressed: bool) -> Result<(), Error> {
        let r = unsafe { self.0.as_mut() }.ok_or(Error::Host)?;
        r.resp_body_entity_hook_next_offset = offset;
        r.resp_body_entity_hook_eos_sent = i8::from(eos);
        r.resp_body_entity_hook_suppressed = i8::from(suppressed);
        Ok(())
    }
    fn request_eos(&self, eos: bool) -> Result<(), Error> {
        unsafe { self.0.as_mut() }
            .ok_or(Error::Host)?
            .reqbody_hook_eos_sent = i8::from(eos);
        Ok(())
    }
    fn response_callback(&self, bytes: &[u8], offset: i64, eos: bool) -> BodyResult {
        let data = if bytes.is_empty() {
            ptr::null()
        } else {
            bytes.as_ptr()
        };
        body_result(unsafe {
            plugins_call_handle_response_body(self.0, data, bytes.len(), offset, i32::from(eos))
        })
    }
    fn request_callback(&self, q: i64, n: i64, o: i64, eos: bool) -> Result<(), Error> {
        if self.0.is_null() {
            return Err(Error::Host);
        }
        let queue = unsafe { ptr::addr_of!((*self.0).reqbody_queue) };
        let rc =
            unsafe { plugins_call_handle_request_body(self.0, queue, q, n, o, i32::from(eos)) };
        if rc == ffi::handler_t_HANDLER_GO_ON {
            Ok(())
        } else {
            Err(Error::RequestHandler(rc as i32))
        }
    }
    fn upstream_abort_callback(&self) -> BodyResult {
        body_result(unsafe { plugins_call_handle_response_abort(self.0, 1) })
    }
    fn clear_unsent_queue_preserving_written(&self, written: i64) -> Result<(), Error> {
        let r = unsafe { self.0.as_mut() }.ok_or(Error::Host)?;
        unsafe {
            ffi::chunkqueue_reset(ptr::addr_of_mut!(r.write_queue));
        }
        r.write_queue.bytes_in = written;
        r.write_queue.bytes_out = written;
        Ok(())
    }
    fn backend_error(&self) -> Result<(), Error> {
        unsafe {
            http_response_backend_error(self.0);
        }
        Ok(())
    }
}
/// Inspect borrowed entity bytes and update the native logical response range.
///
/// # Safety
/// `r` and reachable queue/decoder state must be live mutable ABI-2 objects on the callback-owning
/// host thread. Nonzero `n` requires `n <= isize::MAX` readable immutable bytes until return; null
/// is valid for an empty range. Callback code/data must stay live and must not retain or mutate the
/// range, invalidate state on Continue or unwind. Hold no conflicting Rust borrows.
#[no_mangle]
pub unsafe extern "C" fn http_chunk_msconnector_entity_body(
    r: *mut ffi::request_st,
    bytes: *const u8,
    n: usize,
    eos: c_int,
) -> c_int {
    guard_body(|| {
        if !matches!(eos, 0 | 1) || n > isize::MAX as usize || (n != 0 && bytes.is_null()) {
            return Err(Error::InvalidRange);
        }
        let data = if n == 0 {
            &[]
        } else {
            unsafe { slice::from_raw_parts(bytes, n) }
        };
        logic::entity(&Native(r), data, eos != 0)
    })
}
/// Send single logical response EOS through the selected native callbacks.
///
/// # Safety
/// `r` and reachable decoder/queue state must be live mutable ABI-2 objects on the callback-owning
/// host thread. EOS callback code/data must remain valid through this call, accept the empty
/// borrowed range and not unwind through C. Continue must preserve continuing request state.
/// Release Rust borrows conflicting with state changes before calling.
#[no_mangle]
pub unsafe extern "C" fn http_chunk_msconnector_entity_close(r: *mut ffi::request_st) -> c_int {
    guard_body(|| logic::entity_close(&Native(r)))
}
/// Discard unsent response data and notify original backend abort handling.
///
/// # Safety
/// `r`, its connection and reachable decoder/queued chunks must be live mutable selected-SDK
/// objects on their host event-loop thread. Abort callbacks/data must stay valid and non-unwinding;
/// queue reset/backend error may release storage. Keep the request alive until return and hold no
/// Rust borrows conflicting with callback, queue or transport mutations.
#[no_mangle]
pub unsafe extern "C" fn http_chunk_msconnector_abort_response(r: *mut ffi::request_st) -> c_int {
    catch_unwind(AssertUnwindSafe(|| logic::abort_response(&Native(r))))
        .ok()
        .and_then(Result::ok)
        .map(i32::from)
        .unwrap_or(0)
}
/// Clear the original response and reset its logical body state.
///
/// # Safety
/// `r` must be a live mutable selected-SDK request on the host thread, with valid queue/decoder
/// ownership for the matching original clear delegate. That delegate may release body storage but
/// must leave the request alive for the subsequent logical-state reset. Hold no Rust borrows into
/// storage or fields these operations can mutate or release.
#[no_mangle]
pub unsafe extern "C" fn http_response_body_clear(r: *mut ffi::request_st, preserve: c_int) {
    let _ = catch_unwind(AssertUnwindSafe(|| unsafe {
        __ltt_c_http_response_body_clear(r, preserve);
        logic::body_clear(&Native(r))
    }));
}
/// Run original request-reset hooks before clearing logical body/EOS state.
///
/// # Safety
/// `r` and its queue/plugin reset context must be live mutable selected-SDK state on the owning
/// host thread. Reset callback code/data must stay valid and non-unwinding. They may release owned
/// transaction/body resources but must keep the request alive until this wrapper returns. Release
/// Rust borrows conflicting with cleanup and subsequent state mutations.
#[no_mangle]
pub unsafe extern "C" fn request_reset(r: *mut ffi::request_st) {
    let _ = catch_unwind(AssertUnwindSafe(|| unsafe {
        __ltt_c_request_reset(r);
        logic::request_reset(&Native(r))
    }));
}
