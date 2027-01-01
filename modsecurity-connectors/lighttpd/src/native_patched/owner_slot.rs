// SPDX-License-Identifier: Apache-2.0
//! Std-only Box ownership for synchronous request-slot publication and reset.

use std::{
    ffi::{c_int, c_void},
    ptr,
};

/// Publish one Box only after registration succeeds.
///
/// # Safety
/// `target` must be null or point to an exclusively accessible native slot.
/// A non-null slot value must have its existing owner; this function never
/// takes that ownership. `register` must not publish into or invalidate the
/// slot. After success, the caller must take the exact Box once through reset.
pub(crate) unsafe fn publish_request_owner<T>(
    target: *mut *mut c_void,
    owner: Box<T>,
    register: impl FnOnce() -> c_int,
) -> Result<(), ()> {
    if target.is_null() || !unsafe { *target }.is_null() {
        return Err(());
    }
    if register() != 0 {
        return Err(());
    }
    unsafe { *target = Box::into_raw(owner).cast() };
    Ok(())
}

// Take exclusive Box ownership before registry detachment. A foreign registry
// entry may reject detachment, but must never prevent this owner's own cleanup.
/// Clear the native slot before detaching its registry entry and finishing.
///
/// # Safety
/// `target` must be null or point to an exclusively accessible native slot.
/// Every non-null value must be the live pointer returned by publishing one
/// Box<T>, with no other Box owner. `unregister` and `finish` must not restore
/// the slot or access its taken allocation through a stale native pointer.
pub(crate) unsafe fn reset_request_owner<T>(
    target: *mut *mut c_void,
    unregister: impl FnOnce() -> c_int,
    finish: impl FnOnce(Box<T>) -> Result<(), ()>,
) -> Result<(), ()> {
    if target.is_null() {
        return Err(());
    }
    let pointer = unsafe { ptr::replace(target, ptr::null_mut()) }.cast::<T>();
    let owner = if pointer.is_null() {
        None
    } else {
        Some(unsafe { Box::from_raw(pointer) })
    };
    let detached = unregister();
    let finished = match owner {
        Some(owner) => finish(owner),
        None => Ok(()),
    };
    if detached != 0 {
        Err(())
    } else {
        finished
    }
}
