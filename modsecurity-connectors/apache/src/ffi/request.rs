// SPDX-License-Identifier: Apache-2.0
//! Host metadata borrows, request-body spool/replay and APR request ownership.
use super::*;
use modsecurity_core::{
    decision_action::{self, DecisionAction},
    headers::Header,
    request::{Endpoint, Request},
    resource_limits::ResourceLimits,
};
use std::{ffi::CString, slice};
use zeroize::Zeroizing;

// APR's public ring macros place the link at offset zero. Refuse an ABI
// whose layout does not support the sentinel projection used below.
const _: () = assert!(std::mem::offset_of!(apr_bucket, link) == 0);

pub(super) unsafe fn bytes<'a>(value: *const c_char, maximum: usize) -> Result<&'a [u8], Error> {
    if value.is_null() {
        return Err(host_error());
    }
    let length = unsafe { libc::strnlen(value, maximum + 1) };
    if length > maximum {
        return Err(host_error());
    }
    // SAFETY: Apache/APR strings are NUL-terminated in the live callback pool.
    Ok(unsafe { slice::from_raw_parts(value.cast(), length) })
}
pub(super) unsafe fn text<'a>(value: *const c_char, maximum: usize) -> Result<&'a str, Error> {
    std::str::from_utf8(unsafe { bytes(value, maximum)? }).map_err(|_| host_error())
}

pub(super) unsafe fn headers<'a>(table: *const apr_table_t) -> Result<Vec<Header<'a>>, Error> {
    if table.is_null() {
        return Err(host_error());
    }
    let limits = ResourceLimits::new();
    let array = unsafe { apr_table_elts(table).as_ref() }.ok_or_else(host_error)?;
    let count = usize::try_from(array.nelts).map_err(|_| host_error())?;
    if count > limits.max_header_count
        || array.elt_size as usize != std::mem::size_of::<apr_table_entry_t>()
        || (count != 0 && array.elts.is_null())
    {
        return Err(host_error());
    }
    let mut total = 0usize;
    let mut result = Vec::with_capacity(count);
    for i in 0..count {
        let entry = unsafe { &*array.elts.cast::<apr_table_entry_t>().add(i) };
        if entry.key.is_null() {
            continue;
        }
        let name = unsafe { bytes(entry.key, limits.max_header_name_size)? };
        let value = if entry.val.is_null() {
            None
        } else {
            Some(unsafe { bytes(entry.val, limits.max_header_value_size)? })
        };
        total = total
            .checked_add(name.len())
            .and_then(|n| n.checked_add(value.map_or(0, <[u8]>::len)))
            .ok_or_else(host_error)?;
        if total > limits.max_total_header_bytes {
            return Err(host_error());
        }
        result.push(Header { name, value });
    }
    Ok(result)
}

pub(super) unsafe fn context(r: *mut request_rec) -> *mut NativeRequest {
    let Some(index) = (unsafe { module_index() }) else {
        return ptr::null_mut();
    };
    if r.is_null() || unsafe { (*r).request_config.is_null() } {
        return ptr::null_mut();
    }
    let saved =
        unsafe { *(*r).request_config.cast::<*mut c_void>().add(index) }.cast::<NativeRequest>();
    // Internal redirects/subrequests never adopt a transaction for another URI.
    if !saved.is_null() && unsafe { (*saved).request == r as usize } {
        saved
    } else {
        ptr::null_mut()
    }
}

unsafe fn begin(r: *mut request_rec, effective: &EffectivePolicy) -> Result<NativeRequest, Error> {
    let policy = &effective.policy;
    let response_capture = policy
        .capture_limit()
        .map_err(|_| host_error())?
        .map(crate::buffered::Capture::new)
        .transpose()
        .map_err(|_| host_error())?;
    let next = engine::next_identity(&NEXT_REQUEST).ok_or_else(host_error)?;
    let mut id = format!("httpd-{}-{next}", std::process::id());
    unsafe {
        let connection = (*r).connection.as_ref().ok_or_else(host_error)?;
        let client_address = connection.client_addr.as_ref().ok_or_else(host_error)?;
        let server_address = connection.local_addr.as_ref().ok_or_else(host_error)?;
        let headers = headers((*r).headers_in)?;
        let hostname = headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case(b"Host"))
            .and_then(|h| h.value)
            .filter(|v| !v.is_empty())
            .unwrap_or(bytes((*(*r).server).server_hostname, 1024)?);
        let request = Request {
            method: Some(text((*r).method, 255)?),
            uri: Some(bytes((*r).unparsed_uri, 16383)?),
            http_version: Some(bytes((*r).protocol, 63)?),
            hostname: Some(hostname),
            headers: &headers,
            client: Endpoint {
                address: Some(text(connection.client_ip, 1023)?),
                port: i32::from(client_address.port),
            },
            server: Endpoint {
                address: Some(text(connection.local_ip, 1023)?),
                port: i32::from(server_address.port),
            },
            ..Request::new()
        };
        if let Some(expression) = policy.transaction_expr {
            let mut error = ptr::null();
            let value = ap_expr_str_exec(r, expression as *const ap_expr_info_t, &mut error);
            if !error.is_null() || value.is_null() {
                return Err(host_error());
            }
            let value = text(value, 128)?;
            if !value.is_empty() {
                id = value.into();
            }
        } else if policy.transaction_id.is_none() {
            let value = apr_table_get((*r).subprocess_env, c"UNIQUE_ID".as_ptr());
            if !value.is_null() {
                let value = text(value, 128)?;
                if !value.is_empty() {
                    id = value.into();
                }
            }
        }
        let client = OWNER.get().ok_or_else(host_error)?;
        let (session, decision) = client.begin(
            effective.server,
            policy.clone(),
            effective.fragments.clone(),
            &request,
            &id,
            policy.event_run_id.as_deref(),
            policy.engine_call_budget_ms.unwrap_or(0),
        )?;
        if (*r).notes.is_null() {
            return Err(host_error());
        }
        let identity = CString::new(session.identity()).map_err(|_| host_error())?;
        let owner_tid = CString::new(client.owner_tid().to_string()).map_err(|_| host_error())?;
        let frontend_tid = CString::new(libc::gettid().to_string()).map_err(|_| host_error())?;
        apr_table_setn(
            (*r).notes,
            c"modsecurity-rust-id".as_ptr(),
            apr_pstrdup((*r).pool, identity.as_ptr()),
        );
        apr_table_setn(
            (*r).notes,
            c"modsecurity-rust-owner-tid".as_ptr(),
            apr_pstrdup((*r).pool, owner_tid.as_ptr()),
        );
        apr_table_setn(
            (*r).notes,
            c"modsecurity-rust-frontend-tid".as_ptr(),
            apr_pstrdup((*r).pool, frontend_tid.as_ptr()),
        );
        let mut saved = NativeRequest::new(r as usize, session, decision);
        saved.response_capture = response_capture;
        Ok(saved)
    }
}

unsafe fn early_inner(r: *mut request_rec) -> c_int {
    unsafe {
        if r.is_null() {
            return 500;
        }
        if (*r).pool.is_null() || (*r).request_config.is_null() {
            close_keepalive(r);
            return 500;
        }
        let Some(conf) = server_conf((*r).server).as_ref() else {
            return 500;
        };
        if !(*r).main.is_null() {
            return DECLINED;
        }
        let Some(directory) = directory_conf(r).as_ref() else {
            // A missing/failed Apache merge cannot fall back to server rules.
            close_keepalive(r);
            return 500;
        };
        let effective = match effective_policy(conf, Some(directory)) {
            Ok(Some(effective)) => effective,
            Ok(None) => return DECLINED,
            Err(_) => {
                close_keepalive(r);
                return 500;
            }
        };
        if !(*r).prev.is_null() || !context(r).is_null() {
            close_keepalive(r);
            return 500;
        }
        let saved = match begin(r, &effective) {
            Ok(value) => pool_box((*r).pool, value),
            Err(error) => {
                close_keepalive(r);
                return modsecurity_core::error::http_status(error.code);
            }
        };
        let Some(index) = module_index() else {
            return 500;
        };
        *(*r).request_config.cast::<*mut c_void>().add(index) = saved.cast();
        if (*saved).terminal.is_some() {
            return decision_status(r, saved);
        }
        DECLINED
    }
}

pub(super) unsafe extern "C" fn late(r: *mut request_rec) -> c_int {
    catch_unwind(AssertUnwindSafe(|| unsafe { late_inner(r) })).unwrap_or(500)
}
unsafe fn late_inner(r: *mut request_rec) -> c_int {
    unsafe {
        if r.is_null() {
            return 500;
        }
        if !(*r).main.is_null() {
            return DECLINED;
        }
        // The retained Apache route starts P1 in fixups, after the host has
        // completed request construction and selected its effective policy.
        // An early post_read_request rejection follows a different Apache
        // connection/error path and cannot establish equivalent keepalive.
        if context(r).is_null() {
            let start = early_inner(r);
            if start != DECLINED {
                return start;
            }
        }
        let saved = context(r);
        if saved.is_null() {
            return DECLINED;
        }
        if (*saved).failed {
            return 500;
        }
        if (*saved).terminal.is_some() {
            return decision_status(r, saved);
        }
        if (*saved).request_eos {
            return DECLINED;
        }
        let result = read_body(r, saved);
        if let Err(error) = result {
            mark_failed(r, saved);
            return modsecurity_core::error::http_status(error.code);
        }
        if (*saved).terminal.is_some() {
            return decision_status(r, saved);
        }
        DECLINED
    }
}

unsafe fn read_body(r: *mut request_rec, saved: *mut NativeRequest) -> Result<(), Error> {
    unsafe {
        let status = ap_setup_client_block(r, REQUEST_CHUNKED_DECHUNK as _);
        if status != 0 {
            return Err(host_error());
        }
        if ap_should_client_block(r) != 0 {
            let name = ap_runtime_dir_relative((*r).pool, c"modsecurity-body-XXXXXX".as_ptr());
            if name.is_null() {
                return Err(host_error());
            }
            let template = apr_pstrdup((*r).pool, name);
            let mut file = ptr::null_mut();
            let flags = APR_FOPEN_CREATE
                | APR_FOPEN_READ
                | APR_FOPEN_WRITE
                | APR_FOPEN_EXCL
                | APR_FOPEN_DELONCLOSE
                | APR_FOPEN_BINARY;
            if apr_file_mktemp(&mut file, template, flags as _, (*r).pool) != 0 {
                return Err(host_error());
            }
            (*saved).spool_file = file as usize;
            let mut scratch = Zeroizing::new([0u8; 16 * 1024]);
            loop {
                let n = ap_get_client_block(r, scratch.as_mut_ptr().cast(), scratch.len());
                if n < 0 {
                    return Err(host_error());
                }
                if n == 0 {
                    break;
                }
                let n = usize::try_from(n).map_err(|_| host_error())?;
                if n > scratch.len() {
                    return Err(host_error());
                }
                (*saved).session.append_request_body(&scratch[..n])?;
                (*saved).spool_length = (*saved)
                    .spool_length
                    .checked_add(n as i64)
                    .ok_or_else(host_error)?;
                let mut written = 0;
                if apr_file_write_full(file, scratch.as_ptr().cast(), n, &mut written) != 0
                    || written != n
                {
                    return Err(host_error());
                }
            }
            if ap_add_input_filter(INPUT_FILTER.as_ptr(), saved.cast(), r, (*r).connection)
                .is_null()
            {
                return Err(host_error());
            }
            // ap_get_client_block is also a handler API. Restore the host's
            // byte count for a second consumer reading the private replay.
            (*r).remaining = (*saved).spool_length;
            (*r).read_length = 0;
        }
        let decision = (*saved).session.finish_request_body()?;
        (*saved).request_eos = true;
        if decision::is_disruptive(Some(&decision.view())) {
            (*saved).terminal = Some(decision);
        }
        Ok(())
    }
}

/// APR ring operations below are direct expansions of APR's public macros;
/// all field layouts come from the selected SDK rather than numeric offsets.
pub(super) unsafe fn append_bucket(
    bb: *mut apr_bucket_brigade,
    bucket: *mut apr_bucket,
) -> Result<(), Error> {
    if bb.is_null() || bucket.is_null() {
        return Err(host_error());
    }
    unsafe {
        let sentinel = ptr::addr_of_mut!((*bb).list).cast::<apr_bucket>();
        let previous = (*bb).list.prev;
        if previous.is_null() {
            return Err(host_error());
        }
        (*bucket).link.next = sentinel;
        (*bucket).link.prev = previous;
        (*previous).link.next = bucket;
        (*bb).list.prev = bucket;
    }
    Ok(())
}

pub(super) unsafe extern "C" fn replay(
    filter: *mut ap_filter_t,
    bb: *mut apr_bucket_brigade,
    mode: ap_input_mode_t,
    _block: apr_read_type_e,
    amount: apr_off_t,
) -> apr_status_t {
    catch_unwind(AssertUnwindSafe(|| unsafe {
        replay_inner(filter, bb, mode, amount)
    }))
    .unwrap_or(APR_EGENERAL as _)
}
unsafe fn replay_inner(
    filter: *mut ap_filter_t,
    bb: *mut apr_bucket_brigade,
    mode: ap_input_mode_t,
    amount: apr_off_t,
) -> apr_status_t {
    let result = (|| -> Result<(), Error> {
        unsafe {
            let f = filter.as_ref().ok_or_else(host_error)?;
            let r = f.r;
            let saved = f.ctx.cast::<NativeRequest>();
            if r.is_null() || saved.is_null() || (*saved).request != r as usize || (*saved).failed {
                return Err(host_error());
            }
            if mode == ap_input_mode_t_AP_MODE_INIT {
                return Ok(());
            }
            if ![
                ap_input_mode_t_AP_MODE_READBYTES,
                ap_input_mode_t_AP_MODE_SPECULATIVE,
                ap_input_mode_t_AP_MODE_EXHAUSTIVE,
            ]
            .contains(&mode)
                || amount < 0
            {
                return Err(host_error());
            }
            let remaining = (*saved)
                .spool_length
                .checked_sub((*saved).replay_offset)
                .ok_or_else(host_error)?;
            let n = if mode == ap_input_mode_t_AP_MODE_EXHAUSTIVE {
                remaining
            } else {
                remaining.min(amount)
            };
            if n > 0 {
                let bucket = apr_bucket_file_create(
                    (*saved).spool_file as *mut apr_file_t,
                    (*saved).replay_offset,
                    usize::try_from(n).map_err(|_| host_error())?,
                    (*r).pool,
                    (*(*r).connection).bucket_alloc,
                );
                append_bucket(bb, bucket)?;
            }
            if mode != ap_input_mode_t_AP_MODE_SPECULATIVE {
                (*saved).replay_offset += n;
            }
            if n == remaining {
                append_bucket(bb, apr_bucket_eos_create((*(*r).connection).bucket_alloc))?;
            }
            Ok(())
        }
    })();
    if result.is_ok() {
        0
    } else {
        APR_EGENERAL as _
    }
}

pub(super) unsafe fn decision_status(r: *mut request_rec, saved: *mut NativeRequest) -> c_int {
    unsafe {
        let Some(decision) = (*saved).terminal.as_ref().map(OwnedDecision::view) else {
            return 500;
        };
        match decision_action::from_decision(Some(&decision)) {
            DecisionAction::Redirect => {
                let Some(url) = decision.redirect_url.filter(|v| {
                    !v.is_empty()
                        && v.len() <= 2048
                        && !v.bytes().any(|b| matches!(b, 0 | b'\r' | b'\n'))
                }) else {
                    return 500;
                };
                let Ok(url) = CString::new(url) else {
                    return 500;
                };
                apr_table_setn(
                    (*r).headers_out,
                    c"Location".as_ptr(),
                    apr_pstrdup((*r).pool, url.as_ptr()),
                );
                decision.http_status
            }
            DecisionAction::Deny | DecisionAction::RateLimit => decision.http_status,
            DecisionAction::Drop
            | DecisionAction::AbortConnection
            | DecisionAction::StreamReset => {
                close_keepalive(r);
                (*(*r).connection).aborted = 1;
                DONE
            }
            DecisionAction::Allow | DecisionAction::LogOnly => DECLINED,
            DecisionAction::Unsupported => 501,
            DecisionAction::Error => 500,
        }
    }
}

pub(super) unsafe extern "C" fn log_transaction(r: *mut request_rec) -> c_int {
    catch_unwind(AssertUnwindSafe(|| unsafe {
        let saved = context(r);
        if saved.is_null() {
            return DECLINED;
        }
        if !(*saved).decision_applied {
            if let Some(decision) = (*saved).terminal.as_ref().map(OwnedDecision::view) {
                let action = decision_action::from_decision(Some(&decision));
                if matches!(
                    action,
                    DecisionAction::Deny | DecisionAction::Redirect | DecisionAction::RateLimit
                ) && (*r).status == decision.http_status
                    && (*r).sent_bodyct != 0
                {
                    let _ = record_action(
                        saved,
                        HostAction {
                            actual_action: if action == DecisionAction::RateLimit {
                                DecisionAction::Deny
                            } else {
                                action
                            },
                            visible_http_status: (*r).status,
                            transport_result: "http_status",
                            connection_aborted: false,
                        },
                    );
                    (*saved).decision_applied = true;
                }
            }
        }
        if !(*saved).response_eos && (*saved).terminal.is_none() && !(*saved).failed {
            let _ = (*saved).session.cancel();
        }
        if (*saved).finish().is_ok() {
            0
        } else {
            500
        }
    }))
    .unwrap_or(500)
}
