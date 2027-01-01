//! Error-effective Rust adapter for void body/file APIs. No fabricated EOF/EOS.
use super::super::policy::{self, Cause, FailureHost, OwnerOutcome};
use super::*;
use std::{
    cell::RefCell,
    collections::BTreeMap,
    ffi::{c_int, c_void},
    ptr,
};
pub type OwnerFailure = unsafe extern "C" fn(*mut ffi::request_st, *mut c_void, c_int) -> c_int;
#[derive(Clone, Copy)]
struct Owner {
    data: usize,
    callback: OwnerFailure,
}
thread_local! {static OWNERS:RefCell<BTreeMap<usize,Owner>>=const{RefCell::new(BTreeMap::new())};}
unsafe extern "C" {
    static mut log_con_jqueue: *mut ffi::connection;
}
/// Register a thread-local failure callback for one native request identity.
///
/// # Safety
/// `r` must be a live request with a valid selected-SDK connection on its host thread, which must
/// also perform lookups/removal. After successful registration, `data` and the non-unwinding C
/// callback must stay valid for every invocation until removal and any active callback finish. The
/// callback must accept that exact request/data pair and follow host aliasing/lifecycle rules. Do
/// not free or reuse registered identities early.
#[no_mangle]
pub unsafe extern "C" fn msconnector_lighttpd_register_body_failure_owner(
    r: *mut ffi::request_st,
    data: *mut c_void,
    callback: Option<OwnerFailure>,
) -> c_int {
    guard_int(|| {
        unsafe {
            validate(r)?;
        }
        if data.is_null() {
            return Err(Fault::Host);
        }
        let callback = callback.ok_or(Fault::Host)?;
        OWNERS.with(|all| {
            let mut all = all.borrow_mut();
            if all.contains_key(&(r as usize)) {
                return Err(Fault::Host);
            }
            all.insert(
                r as usize,
                Owner {
                    data: data as usize,
                    callback,
                },
            );
            Ok(0)
        })
    })
}
/// Remove only the registration matching the supplied request/data identities.
///
/// # Safety
/// Use the original request/data identity pair on the registering thread; do not substitute
/// addresses reused for another live owner. This function compares identities without dereferencing
/// or freeing them. Keep actually registered callback/data alive while an entry or active
/// invocation remains; an error can leave the original registration intact.
#[no_mangle]
pub unsafe extern "C" fn msconnector_lighttpd_unregister_body_failure_owner(
    r: *mut ffi::request_st,
    data: *mut c_void,
) -> c_int {
    guard_int(|| {
        if r.is_null() || data.is_null() {
            return Err(Fault::Host);
        }
        OWNERS.with(|all| {
            let mut all = all.borrow_mut();
            if let Some(owner) = all.get(&(r as usize)) {
                if owner.data != data as usize {
                    return Err(Fault::Host);
                }
                all.remove(&(r as usize));
            }
            Ok(0)
        })
    })
}
struct NativeFailure {
    r: *mut ffi::request_st,
}
impl FailureHost for NativeFailure {
    fn owner_failure(&mut self, cause: Cause) -> Result<Option<OwnerOutcome>, Fault> {
        let entry = OWNERS.with(|all| all.borrow().get(&(self.r as usize)).copied());
        let Some(owner) = entry else { return Ok(None) };
        // Synchronous owner callback holds the real Core ContextSlot/State. It must
        // release its Rust context borrow before calling existing technical_failure.
        match unsafe { (owner.callback)(self.r, owner.data as *mut c_void, cause as c_int) } {
            1 => Ok(Some(OwnerOutcome::ErrorResponse)),
            2 => Ok(Some(OwnerOutcome::Abort)),
            _ => Err(Fault::Host),
        }
    }
    fn retain_error_response(&mut self) -> Result<(), Fault> {
        unsafe {
            validate(self.r)?;
            // This is a real response produced by the owner using Core's error policy;
            // queue lengths/header-buffer presence are not used to infer commitment.
            if (*self.r).http_status < 400 || !(*self.r).handler_module.is_null() {
                return Err(Fault::Host);
            }
            (*self.r).resp_body_entity_hook_eos_sent = 1; // terminal guard, not a normal EOS callback
            (*self.r).resp_decode_chunked = 0;
            (*self.r).resp_send_chunked = 0;
            // The real connection state machine renders status/error documents
            // via HANDLE_REQUEST. RESPONSE_START is only a transient comment,
            // not a switch arm; remaining in WRITE could skip regeneration.
            (*self.r).state = ffi::request_state_t_CON_STATE_HANDLE_REQUEST;
            Ok(())
        }
    }
    fn abort_transport(&mut self) -> Result<(), Fault> {
        unsafe {
            validate(self.r)?;
            let written = (*self.r).write_queue.bytes_out;
            if written < 0 {
                return Err(Fault::Range);
            }
            ffi::chunkqueue_reset(ptr::addr_of_mut!((*self.r).write_queue));
            (*self.r).write_queue.bytes_in = written;
            (*self.r).write_queue.bytes_out = written;
            (*self.r).handler_module = ptr::null_mut();
            (*self.r).keep_alive = 0;
            (*self.r).resp_send_chunked = 0;
            (*self.r).resp_decode_chunked = 0;
            (*self.r).resp_body_entity_hook_eos_sent = 1;
            (*self.r).resp_body_finished = 2;
            (*self.r).state = ffi::request_state_t_CON_STATE_ERROR;
            Ok(())
        }
    }
    fn schedule(&mut self) -> Result<(), Fault> {
        unsafe {
            let con = validate(self.r)?;
            // Exact connection_jq_append macro from the unchanged external base.h.
            if (*con).jqnext.is_null() {
                (*con).jqnext = log_con_jqueue;
                log_con_jqueue = con;
            }
            Ok(())
        }
    }
}
/// Apply the original owner error response or abort the native transport.
///
/// # Safety
/// `r`, its connection and reachable queues must be live mutable SDK objects on the host event-loop
/// thread, which also owns the job-queue globals. Registered callback/data must stay valid through
/// this synchronous call and must not unwind through C. Queue reset/error callbacks may release
/// storage. Hold no conflicting Rust references and keep the request alive until return.
#[no_mangle]
pub unsafe extern "C" fn msconnector_lighttpd_host_body_error(
    r: *mut ffi::request_st,
    cause: c_int,
) {
    let cause = match cause {
        1 => Cause::Hook,
        2 => Cause::Io,
        3 => Cause::Range,
        4 => Cause::Panic,
        _ => Cause::Protocol,
    };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        policy::fail_body(&mut NativeFailure { r }, cause)
    }));
    if !matches!(result, Ok(Ok(()))) {
        // A failed owner/adapter never becomes successful output. This second path
        // has concrete host effect and is not an optimistic no-op fallback.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut host = NativeFailure { r };
            host.abort_transport()?;
            host.schedule()
        }));
    }
}

#[cfg(test)]
mod owner_registry_tests {
    use super::*;

    #[derive(Default)]
    struct Calls {
        request: usize,
        cause: c_int,
        count: usize,
    }

    unsafe extern "C" fn record_owner(
        request: *mut ffi::request_st,
        data: *mut c_void,
        cause: c_int,
    ) -> c_int {
        let calls = unsafe { &mut *data.cast::<Calls>() };
        calls.request = request as usize;
        calls.cause = cause;
        calls.count += 1;
        1
    }

    #[test]
    fn original_owner_survives_duplicate_registration_and_wrong_owner_reset() {
        let mut connection = ffi::connection::default();
        let mut request = ffi::request_st {
            con: &mut connection,
            ..Default::default()
        };
        let r = &mut request as *mut _;
        let mut original = Calls::default();
        let mut other = Calls::default();
        let data = (&mut original as *mut Calls).cast();
        let wrong = (&mut other as *mut Calls).cast();
        unsafe {
            assert_eq!(
                msconnector_lighttpd_register_body_failure_owner(r, data, Some(record_owner)),
                0
            );
            assert_eq!(
                msconnector_lighttpd_register_body_failure_owner(r, wrong, Some(record_owner)),
                -1
            );
            assert_eq!(
                msconnector_lighttpd_unregister_body_failure_owner(r, wrong),
                -1
            );
        }
        assert!(matches!(
            NativeFailure { r }.owner_failure(Cause::Io),
            Ok(Some(OwnerOutcome::ErrorResponse))
        ));
        assert_eq!(
            (original.request, original.cause, original.count),
            (r as usize, Cause::Io as c_int, 1)
        );
        assert_eq!(other.count, 0);
        unsafe {
            assert_eq!(
                msconnector_lighttpd_unregister_body_failure_owner(r, data),
                0
            );
        }
        assert!(matches!(
            NativeFailure { r }.owner_failure(Cause::Io),
            Ok(None)
        ));
        unsafe {
            assert_eq!(
                msconnector_lighttpd_unregister_body_failure_owner(r, data),
                0
            );
        }
    }

    unsafe extern "C" fn reset_during_callback(
        request: *mut ffi::request_st,
        data: *mut c_void,
        cause: c_int,
    ) -> c_int {
        unsafe {
            record_owner(request, data, cause);
        }
        if unsafe { msconnector_lighttpd_unregister_body_failure_owner(request, data) } == 0 {
            2
        } else {
            -1
        }
    }

    #[test]
    fn copied_owner_callback_can_unregister_without_a_live_registry_borrow() {
        let mut connection = ffi::connection::default();
        let mut request = ffi::request_st {
            con: &mut connection,
            ..Default::default()
        };
        let r = &mut request as *mut _;
        let mut calls = Calls::default();
        let data = (&mut calls as *mut Calls).cast();
        unsafe {
            assert_eq!(
                msconnector_lighttpd_register_body_failure_owner(
                    r,
                    data,
                    Some(reset_during_callback)
                ),
                0
            );
        }
        assert!(matches!(
            NativeFailure { r }.owner_failure(Cause::Hook),
            Ok(Some(OwnerOutcome::Abort))
        ));
        assert_eq!((calls.request, calls.count), (r as usize, 1));
        assert!(matches!(
            NativeFailure { r }.owner_failure(Cause::Hook),
            Ok(None)
        ));
    }

    #[test]
    fn body_failure_lookup_does_not_transfer_an_owner_to_another_request() {
        let mut connection = ffi::connection::default();
        let mut first = ffi::request_st {
            con: &mut connection,
            ..Default::default()
        };
        let mut second = ffi::request_st {
            con: &mut connection,
            ..Default::default()
        };
        let r = &mut first as *mut _;
        let mut calls = Calls::default();
        let data = (&mut calls as *mut Calls).cast();
        unsafe {
            assert_eq!(
                msconnector_lighttpd_register_body_failure_owner(r, data, Some(record_owner)),
                0
            );
        }
        assert!(matches!(
            NativeFailure { r: &mut second }.owner_failure(Cause::Protocol),
            Ok(None)
        ));
        assert_eq!(calls.count, 0);
        assert!(matches!(
            NativeFailure { r }.owner_failure(Cause::Protocol),
            Ok(Some(OwnerOutcome::ErrorResponse))
        ));
        assert_eq!((calls.request, calls.count), (r as usize, 1));
        unsafe {
            assert_eq!(
                msconnector_lighttpd_unregister_body_failure_owner(r, data),
                0
            );
        }
    }
}
