// SPDX-License-Identifier: Apache-2.0
//! Header/body filter boundary. Original NGINX buffers are inspected without
//! advancing their cursors in streaming mode. Explicit buffered mode owns a
//! bounded copy, consumes the original chain and emits one approved replay.
use super::*;
use crate::ctx::NgxRequestCtx;
use crate::response_output::{
    self, BodyRoute, DecisionEffect, FilterPhase, GeneratedDeny, HttpOutputPlan, NoBodyRoute,
};
use modsecurity_core::{
    body_policy::BodyMode,
    decision::{self, OwnedDecision},
    error::{self, Error, ErrorCode},
    headers::Header,
    response::Response,
};

// Low request-buffered bit unused by the stock SSI/Sub/Copy filters (1/2/4).
const MODSECURITY_BUFFERED: u32 = 0x08;

static mut NEXT_HEADER: ngx_http_output_header_filter_pt = None;
static mut NEXT_BODY: ngx_http_output_body_filter_pt = None;

pub(super) unsafe fn install() {
    unsafe {
        NEXT_HEADER = ngx_http_top_header_filter;
        ngx_http_top_header_filter = Some(header);
        NEXT_BODY = ngx_http_top_body_filter;
        ngx_http_top_body_filter = Some(body);
    }
}
unsafe fn next_header(r: *mut ngx_http_request_t) -> ngx_int_t {
    match unsafe { NEXT_HEADER } {
        Some(next) => unsafe { next(r) },
        None => NGX_ERROR as _,
    }
}
unsafe fn next_body(r: *mut ngx_http_request_t, chain: *mut ngx_chain_t) -> ngx_int_t {
    match unsafe { NEXT_BODY } {
        Some(next) => unsafe { next(r, chain) },
        None => NGX_ERROR as _,
    }
}

type OwnedHeaders = Vec<(Vec<u8>, Vec<u8>)>;

unsafe fn headers(r: *mut ngx_http_request_t) -> Result<OwnedHeaders, Error> {
    unsafe {
        let output = &(*r).headers_out;
        let mut values: Vec<_> = request::header_pairs(&output.headers)?
            .into_iter()
            .map(|(key, value)| (key.to_vec(), value.unwrap_or_default().to_vec()))
            .collect();
        let mut add = |name: &[u8], value: Vec<u8>| {
            if !values.iter().any(|(key, _)| key.eq_ignore_ascii_case(name)) {
                values.push((name.to_vec(), value));
            }
        };
        let core =
            (*(*r).loc_conf.add(ngx_http_core_module.ctx_index)).cast::<ngx_http_core_loc_conf_t>();
        let server = if core.is_null() || (*core).server_tokens == 0 {
            b"nginx".as_slice()
        } else if (*core).server_tokens == NGX_HTTP_SERVER_TOKENS_BUILD as _ {
            NGINX_VER_BUILD.to_bytes()
        } else {
            NGINX_VER.to_bytes()
        };
        add(b"Server", server.to_vec());
        add(
            b"Date",
            request::bytes(&*ptr::addr_of!(ngx_cached_http_time))?.to_vec(),
        );
        let content_type = request::bytes(&output.content_type)?;
        if !content_type.is_empty() {
            let mut value = content_type.to_vec();
            if output.content_type_len == content_type.len() && output.charset.len != 0 {
                value.extend_from_slice(b"; charset=");
                value.extend_from_slice(request::bytes(&output.charset)?);
            }
            add(b"Content-Type", value);
        }
        if output.content_length_n >= 0 {
            add(
                b"Content-Length",
                output.content_length_n.to_string().into_bytes(),
            );
        }
        if output.last_modified_time != -1 && matches!(output.status, 200 | 206 | 304) {
            let mut date = [0u8; 64];
            let end = ngx_http_time(date.as_mut_ptr(), output.last_modified_time);
            let len = end.offset_from(date.as_ptr()) as usize;
            if len > date.len() {
                return Err(Error::with(
                    ErrorCode::HostApiFailure,
                    "invalid NGINX date",
                    "nginx",
                ));
            }
            add(b"Last-Modified", date[..len].to_vec());
        }
        if (*r).http_version < NGX_HTTP_VERSION_20 as _ {
            add(
                b"Connection",
                if (*r).keepalive() == 0 {
                    b"close".to_vec()
                } else {
                    b"keep-alive".to_vec()
                },
            );
        }
        Ok(values)
    }
}

unsafe extern "C" fn header(r: *mut ngx_http_request_t) -> ngx_int_t {
    catch_unwind(AssertUnwindSafe(|| unsafe { header_inner(r) })).unwrap_or(NGX_ERROR as _)
}
unsafe fn header_inner(r: *mut ngx_http_request_t) -> ngx_int_t {
    unsafe {
        let saved = request::context(r);
        if saved.is_null() || (*saved).terminal.is_some() || (*saved).failed {
            return next_header(r);
        }
        if (*saved).response_headers {
            return NGX_ERROR as _;
        }
        let response = (|| -> Result<(), Error> {
            let values = headers(r)?;
            let views: Vec<_> = values
                .iter()
                .map(|(name, value)| Header {
                    name,
                    value: Some(value),
                })
                .collect();
            let status = if (*r).err_status != 0 {
                (*r).err_status
            } else if (*r).headers_out.status != 0 {
                (*r).headers_out.status
            } else {
                200
            };
            let response = Response {
                status: status as i32,
                http_version: Some(request::bytes(&(*r).http_protocol)?),
                headers: &views,
                body: modsecurity_core::request::Bytes::EMPTY,
            };
            let mut decision = OwnedDecision::new();
            (*saved).engine_call(|tx| tx.process_response_headers(&response, &mut decision))?;
            (*saved).response_headers = true;
            if decision::is_disruptive(Some(&decision.view())) {
                (*saved).terminal = Some(decision);
            }
            Ok(())
        })();
        if let Err(error) = response {
            (*saved).failed = true;
            (*saved).failure_status = error::http_status(error.code);
            return ngx_http_filter_finalize_request(
                r,
                ptr::addr_of_mut!(ngx_http_modsecurity_module).cast(),
                (*saved).failure_status as _,
            );
        }
        if (*saved).terminal.is_some() {
            (*saved).decision_applied = true;
            return decision_before_headers(r, saved);
        }
        let mode = (*saved)
            .session
            .borrow_owner()
            .configuration()
            .response_body_mode();
        if mode != BodyMode::None {
            (*r).set_filter_need_in_memory(1);
        }
        let no_body = (*r).method == NGX_HTTP_HEAD as _
            || matches!((*r).headers_out.status, 204 | 304)
            || (*r).header_only() != 0;
        if no_body {
            if finish_body(saved).is_err() {
                (*saved).failed = true;
                return NGX_ERROR as _;
            }
            if (*saved).terminal.is_some() {
                (*saved).decision_applied = true;
                let terminal_p4 = (*saved).terminal.as_ref().is_some_and(|owned| {
                    owned.view().phase == modsecurity_core::phase::Phase::ResponseBody
                });
                return match response_output::no_body_route(terminal_p4) {
                    NoBodyRoute::ExistingHeaderDecision => decision_before_headers(r, saved),
                    NoBodyRoute::OwnedGenerated => {
                        empty_decision_response(r, saved, FilterPhase::Header)
                    }
                };
            }
        }
        if mode == BodyMode::Buffered && !no_body {
            if (*r).header_sent() != 0 {
                return buffered_failure(r, saved);
            }
            let location = *(*r).loc_conf.add(Module::module().ctx_index);
            let Some(location) = location.cast::<NgxLocConf>().as_ref() else {
                return buffered_failure(r, saved);
            };
            let Ok(Some((directory, limit))) = location.buffered_response_configuration() else {
                return buffered_failure(r, saved);
            };
            let Ok(capture) =
                crate::buffered::ResponseCapture::new(std::path::Path::new(directory), limit)
            else {
                return buffered_failure(r, saved);
            };
            (*saved).response_capture = Some(capture);
            (*saved).response_header_deferred = true;
            (*r).set_buffered((*r).buffered() | MODSECURITY_BUFFERED);
            // Upstream can produce its body, but no downstream header has run.
            return NGX_OK as _;
        }
        let result = next_header(r);
        if result == NGX_ERROR as _ {
            return result;
        }
        (*saved).headers_committed |= (*r).header_sent() != 0;
        let headers = (*saved).headers_committed;
        let body = (*saved).body_committed;
        if (*saved)
            .session
            .with_dependent_mut(|_, tx| tx.set_response_commit_state(headers, body))
            .is_err()
        {
            return NGX_ERROR as _;
        }
        result
    }
}

unsafe fn decision_before_headers(
    r: *mut ngx_http_request_t,
    saved: *mut NgxRequestCtx,
) -> ngx_int_t {
    unsafe {
        if (*r).http_version == NGX_HTTP_VERSION_30 as _ && (*r).header_sent() == 0 {
            // Stock content/upstream callers stop the original body on a
            // positive header result. The filter-finalize API instead marks
            // the connection as errored, which resets a valid H3 denial.
            ngx_http_clean_header(r);
            return request::decision_status(r, saved);
        }
        let status = request::decision_status(r, saved);
        ngx_http_filter_finalize_request(
            r,
            ptr::addr_of_mut!(ngx_http_modsecurity_module).cast(),
            status,
        )
    }
}

unsafe fn finish_body(saved: *mut NgxRequestCtx) -> Result<(), Error> {
    unsafe {
        if (*saved).response_eos {
            return Ok(());
        }
        let mode = (*saved)
            .session
            .borrow_owner()
            .configuration()
            .response_body_mode();
        let mut decision = OwnedDecision::new();
        if mode == BodyMode::None {
            (*saved).engine_call(|tx| tx.finish_unobserved_response_body())?;
        } else {
            (*saved).engine_call(|tx| tx.finish_response_body(&mut decision))?;
        }
        (*saved).response_eos = true;
        if decision::is_disruptive(Some(&decision.view())) {
            (*saved).terminal = Some(decision);
        }
        Ok(())
    }
}

unsafe extern "C" fn body(r: *mut ngx_http_request_t, chain: *mut ngx_chain_t) -> ngx_int_t {
    catch_unwind(AssertUnwindSafe(|| unsafe { body_inner(r, chain) })).unwrap_or(NGX_ERROR as _)
}
unsafe fn body_inner(r: *mut ngx_http_request_t, chain: *mut ngx_chain_t) -> ngx_int_t {
    unsafe {
        let saved = request::context(r);
        if saved.is_null() {
            return next_body(r, chain);
        }
        let terminal_p4 = (*saved).terminal.as_ref().is_some_and(|owned| {
            owned.view().phase == modsecurity_core::phase::Phase::ResponseBody
        });
        let generated = (*saved).generated_deny;
        let (eos, has_bytes) = if generated.can_drain() {
            match buffered_chain_facts(r, chain) {
                Ok(facts) => facts,
                Err(_) => return NGX_ERROR as _,
            }
        } else {
            (false, false)
        };
        match response_output::body_route(
            terminal_p4,
            terminal_p4 && safe_continuation(saved),
            (*saved).failed && (*saved).response_headers,
            generated,
            has_bytes,
            eos,
        ) {
            BodyRoute::Reject => return NGX_ERROR as _,
            BodyRoute::DrainGenerated => {
                // The next filter already owns the generated empty EOS chain.
                // An incoming original chain is never resubmitted as replay.
                let result = next_body(r, ptr::null_mut());
                (*saved).generated_deny = GeneratedDeny::from_filter_result(
                    result as isize,
                    NGX_OK as isize,
                    NGX_AGAIN as isize,
                );
                return result;
            }
            BodyRoute::Continue => {}
        }
        if (*saved).terminal.is_some() || (*saved).failed {
            return next_body(r, chain);
        }
        if !(*saved).response_headers {
            return NGX_ERROR as _;
        }
        if (*saved).response_eos {
            if (*saved).response_capture.is_some() {
                // A flush is legal after replay; new original bytes/EOS are not.
                match buffered_chain_facts(r, chain) {
                    Ok((false, false)) => {}
                    _ => return NGX_ERROR as _,
                }
            }
            return next_body(r, chain);
        }
        if (*saved).response_header_deferred {
            return buffered_body(r, saved, chain);
        }
        let mode = (*saved)
            .session
            .borrow_owner()
            .configuration()
            .response_body_mode();
        (*saved).headers_committed |= (*r).header_sent() != 0;
        let headers = (*saved).headers_committed;
        let body = (*saved).body_committed;
        if (*saved)
            .session
            .with_dependent_mut(|_, tx| tx.set_response_commit_state(headers, body))
            .is_err()
        {
            return NGX_ERROR as _;
        }
        if mode != BodyMode::None {
            if let Err(error) = request::visit_chain(chain, |chunk| {
                (*saved).engine_call(|tx| tx.append_response_body_chunk(chunk))
            }) {
                (*saved).failed = true;
                (*saved).failure_status = error::http_status(error.code);
                return NGX_ERROR as _;
            }
        }
        let mut current = chain;
        let mut eos = false;
        let mut has_bytes = false;
        let mut count = 0;
        while let Some(link) = current.as_ref() {
            count += 1;
            if count > 65_536 {
                return NGX_ERROR as _;
            }
            let Some(buffer) = link.buf.as_ref() else {
                return NGX_ERROR as _;
            };
            eos |= buffer.last_buf() != 0 || (r != (*r).main && buffer.last_in_chain() != 0);
            has_bytes |= (!buffer.pos.is_null() && buffer.last > buffer.pos)
                || (buffer.in_file() != 0 && buffer.file_last > buffer.file_pos);
            current = link.next;
        }
        if eos {
            if finish_body(saved).is_err() {
                (*saved).failed = true;
                return NGX_ERROR as _;
            }
            if let Some(decision) = (*saved).terminal.clone() {
                (*saved).decision_applied = true;
                if safe_continuation(saved) {
                    let result = next_body(r, chain);
                    if result == NGX_ERROR as _ {
                        return result;
                    }
                    (*saved).body_committed |= has_bytes;
                    let body = (*saved).body_committed;
                    // The engine contract is terminal. Record only the actual
                    // accepted Safe continuation, without reopening its phases.
                    if (*saved)
                        .session
                        .with_dependent_mut(|_, tx| {
                            tx.record_safe_response_continuation(
                                &decision.view(),
                                (*r).headers_out.status as i32,
                                body,
                            )
                        })
                        .is_err()
                    {
                        return NGX_ERROR as _;
                    }
                    return result;
                }
                // Returning an error to NGINX stops this output chain. An actual
                // stream reset/connection abort is independently observed by
                // the host harness; no successful transport action is invented.
                return NGX_ERROR as _;
            }
        }
        let result = next_body(r, chain);
        if result == NGX_ERROR as _ {
            return result;
        }
        (*saved).body_committed |= has_bytes;
        let headers = (*saved).headers_committed;
        let body = (*saved).body_committed;
        if (*saved)
            .session
            .with_dependent_mut(|_, tx| tx.set_response_commit_state(headers, body))
            .is_err()
        {
            return NGX_ERROR as _;
        }
        result
    }
}

fn capture_error() -> Error {
    Error::with(
        ErrorCode::HostApiFailure,
        "bounded NGINX response capture failed",
        "nginx",
    )
}

unsafe fn buffered_failure(r: *mut ngx_http_request_t, saved: *mut NgxRequestCtx) -> ngx_int_t {
    unsafe {
        (*saved).failed = true;
        (*saved).failure_status = 500;
        (*saved).generated_deny = GeneratedDeny::Failed;
        (*saved).response_header_deferred = false;
        (*saved).response_capture = None;
        (*r).set_buffered((*r).buffered() & !MODSECURITY_BUFFERED);
        // Never reinterpret a capture/read/engine failure as a successful deny.
        NGX_ERROR as _
    }
}

unsafe fn buffered_chain_facts(
    r: *mut ngx_http_request_t,
    mut chain: *mut ngx_chain_t,
) -> Result<(bool, bool), Error> {
    let (mut eos, mut bytes, mut count) = (false, false, 0usize);
    while let Some(link) = unsafe { chain.as_ref() } {
        count += 1;
        if count > 65_536 {
            return Err(capture_error());
        }
        let Some(buffer) = (unsafe { link.buf.as_ref() }) else {
            return Err(capture_error());
        };
        let memory = buffer.temporary() != 0 || buffer.memory() != 0 || buffer.mmap() != 0;
        if memory && (buffer.pos.is_null() || buffer.last.is_null() || buffer.last < buffer.pos)
            || buffer.in_file() != 0 && (buffer.file_pos < 0 || buffer.file_last < buffer.file_pos)
        {
            return Err(capture_error());
        }
        eos |= buffer.last_buf() != 0 || (unsafe { r != (*r).main } && buffer.last_in_chain() != 0);
        bytes |= memory && buffer.last > buffer.pos
            || buffer.in_file() != 0 && buffer.file_last > buffer.file_pos;
        chain = link.next;
    }
    Ok((eos, bytes))
}

unsafe fn consume_captured_chain(mut chain: *mut ngx_chain_t) {
    // Called only after the complete chain validated and was copied/inspected.
    // No original buffer pointer is retained by the owned capture.
    while let Some(link) = unsafe { chain.as_mut() } {
        if let Some(buffer) = unsafe { link.buf.as_mut() } {
            if buffer.temporary() != 0 || buffer.memory() != 0 || buffer.mmap() != 0 {
                buffer.pos = buffer.last;
            }
            if buffer.in_file() != 0 {
                buffer.file_pos = buffer.file_last;
            }
        }
        chain = link.next;
    }
}

unsafe fn replay_chain(
    r: *mut ngx_http_request_t,
    saved: *mut NgxRequestCtx,
) -> Result<*mut ngx_chain_t, Error> {
    use ngx::core::Buffer;
    unsafe {
        let capture = (*saved)
            .response_capture
            .as_mut()
            .ok_or_else(capture_error)?;
        let length = usize::try_from(capture.len()).map_err(|_| capture_error())?;
        if (*r).headers_out.content_length_n >= 0
            && (*r).headers_out.content_length_n as u64 != capture.len()
        {
            return Err(capture_error());
        }
        let pool = Pool::from_ngx_pool((*r).pool);
        let mut buffer = pool
            .create_buffer(length.max(1))
            .ok_or_else(capture_error)?;
        let raw = buffer.as_ngx_buf_mut();
        capture
            .replay_into(std::slice::from_raw_parts_mut((*raw).pos, length))
            .map_err(|_| capture_error())?;
        (*raw).last = (*raw).pos.add(length);
        (*raw).set_last_buf(u32::from(r == (*r).main));
        (*raw).set_last_in_chain(1);
        let chain = pool.calloc_type::<ngx_chain_t>();
        if chain.is_null() {
            return Err(capture_error());
        }
        (*chain).buf = raw;
        Ok(chain)
    }
}

unsafe fn empty_decision_response(
    r: *mut ngx_http_request_t,
    saved: *mut NgxRequestCtx,
    phase: FilterPhase,
) -> ngx_int_t {
    unsafe {
        // The rejected upstream body is fully captured and never forwarded.
        // Send the decision through the host header/body filters, without the
        // filter-finalize error-page recursion or a late H3 reset.
        ngx_http_clean_header(r);
        let status = request::decision_status(r, saved);
        match response_output::decision_effect(
            status as isize,
            NGX_HTTP_CLOSE as isize,
            NGX_ERROR as isize,
            phase,
        ) {
            DecisionEffect::InternalFailure => {
                (*saved).generated_deny = GeneratedDeny::Failed;
                return NGX_ERROR as _;
            }
            DecisionEffect::Close(control) => {
                (*saved).generated_deny = GeneratedDeny::CloseRequested;
                return control as _;
            }
            DecisionEffect::Http => {}
        }
        (*r).headers_out.status = status as _;
        (*r).headers_out.content_length_n = 0;
        if response_output::http_output_plan(phase) == HttpOutputPlan::HeaderOnly {
            // Preserve original no-body semantics after204/304 became a deny.
            // The stock header filter owns its last_buf. The upstream header
            // caller must stop original input, not submit a second body EOS.
            (*r).set_header_only(1);
            (*saved).generated_deny = GeneratedDeny::Pending;
            let result = next_header(r);
            (*saved).generated_deny = GeneratedDeny::from_filter_result(
                result as isize,
                NGX_OK as isize,
                NGX_AGAIN as isize,
            );
            return result;
        }
        let pool = Pool::from_ngx_pool((*r).pool);
        let chain = pool.calloc_type::<ngx_chain_t>();
        let buffer = pool.calloc_type::<ngx_buf_t>();
        if chain.is_null() || buffer.is_null() {
            return NGX_ERROR as _;
        }
        (*buffer).set_sync(1);
        (*buffer).set_last_buf(u32::from(r == (*r).main));
        (*buffer).set_last_in_chain(1);
        (*chain).buf = buffer;
        (*saved).generated_deny = GeneratedDeny::Pending;
        let header = next_header(r);
        if header == NGX_ERROR as _ || header > NGX_OK as _ {
            (*saved).generated_deny = GeneratedDeny::Failed;
            return header;
        }
        // Core commit metadata remains the original pre-decision state. The
        // existing log callback records a host action only after real status
        // and header_sent match the native decision, then performs normal P5.
        let result = next_body(r, chain);
        (*saved).generated_deny =
            GeneratedDeny::from_filter_result(result as isize, NGX_OK as isize, NGX_AGAIN as isize);
        result
    }
}

unsafe fn buffered_body(
    r: *mut ngx_http_request_t,
    saved: *mut NgxRequestCtx,
    chain: *mut ngx_chain_t,
) -> ngx_int_t {
    unsafe {
        if (*r).header_sent() != 0 || (*saved).headers_committed || (*saved).body_committed {
            return buffered_failure(r, saved);
        }
        let Ok((eos, _)) = buffered_chain_facts(r, chain) else {
            return buffered_failure(r, saved);
        };
        if (*saved)
            .session
            .with_dependent_mut(|_, tx| tx.set_response_commit_state(false, false))
            .is_err()
        {
            return buffered_failure(r, saved);
        }
        if request::visit_chain(chain, |chunk| {
            (*saved)
                .response_capture
                .as_mut()
                .ok_or_else(capture_error)?
                .append(chunk)
                .map_err(|_| capture_error())?;
            (*saved).engine_call(|tx| tx.append_response_body_chunk(chunk))
        })
        .is_err()
        {
            return buffered_failure(r, saved);
        }
        consume_captured_chain(chain);
        if !eos {
            return NGX_OK as _;
        }
        if finish_body(saved).is_err()
            || (*saved)
                .response_capture
                .as_mut()
                .ok_or_else(capture_error)
                .and_then(|capture| capture.finish().map_err(|_| capture_error()))
                .is_err()
        {
            return buffered_failure(r, saved);
        }
        (*saved).response_header_deferred = false;
        (*r).set_buffered((*r).buffered() & !MODSECURITY_BUFFERED);
        if (*saved).terminal.is_some() {
            (*saved).decision_applied = true;
            (*saved).response_capture = None;
            return empty_decision_response(r, saved, FilterPhase::Body);
        }
        let Ok(replay) = replay_chain(r, saved) else {
            return buffered_failure(r, saved);
        };
        let header = next_header(r);
        if header == NGX_ERROR as _ || header > NGX_OK as _ {
            return header;
        }
        (*saved).headers_committed |= (*r).header_sent() != 0;
        let result = next_body(r, replay);
        if result == NGX_ERROR as _ {
            return result;
        }
        (*saved).body_committed |= (*saved)
            .response_capture
            .as_ref()
            .is_some_and(|capture| capture.len() != 0);
        let headers = (*saved).headers_committed;
        let body = (*saved).body_committed;
        if (*saved)
            .session
            .with_dependent_mut(|_, tx| tx.set_response_commit_state(headers, body))
            .is_err()
        {
            return NGX_ERROR as _;
        }
        result
    }
}

unsafe fn safe_continuation(saved: *mut NgxRequestCtx) -> bool {
    unsafe {
        (*saved).terminal.as_ref().is_some_and(|owned| {
            (*saved)
                .session
                .with_dependent(|_, tx| tx.can_continue_committed_safe_response(&owned.view()))
        })
    }
}
