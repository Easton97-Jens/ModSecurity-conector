// SPDX-License-Identifier: Apache-2.0
//! Progressive APR brigades: inspect each data bucket once, forward its prefix,
//! evaluate P4 at EOS, then apply the exact Common late-action guard.
use super::*;
use modsecurity_core::{decision_action::DecisionAction, headers::Header, response::Response};
use std::slice;

pub(super) unsafe extern "C" fn insert(r: *mut request_rec) {
    let _ = catch_unwind(AssertUnwindSafe(|| unsafe {
        if r.is_null() || !(*r).main.is_null() {
            return;
        }
        let saved = request::context(r);
        if !saved.is_null()
            && ap_add_output_filter(OUTPUT_FILTER.as_ptr(), saved.cast(), r, (*r).connection)
                .is_null()
        {
            mark_failed(r, saved);
        }
    }));
}

unsafe fn inspect_headers(r: *mut request_rec, saved: *mut NativeRequest) -> Result<(), Error> {
    unsafe {
        let mut headers = request::headers((*r).headers_out)?;
        let error_headers = request::headers((*r).err_headers_out)?;
        headers.extend(error_headers);
        if !(*r).content_type.is_null()
            && !headers
                .iter()
                .any(|h| h.name.eq_ignore_ascii_case(b"Content-Type"))
        {
            headers.push(Header {
                name: b"Content-Type",
                value: Some(request::bytes((*r).content_type, 8192)?),
            });
        }
        let length = ((*r).clength >= 0).then(|| (*r).clength.to_string());
        if let Some(length) = length.as_deref() {
            if !headers
                .iter()
                .any(|h| h.name.eq_ignore_ascii_case(b"Content-Length"))
            {
                headers.push(Header {
                    name: b"Content-Length",
                    value: Some(length.as_bytes()),
                });
            }
        }
        if !headers
            .iter()
            .any(|h| h.name.eq_ignore_ascii_case(b"Server"))
        {
            headers.push(Header {
                name: b"Server",
                value: Some(request::bytes(ap_get_server_banner(), 8192)?),
            });
        }
        let mut date = [0i8; APR_RFC822_DATE_LEN as usize];
        if !headers.iter().any(|h| h.name.eq_ignore_ascii_case(b"Date")) {
            if apr_rfc822_date(date.as_mut_ptr(), (*r).request_time) != 0 {
                return Err(host_error());
            }
            headers.push(Header {
                name: b"Date",
                value: Some(request::bytes(date.as_ptr(), date.len() - 1)?),
            });
        }
        let response = Response {
            status: (*r).status,
            http_version: Some(request::bytes((*r).protocol, 63)?),
            headers: &headers,
            body: modsecurity_core::request::Bytes::EMPTY,
        };
        let decision = (*saved).session.process_response_headers(&response)?;
        (*saved).response_headers = true;
        if decision::is_disruptive(Some(&decision.view())) {
            (*saved).terminal = Some(decision);
        }
        Ok(())
    }
}

unsafe fn reject_before_commit(
    filter: *mut ap_filter_t,
    bb: *mut apr_bucket_brigade,
    saved: *mut NativeRequest,
) -> apr_status_t {
    unsafe {
        let r = (*filter).r;
        let status = request::decision_status(r, saved);
        (*saved).error_emitting = true;
        apr_brigade_cleanup(bb.cast());
        // This one filter relinquishes only its terminal error response. Other
        // request contexts and normal internal redirects cannot adopt it.
        ap_remove_output_filter(filter);
        if status >= 300 {
            ap_die(status, r);
            AP_FILTER_ERROR as _
        } else {
            APR_EGENERAL as _
        }
    }
}

pub(super) unsafe fn abort_output(r: *mut request_rec, saved: *mut NativeRequest) -> apr_status_t {
    unsafe {
        close_keepalive(r);
        (*(*r).connection).aborted = 1;
        if (*saved).terminal.is_some() && !(*saved).decision_applied {
            let _ = record_action(
                saved,
                HostAction {
                    actual_action: DecisionAction::AbortConnection,
                    // This flag proves a transport action, not that a status
                    // line escaped Apache's downstream buffers.
                    visible_http_status: 0,
                    transport_result: "connection_aborted",
                    connection_aborted: true,
                },
            );
            (*saved).decision_applied = true;
        }
        APR_ECONNABORTED as _
    }
}

unsafe fn pass_prefix(
    filter: *mut ap_filter_t,
    bb: *mut apr_bucket_brigade,
    saved: *mut NativeRequest,
    has_body: bool,
) -> Result<(), Error> {
    unsafe {
        let sentinel = ptr::addr_of_mut!((*bb).list).cast::<apr_bucket>();
        if (*bb).list.next == sentinel {
            return Ok(());
        }
        // Invocation of the downstream chain is the conservative monotonic
        // commitment boundary, regardless of an upstream sent_bodyct value.
        (*saved).headers_committed = true;
        if ap_pass_brigade((*filter).next, bb) != 0 {
            return Err(host_error());
        }
        (*saved).body_committed |= has_body;
        let body = (*saved).body_committed;
        (*saved).session.set_response_commit_state(true, body)
    }
}

pub(super) unsafe extern "C" fn output(
    filter: *mut ap_filter_t,
    bb: *mut apr_bucket_brigade,
) -> apr_status_t {
    catch_unwind(AssertUnwindSafe(|| unsafe { output_inner(filter, bb) }))
        .unwrap_or(APR_EGENERAL as _)
}

unsafe fn output_inner(filter: *mut ap_filter_t, bb: *mut apr_bucket_brigade) -> apr_status_t {
    if filter.is_null() || bb.is_null() {
        return APR_EGENERAL as _;
    }
    unsafe {
        let r = (*filter).r;
        let saved = request::context(r);
        if saved.is_null() {
            return APR_EGENERAL as _;
        }
        if (*saved).failed && (*saved).response_headers {
            return abort_output(r, saved);
        }
        if (*saved).error_emitting
            || ((*saved).terminal.is_some() && !(*saved).response_headers)
            || ((*saved).failed && !(*saved).response_headers)
        {
            return ap_pass_brigade((*filter).next, bb);
        }
        if (*saved).response_eos {
            return APR_EGENERAL as _;
        }
        if !(*saved).request_eos {
            mark_failed(r, saved);
            return APR_EGENERAL as _;
        }
        if !(*saved).response_headers {
            if inspect_headers(r, saved).is_err() {
                mark_failed(r, saved);
                return APR_EGENERAL as _;
            }
            if (*saved).terminal.is_some() {
                if (*saved).response_capture.is_some() {
                    return match buffered::reject(filter, bb, saved) {
                        Ok(status) => status,
                        Err(_) => {
                            mark_failed(r, saved);
                            abort_output(r, saved)
                        }
                    };
                }
                return reject_before_commit(filter, bb, saved);
            }
        }
        let outcome = if (*saved).response_capture.is_some() {
            buffered::output(filter, bb, saved)
        } else {
            visit_body(filter, bb, saved)
        };
        match outcome {
            Ok(status) => status,
            Err(_) => {
                if let Some(state) = (*saved).response_capture.as_mut() {
                    state.fail();
                }
                mark_failed(r, saved);
                abort_output(r, saved)
            }
        }
    }
}

unsafe fn visit_body(
    filter: *mut ap_filter_t,
    bb: *mut apr_bucket_brigade,
    saved: *mut NativeRequest,
) -> Result<apr_status_t, Error> {
    unsafe {
        let r = (*filter).r;
        let sentinel = ptr::addr_of_mut!((*bb).list).cast::<apr_bucket>();
        let mut current = (*bb).list.next;
        let mut count = 0usize;
        let mut has_body = false;
        let mut has_prefix_metadata = false;
        let mut eos = ptr::null_mut();
        while current != sentinel {
            count += 1;
            if current.is_null() || count > 65_536 {
                return Err(host_error());
            }
            if ptr::eq((*current).type_, ptr::addr_of!(apr_bucket_type_eos)) {
                eos = current;
                break;
            }
            let kind = (*current).type_.as_ref().ok_or_else(host_error)?;
            if kind.is_metadata == apr_bucket_type_t_APR_BUCKET_DATA {
                let mut data = ptr::null();
                let mut length = 0usize;
                let read = kind.read.ok_or_else(host_error)?;
                if read(
                    current,
                    &mut data,
                    &mut length,
                    apr_read_type_e_APR_BLOCK_READ,
                ) != 0
                    || (length != 0 && data.is_null())
                    || length > isize::MAX as usize
                {
                    return Err(host_error());
                }
                if length != 0 {
                    // File-bucket reads can insert another bucket. Follow the
                    // resulting ring only after the native read has returned.
                    let chunk = slice::from_raw_parts(data.cast::<u8>(), length);
                    (*saved).session.append_response_body(chunk)?;
                    has_body = true;
                }
            } else {
                has_prefix_metadata = true;
            }
            current = (*current).link.next;
        }
        let terminal = if eos.is_null() {
            ptr::null_mut()
        } else {
            let tail = apr_brigade_create((*r).pool, (*(*r).connection).bucket_alloc);
            if tail.is_null() || apr_brigade_split_ex(bb, eos, tail).is_null() {
                return Err(host_error());
            }
            tail
        };
        // Metadata can flush headers without body bytes; only empty data
        // buckets may be discarded without invoking the downstream chain.
        if has_body || has_prefix_metadata {
            pass_prefix(filter, bb, saved, has_body)?;
        } else if apr_brigade_cleanup(bb.cast()) != 0 {
            return Err(host_error());
        }
        if terminal.is_null() {
            return Ok(0);
        }
        let decision = (*saved).session.finish_response_body()?;
        (*saved).response_eos = true;
        if decision::is_disruptive(Some(&decision.view())) {
            (*saved).terminal = Some(decision.clone());
            let safe = (*saved)
                .session
                .can_continue_committed_safe_response(&decision)?;
            if safe {
                if ap_pass_brigade((*filter).next, terminal) != 0 {
                    return Err(host_error());
                }
                let body = (*saved).body_committed;
                (*saved)
                    .session
                    .record_safe_response_continuation(&decision, (*r).status, body)?;
                (*saved).decision_applied = true;
            } else if (*saved).headers_committed {
                // A healthy completed rule decision is not a connector
                // failure. Preserve its first cause and finalization state.
                return Ok(abort_output(r, saved));
            } else {
                let status = reject_before_commit(filter, terminal, saved);
                if status != AP_FILTER_ERROR as _ {
                    return Err(host_error());
                }
                return Ok(status);
            }
        } else {
            // P4 is complete but the contract remains nonterminal. Mark the
            // EOS-only chain's invocation without inventing body bytes.
            (*saved).headers_committed = true;
            if ap_pass_brigade((*filter).next, terminal) != 0 {
                return Err(host_error());
            }
            let body = (*saved).body_committed;
            (*saved).session.set_response_commit_state(true, body)?;
        }
        Ok(0)
    }
}
