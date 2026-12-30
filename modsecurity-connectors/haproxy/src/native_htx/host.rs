// SPDX-License-Identifier: Apache-2.0
//! Actual frontend socket metadata through the selected SDK declarations.

use super::ffi;
use std::{
    mem::{offset_of, size_of},
    ptr,
};

pub(super) struct Endpoint {
    pub(super) address: String,
    pub(super) port: u16,
}

/// SAFETY: address is a live selected-SDK sockaddr_storage supplied by the
/// current host callback, or a stack copy produced by its socket getter.
unsafe fn format(address: *const ffi::sockaddr_storage) -> Result<Endpoint, ()> {
    let address_ref = unsafe { address.as_ref() }.ok_or(())?;
    let mut text = [0u8; 46];
    if unsafe { ffi::addr_to_str(address, text.as_mut_ptr().cast(), text.len() as i32) } <= 0 {
        return Err(());
    }
    let length = text.iter().position(|byte| *byte == 0).ok_or(())?;
    let address_text = std::str::from_utf8(&text[..length])
        .map_err(|_| ())?
        .to_owned();
    if address_text.is_empty() {
        return Err(());
    }
    // get_host_port is an SDK inline. These established Linux libc socket
    // types preserve its network-order port handling; non-IP families use0.
    let port = match i32::from(address_ref.ss_family) {
        libc::AF_INET => u16::from_be(unsafe { (*address.cast::<libc::sockaddr_in>()).sin_port }),
        libc::AF_INET6 => {
            u16::from_be(unsafe { (*address.cast::<libc::sockaddr_in6>()).sin6_port })
        }
        _ => 0,
    };
    Ok(Endpoint {
        address: address_text,
        port,
    })
}

/// Mirrors sc_src/sc_dst's precedence using generated offsets and the actual
/// protocol getter. It does not invent an endpoint or rewrite host caches.
/// SAFETY: stream/session/frontend belong to the current HAProxy callback.
pub(super) unsafe fn endpoint(stream: *mut ffi::stream, source: bool) -> Result<Endpoint, ()> {
    let stream_ref = unsafe { stream.as_ref() }.ok_or(())?;
    let front = unsafe { stream_ref.scf.as_ref() }.ok_or(())?;
    if front.flags & ffi::sc_flags_SC_FL_ISBACK != 0 {
        return Err(());
    }
    let cached = if source { front.src } else { front.dst };
    if !cached.is_null() {
        return unsafe { format(cached) };
    }
    let session = unsafe { stream_ref.sess.as_ref() }.ok_or(())?;
    let cached = if source { session.src } else { session.dst };
    if !cached.is_null() {
        return unsafe { format(cached) };
    }
    let origin = session.origin;
    if origin.is_null() || unsafe { *origin } != ffi::obj_type_OBJ_TYPE_CONN {
        return Err(());
    }
    let connection = unsafe {
        origin
            .cast::<u8>()
            .sub(offset_of!(ffi::connection, obj_type))
            .cast::<ffi::connection>()
    };
    let (cached, flags, control_pointer, target, descriptor) = {
        let connection_ref = unsafe { connection.as_ref() }.ok_or(())?;
        (
            if source {
                connection_ref.src
            } else {
                connection_ref.dst
            },
            connection_ref.flags,
            connection_ref.ctrl,
            connection_ref.target,
            unsafe { connection_ref.handle.fd },
        )
    };
    if !cached.is_null() {
        return unsafe { format(cached) };
    }
    if flags & ffi::CO_FL_CTRL_READY == 0 {
        return Err(());
    }
    let (special, protocol_type, family_pointer) = {
        let control = unsafe { control_pointer.as_ref() }.ok_or(())?;
        (
            if source {
                control.get_src
            } else {
                control.get_dst
            },
            control.proto_type,
            control.fam,
        )
    };
    let outbound =
        i32::from(target.is_null() || unsafe { *target } != ffi::obj_type_OBJ_TYPE_LISTENER);
    let family_getter = unsafe { family_pointer.as_ref() }.and_then(|family| {
        if source {
            family.get_src
        } else {
            family.get_dst
        }
    });
    let mut address = ffi::sockaddr_storage::default();
    let length = size_of::<ffi::sockaddr_storage>()
        .try_into()
        .map_err(|_| ())?;
    if special.is_some_and(|get| unsafe {
        get(connection, ptr::addr_of_mut!(address).cast(), length) != -1
    }) {
        return unsafe { format(&address) };
    }
    if protocol_type != ffi::proto_type_PROTO_TYPE_STREAM || flags & ffi::CO_FL_FDLESS != 0 {
        return Err(());
    }
    let get = family_getter.ok_or(())?;
    if unsafe {
        get(
            descriptor,
            ptr::addr_of_mut!(address).cast(),
            length,
            outbound,
        )
    } == -1
    {
        return Err(());
    }
    unsafe { format(&address) }
}

/// The first direct integration admits one actual host execution thread.
/// This is a startup guard, not a claim of worker/multicore support.
pub(super) fn single_thread() -> bool {
    unsafe { (*ptr::addr_of!(ffi::global)).nbthread == 1 }
}
