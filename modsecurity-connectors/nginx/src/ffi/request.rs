// SPDX-License-Identifier: Apache-2.0
//! Request borrowing, asynchronous body callback and pool cleanup boundary.
use super::*;
use crate::ctx::{BodyState, NgxRequestCtx};
use modsecurity_core::{
    decision::{self, OwnedDecision},
    decision_action::{self, DecisionAction},
    error::{self, Error, ErrorCode},
    request::{Endpoint, Request},
    resource_limits::ResourceLimits,
    runtime::connector_runtime::HostAction,
};
use std::{
    fs::File,
    io,
    net::{Ipv4Addr, Ipv6Addr},
    os::{fd::BorrowedFd, unix::fs::FileExt},
    slice,
};
use zeroize::Zeroizing;

pub(super) unsafe fn bytes(value: &ngx_str_t) -> Result<&[u8], Error> {
    if value.len == 0 {
        return Ok(&[]);
    }
    if value.data.is_null() || value.len > isize::MAX as usize {
        return Err(host_error());
    }
    // SAFETY: NGINX strings borrow initialized bytes in the live callback's
    // pool. Their length is not a C-string length; embedded/non-UTF-8 bytes stay.
    Ok(unsafe { slice::from_raw_parts(value.data, value.len) })
}
fn host_error() -> Error {
    Error::with(
        ErrorCode::HostApiFailure,
        "invalid native NGINX input",
        "nginx",
    )
}

type HeaderPairs<'a> = Vec<(&'a [u8], Option<&'a [u8]>)>;

pub(super) unsafe fn header_pairs(list: &ngx_list_t) -> Result<HeaderPairs<'_>, Error> {
    let limits = ResourceLimits::new();
    let mut total = 0usize;
    let mut pairs = Vec::new();
    let mut part: *const ngx_list_part_t = &list.part;
    while let Some(current) = unsafe { part.as_ref() } {
        if current.nelts > limits.max_header_count || (current.nelts != 0 && current.elts.is_null())
        {
            return Err(host_error());
        }
        for index in 0..current.nelts {
            let item = unsafe { &*current.elts.cast::<ngx_table_elt_t>().add(index) };
            if item.hash == 0 {
                continue;
            }
            total = total
                .checked_add(item.key.len)
                .and_then(|v| v.checked_add(item.value.len))
                .ok_or_else(host_error)?;
            if pairs.len() >= limits.max_header_count || total > limits.max_total_header_bytes {
                return Err(host_error());
            }
            pairs.push((
                unsafe { bytes(&item.key)? },
                Some(unsafe { bytes(&item.value)? }),
            ));
        }
        part = current.next;
    }
    Ok(pairs)
}

/// The slot can be cleared by an internal redirect. The pool cleanup record
/// remains, keyed by the exact request pointer, so subrequests sharing a pool
/// cannot adopt their parent's native transaction.
pub(super) unsafe fn context(r: *mut ngx_http_request_t) -> *mut NgxRequestCtx {
    if r.is_null() {
        return ptr::null_mut();
    }
    unsafe {
        let slot = (*r).ctx.add(Module::module().ctx_index);
        let current = (*slot).cast::<NgxRequestCtx>();
        if !current.is_null() && (*current).request == r as usize {
            return current;
        }
        let mut cleanup = (*(*r).pool).cleanup;
        while let Some(entry) = cleanup.as_ref() {
            if entry.handler.is_some_and(|handler| {
                std::ptr::fn_addr_eq(
                    handler,
                    cleanup_context as unsafe extern "C" fn(*mut c_void),
                )
            }) {
                let saved = entry.data.cast::<NgxRequestCtx>();
                if !saved.is_null() && (*saved).request == r as usize {
                    *slot = saved.cast();
                    return saved;
                }
            }
            cleanup = entry.next;
        }
    }
    ptr::null_mut()
}
unsafe extern "C" fn cleanup_context(data: *mut c_void) {
    if !data.is_null() {
        // SAFETY: exactly one pool cleanup owns the Box; a redirected request
        // only reattaches a borrowed slot and never registers a second owner.
        let _ = catch_unwind(AssertUnwindSafe(|| unsafe {
            drop(Box::from_raw(data.cast::<NgxRequestCtx>()))
        }));
    }
}

unsafe fn address(address: *const libc::sockaddr) -> Result<(String, i32), Error> {
    if address.is_null() {
        return Err(host_error());
    }
    unsafe {
        match i32::from((*address).sa_family) {
            libc::AF_INET => {
                let a = &*address.cast::<libc::sockaddr_in>();
                Ok((
                    Ipv4Addr::from(a.sin_addr.s_addr.to_ne_bytes()).to_string(),
                    i32::from(u16::from_be(a.sin_port)),
                ))
            }
            libc::AF_INET6 => {
                let a = &*address.cast::<libc::sockaddr_in6>();
                Ok((
                    Ipv6Addr::from(a.sin6_addr.s6_addr).to_string(),
                    i32::from(u16::from_be(a.sin6_port)),
                ))
            }
            _ => Err(host_error()),
        }
    }
}

unsafe fn begin(r: *mut ngx_http_request_t, location: &NgxLocConf) -> Result<NgxRequestCtx, Error> {
    let (runtime, host_id) = WORKER.with(|slot| {
        let mut slot = slot.borrow_mut();
        let worker = slot.as_mut().ok_or_else(host_error)?;
        let runtime = Rc::clone(
            worker
                .runtimes
                .get(location.runtime_id.ok_or_else(host_error)?)
                .ok_or_else(host_error)?,
        );
        worker.next_request = worker.next_request.checked_add(1).ok_or_else(host_error)?;
        Ok::<_, Error>((
            runtime,
            format!("ngx-{}-{}", std::process::id(), worker.next_request),
        ))
    })?;
    unsafe {
        let connection = (*r).connection;
        if connection.is_null()
            || ngx_connection_local_sockaddr(connection, ptr::null_mut(), 0) != NGX_OK as _
        {
            return Err(host_error());
        }
        let (client, client_port) = address((*connection).sockaddr.cast())?;
        let (server, server_port) = address((*connection).local_sockaddr.cast())?;
        let pairs = header_pairs(&(*r).headers_in.headers)?;
        let headers = crate::headers::to_core_headers(&pairs);
        if !crate::headers::check_header_budget(&headers) {
            return Err(host_error());
        }
        let method = std::str::from_utf8(bytes(&(*r).method_name)?).map_err(|_| host_error())?;
        let version = bytes(&(*r).http_protocol)?;
        let uri = bytes(&(*r).unparsed_uri)?;
        let hostname = headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case(b"host"))
            .and_then(|h| h.value)
            .filter(|v| !v.is_empty())
            .unwrap_or(bytes(&(*r).headers_in.server)?);
        let request = Request {
            method: Some(method),
            uri: Some(uri),
            http_version: Some(version),
            hostname: Some(hostname),
            headers: &headers,
            client: Endpoint {
                address: Some(&client),
                port: client_port,
            },
            server: Endpoint {
                address: Some(&server),
                port: server_port,
            },
            ..Request::new()
        };
        NgxRequestCtx::begin(
            r as usize,
            runtime,
            &request,
            &host_id,
            location.engine_call_budget_ms.unwrap_or(0),
            location.event_run_id.as_deref(),
        )
    }
}

pub(super) unsafe extern "C" fn access(r: *mut ngx_http_request_t) -> ngx_int_t {
    catch_unwind(AssertUnwindSafe(|| unsafe { access_inner(r) })).unwrap_or(500)
}
unsafe fn access_inner(r: *mut ngx_http_request_t) -> ngx_int_t {
    if r.is_null() {
        return 500;
    }
    unsafe {
        let mut saved = context(r);
        if saved.is_null() {
            let location = *(*r).loc_conf.add(Module::module().ctx_index);
            let Some(location) = location.cast::<NgxLocConf>().as_ref() else {
                return 500;
            };
            if location.enable != Some(true) {
                return NGX_DECLINED as _;
            }
            let ctx = match begin(r, location) {
                Ok(ctx) => ctx,
                Err(error) => return error::http_status(error.code) as _,
            };
            let cleanup = ngx_pool_cleanup_add((*r).pool, 0);
            if cleanup.is_null() {
                return 500;
            }
            saved = Box::into_raw(Box::new(ctx));
            (*cleanup).data = saved.cast();
            (*cleanup).handler = Some(cleanup_context);
            *(*r).ctx.add(Module::module().ctx_index) = saved.cast();
            if (*saved).terminal.is_some() {
                (*saved).decision_applied = true;
                return decision_status(r, saved);
            }
            // No Rust context reference crosses the potentially synchronous
            // callback. The callback balances NGINX's body-reader reference.
            let result = ngx_http_read_client_request_body(r, Some(body_ready));
            if result == NGX_ERROR as _ || result >= NGX_HTTP_SPECIAL_RESPONSE as _ {
                (*saved).failed = true;
                (*saved).failure_status = if result >= 300 { result as i32 } else { 500 };
                let _ = (*saved)
                    .session
                    .with_dependent_mut(|_, tx| tx.finish_host_rejected_request_body());
                (*saved).finished = true;
                return result;
            }
            if (*saved).body != BodyState::Ready {
                (*saved).body = BodyState::Waiting;
                return NGX_DONE as _;
            }
        }
        if (*saved).failed {
            return (*saved).failure_status as _;
        }
        if (*saved).terminal.is_some() {
            if (*saved).decision_applied {
                return NGX_DECLINED as _;
            }
            (*saved).decision_applied = true;
            return decision_status(r, saved);
        }
        if (*saved).body == BodyState::Ready {
            NGX_DECLINED as _
        } else {
            NGX_DONE as _
        }
    }
}

unsafe extern "C" fn body_ready(r: *mut ngx_http_request_t) {
    // Preserve the entry phase without borrowing across callback work: the
    // inner path may already have marked the context Ready before unwinding.
    let starting = unsafe {
        let saved = context(r);
        (!saved.is_null() && (*saved).body == BodyState::Starting).then_some(saved)
    };
    let result = catch_unwind(AssertUnwindSafe(|| unsafe { body_ready_inner(r) }));
    if result.is_err() && !r.is_null() {
        if let Some(saved) = starting {
            // The initiating access_inner still owns this synchronous path
            // and returns the failure status to NGINX after the callback.
            unsafe {
                (*saved).failed = true;
                (*saved).failure_status = 500;
                (*saved).body = BodyState::Ready;
            }
        } else {
            unsafe { ngx_http_finalize_request(r, 500) };
        }
    }
}
unsafe fn body_ready_inner(r: *mut ngx_http_request_t) {
    if r.is_null() {
        return;
    }
    unsafe {
        let saved = context(r);
        let main = (*r).main;
        if !main.is_null() && (*main).count() != 0 {
            (*main).set_count((*main).count() - 1);
        }
        if saved.is_null() {
            ngx_http_finalize_request(r, 500);
            return;
        }
        let waiting = (*saved).body == BodyState::Waiting;
        let result = (|| {
            if !(*r).request_body.is_null() {
                visit_chain((*(*r).request_body).bufs, |chunk| {
                    (*saved).engine_call(|tx| tx.append_request_body_chunk(chunk))
                })?;
            }
            let mut decision = OwnedDecision::new();
            (*saved).engine_call(|tx| tx.finish_request_body(&mut decision))?;
            if decision::is_disruptive(Some(&decision.view())) {
                (*saved).terminal = Some(decision);
            }
            Ok::<_, Error>(())
        })();
        if let Err(error) = result {
            (*saved).failed = true;
            (*saved).failure_status = error::http_status(error.code);
        }
        (*saved).body = BodyState::Ready;
        if waiting {
            (*r).write_event_handler = Some(ngx_http_core_run_phases);
            ngx_http_core_run_phases(r);
        }
    }
}

/// Borrow memory buffers directly. File buffers are read through a duplicated
/// existing descriptor in fixed, zeroized chunks; no temporary pathname is
/// reopened and neither NGINX's offsets nor its buffers are consumed here.
pub(super) unsafe fn visit_chain(
    mut chain: *mut ngx_chain_t,
    mut visit: impl FnMut(&[u8]) -> Result<(), Error>,
) -> Result<(), Error> {
    let mut count = 0usize;
    while let Some(link) = unsafe { chain.as_ref() } {
        count += 1;
        if count > 65_536 {
            return Err(host_error());
        }
        let Some(buffer) = (unsafe { link.buf.as_ref() }) else {
            return Err(host_error());
        };
        if buffer.temporary() != 0 || buffer.memory() != 0 || buffer.mmap() != 0 {
            if buffer.pos.is_null() || buffer.last.is_null() {
                return Err(host_error());
            }
            let length = unsafe { buffer.last.offset_from(buffer.pos) };
            if length < 0 {
                return Err(host_error());
            }
            for chunk in
                unsafe { slice::from_raw_parts(buffer.pos, length as usize) }.chunks(16_384)
            {
                visit(chunk)?;
            }
        } else if buffer.in_file() != 0 {
            let Some(file) = (unsafe { buffer.file.as_ref() }) else {
                return Err(host_error());
            };
            if file.fd < 0 || buffer.file_pos < 0 || buffer.file_last < buffer.file_pos {
                return Err(host_error());
            }
            let fd = unsafe { BorrowedFd::borrow_raw(file.fd) }
                .try_clone_to_owned()
                .map_err(|_| host_error())?;
            let file = File::from(fd);
            let mut offset = buffer.file_pos as u64;
            let end = buffer.file_last as u64;
            let mut scratch = Zeroizing::new([0u8; 16_384]);
            while offset < end {
                let length = (end - offset).min(scratch.len() as u64) as usize;
                let read = loop {
                    match file.read_at(&mut scratch[..length], offset) {
                        Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                        result => break result.map_err(|_| host_error())?,
                    }
                };
                if read == 0 {
                    return Err(host_error());
                }
                visit(&scratch[..read])?;
                offset += read as u64;
            }
        }
        chain = link.next;
    }
    Ok(())
}

pub(super) unsafe fn decision_status(
    r: *mut ngx_http_request_t,
    saved: *mut NgxRequestCtx,
) -> ngx_int_t {
    unsafe {
        let Some(owned) = (*saved).terminal.as_ref() else {
            return 500;
        };
        let decision = owned.view();
        match decision_action::from_decision(Some(&decision)) {
            DecisionAction::Redirect => {
                let Some(url) = decision.redirect_url.filter(|v| {
                    !v.is_empty()
                        && v.len() <= 2048
                        && !v.bytes().any(|b| matches!(b, 0 | b'\r' | b'\n'))
                }) else {
                    return 500;
                };
                let request = ngx::http::Request::from_ngx_http_request(r);
                if request.add_header_out("Location", url).is_none() {
                    return 500;
                }
                // The built-in header filter must recognize the Location slot.
                let list = &mut (*r).headers_out.headers;
                let mut part = &mut list.part as *mut ngx_list_part_t;
                while let Some(p) = part.as_mut() {
                    for i in 0..p.nelts {
                        let header = p.elts.cast::<ngx_table_elt_t>().add(i);
                        if bytes(&(*header).key).is_ok_and(|v| v.eq_ignore_ascii_case(b"location"))
                        {
                            (*r).headers_out.location = header;
                        }
                    }
                    part = p.next;
                }
                decision.http_status as _
            }
            DecisionAction::Drop
            | DecisionAction::AbortConnection
            | DecisionAction::StreamReset => NGX_HTTP_CLOSE as _,
            DecisionAction::Deny | DecisionAction::RateLimit => decision.http_status as _,
            DecisionAction::Unsupported => 501,
            DecisionAction::Error => 500,
            DecisionAction::Allow | DecisionAction::LogOnly => NGX_DECLINED as _,
        }
    }
}

pub(super) unsafe extern "C" fn log(r: *mut ngx_http_request_t) -> ngx_int_t {
    catch_unwind(AssertUnwindSafe(|| unsafe {
        let saved = context(r);
        if saved.is_null() {
            return NGX_OK as _;
        }
        if let Some(owned) = (*saved).terminal.as_ref() {
            let decision = owned.view();
            let action = decision_action::from_decision(Some(&decision));
            if matches!(
                action,
                DecisionAction::Deny | DecisionAction::RateLimit | DecisionAction::Redirect
            ) && (*r).header_sent() != 0
                && (*r).headers_out.status == decision.http_status as usize
            {
                let _ = (*saved).session.with_dependent_mut(|_, tx| {
                    tx.record_host_action(
                        &decision,
                        HostAction {
                            actual_action: if action == DecisionAction::RateLimit {
                                DecisionAction::Deny
                            } else {
                                action
                            },
                            visible_http_status: decision.http_status,
                            transport_result: "http_status",
                            connection_aborted: false,
                        },
                    )
                });
            }
        }
        if !(*saved).response_eos && (*saved).terminal.is_none() && !(*saved).failed {
            let _ = (*saved)
                .session
                .with_dependent_mut(|_, tx| tx.cancel(false));
        }
        match (*saved).finish() {
            Ok(()) => NGX_OK as _,
            Err(_) => NGX_ERROR as _,
        }
    }))
    .unwrap_or(NGX_ERROR as _)
}
