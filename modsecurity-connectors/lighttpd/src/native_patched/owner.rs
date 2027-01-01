// SPDX-License-Identifier: Apache-2.0
//! Actual Rust-host ABI-2 owner attachment, failure callback and reset.

use super::owner_slot::{publish_request_owner, reset_request_owner};
use super::{
    context, ffi, output_state, slot, state, synchronize_commit, technical_failure, BodyMode,
    ContextSlot, ERROR, GO,
};
use std::{
    ffi::{c_int, c_void},
    panic::{catch_unwind, AssertUnwindSafe},
};

unsafe extern "C" {
    fn msconnector_lighttpd_register_body_failure_owner(
        request: *mut ffi::request_st,
        data: *mut c_void,
        callback: Option<unsafe extern "C" fn(*mut ffi::request_st, *mut c_void, c_int) -> c_int>,
    ) -> c_int;
    fn msconnector_lighttpd_unregister_body_failure_owner(
        request: *mut ffi::request_st,
        data: *mut c_void,
    ) -> c_int;
}

fn body_failure_owner_outcome(committed: bool, status: c_int, has_handler: bool) -> c_int {
    if !committed && status >= 400 && !has_handler {
        1
    } else {
        2
    }
}

unsafe extern "C" fn native_body_failure_owner(
    request: *mut ffi::request_st,
    data: *mut c_void,
    cause: c_int,
) -> c_int {
    catch_unwind(AssertUnwindSafe(|| -> Result<c_int, ()> {
        if request.is_null() || !(1..=5).contains(&cause) {
            return Err(());
        }
        let owner = unsafe { context(request, data) }?.ok_or(())?;
        let (committed, already_failed) = {
            let context = owner.try_borrow().map_err(|_| ())?;
            (
                unsafe { output_state(request, &context) }?.0,
                context.failed && context.terminal,
            )
        };
        // guarded_body may already have selected the real configured error
        // response before returning BODY_ERROR to a void file/body caller.
        // Retain that response, without recording a second Core failure.
        if already_failed {
            let native = unsafe { &*request };
            return Ok(body_failure_owner_outcome(
                committed,
                native.http_status,
                !native.handler_module.is_null(),
            ));
        }
        // No context borrow remains over the existing technical-failure path.
        // It records actual commit/Core failure and uses the configured status.
        let result = unsafe { technical_failure(request, data) };
        if committed || result == ERROR {
            return Ok(2); // host adapter must physically abort
        }
        let native = unsafe { &*request };
        Ok(body_failure_owner_outcome(
            committed,
            native.http_status,
            !native.handler_module.is_null(),
        ))
    }))
    .ok()
    .and_then(Result::ok)
    .unwrap_or(2)
}

pub(super) unsafe fn publish_request_context(
    request: *mut ffi::request_st,
    data: *mut c_void,
    target: *mut *mut c_void,
    context: ContextSlot,
) -> Result<(), ()> {
    // The host registry registers synchronously without invoking the callback.
    // Keep ownership local until the real host accepts this exact request/data.
    let register = || unsafe {
        msconnector_lighttpd_register_body_failure_owner(
            request,
            data,
            Some(native_body_failure_owner),
        )
    };
    unsafe { publish_request_owner(target, Box::new(context), register) }
}

pub(super) unsafe extern "C" fn request_reset(
    request: *mut ffi::request_st,
    data: *mut c_void,
) -> ffi::handler_t {
    // Reset owns exactly one Box; remove the host slot before any destructor
    // runs. Other synchronous callbacks retain their own safe Rc if reentered.
    match catch_unwind(AssertUnwindSafe(|| -> Result<(), ()> {
        let _state = unsafe { state(data) }?;
        let slot = unsafe { slot(request, data) }?;
        let unregister =
            || unsafe { msconnector_lighttpd_unregister_body_failure_owner(request, data) };
        let finish = |context: Box<ContextSlot>| {
            let mut context = context.try_borrow_mut().map_err(|_| ())?;
            if context.gate_rejected {
                return context
                    .session
                    .with_transaction_mut(|tx| tx.finish_host_rejected_request_body())
                    .map_err(|_| ());
            }
            if !context.terminal
                && context.response_started
                && !context.response_done
                && context
                    .engine
                    .configuration()
                    .body_policy()
                    .response_body_mode
                    == BodyMode::None
            {
                unsafe { synchronize_commit(request, &mut context) }?;
                context
                    .session
                    .with_transaction_mut(|tx| tx.finish_unobserved_response_body())
                    .map_err(|_| ())?;
                context.response_done = true;
            }
            if context.terminal || context.response_done {
                context
                    .session
                    .with_transaction_mut(|tx| tx.finish())
                    .map_err(|_| ())
            } else {
                // HostSession records an unknown connector failure on unfinished
                // drop. Reset neither invents client failure nor synthesizes EOS.
                Err(())
            }
        };
        unsafe { reset_request_owner(slot, unregister, finish) }
    })) {
        Ok(Ok(())) => GO,
        _ => ERROR,
    }
}

#[cfg(test)]
#[path = "owner_tests.rs"]
mod tests;
