// SPDX-License-Identifier: Apache-2.0
//! Delayed APR output. Original data is spooled and inspected once; file buckets
//! and setaside-capable metadata preserve order. No downstream callback occurs
//! until EOS and P4. EOR is never retained in the request-owned capture brigade.
use super::*;
use crate::buffered::{rejection_route, Metadata, Rejection, Stage};
use modsecurity_core::decision_action;
use std::slice;

unsafe fn with_capture<T>(
    saved: *mut NativeRequest,
    action: impl FnOnce(&mut crate::buffered::Capture) -> T,
) -> Result<T, Error> {
    // The closure cannot return a borrow into the temporary context borrow.
    let state = unsafe { (*saved).response_capture.as_mut().ok_or_else(host_error)? };
    Ok(action(state))
}

/// Expand APR_BUCKET_REMOVE/INIT using SDK-generated members, not ABI offsets.
unsafe fn detach(bucket: *mut apr_bucket) -> Result<(), Error> {
    unsafe {
        let previous = (*bucket).link.prev;
        let next = (*bucket).link.next;
        if previous.is_null() || next.is_null() {
            return Err(host_error());
        }
        (*previous).link.next = next;
        (*next).link.prev = previous;
        (*bucket).link.next = bucket;
        (*bucket).link.prev = bucket;
        Ok(())
    }
}
unsafe fn delete_data(bucket: *mut apr_bucket) -> Result<(), Error> {
    unsafe {
        let kind = (*bucket).type_.as_ref().ok_or_else(host_error)?;
        let destroy = kind.destroy.ok_or_else(host_error)?;
        let free = (*bucket).free.ok_or_else(host_error)?;
        detach(bucket)?;
        destroy((*bucket).data);
        free(bucket.cast());
        Ok(())
    }
}
unsafe fn ensure_spool(r: *mut request_rec, saved: *mut NativeRequest) -> Result<(), Error> {
    unsafe {
        if (*saved).response_capture_brigade != 0 {
            return Ok(());
        }
        let name = ap_runtime_dir_relative((*r).pool, c"modsecurity-response-XXXXXX".as_ptr());
        if name.is_null() {
            return Err(host_error());
        }
        let template = apr_pstrdup((*r).pool, name);
        if template.is_null() {
            return Err(host_error());
        }
        let flags = APR_FOPEN_CREATE
            | APR_FOPEN_READ
            | APR_FOPEN_WRITE
            | APR_FOPEN_EXCL
            | APR_FOPEN_DELONCLOSE
            | APR_FOPEN_BINARY;
        let mut file = ptr::null_mut();
        // No APR_FOPEN_BUFFERED: each successful write is visible to APR's
        // later file-bucket reads without a separate file-buffer flush.
        if apr_file_mktemp(&mut file, template, flags as _, (*r).pool) != 0 || file.is_null() {
            return Err(host_error());
        }
        (*saved).response_capture_file = file as usize;
        // File cleanup is registered first, brigade cleanup second. Both run
        // before the earlier NativeRequest cleanup releases its quota.
        let brigade = apr_brigade_create((*r).pool, (*(*r).connection).bucket_alloc);
        if brigade.is_null() {
            return Err(host_error());
        }
        (*saved).response_capture_brigade = brigade as usize;
        Ok(())
    }
}
unsafe fn discard_storage(saved: *mut NativeRequest) -> Result<(), Error> {
    unsafe {
        if (*saved).response_capture_brigade != 0 {
            let bb = (*saved).response_capture_brigade as *mut apr_bucket_brigade;
            if apr_brigade_cleanup(bb.cast()) != 0 {
                return Err(host_error());
            }
        }
        if (*saved).response_capture_file != 0 {
            let file = (*saved).response_capture_file as *mut apr_file_t;
            let status = apr_file_close(file);
            (*saved).response_capture_file = 0;
            if status != 0 {
                return Err(host_error());
            }
        }
        with_capture(saved, |state| state.discard())?.map_err(|_| host_error())
    }
}

/// Remove only the pre-EOR prefix. Destroying EOR can destroy r->pool and the
/// current NativeRequest; its caller retains that original bucket on failure.
unsafe fn discard_prefix(bb: *mut apr_bucket_brigade) -> Result<(), Error> {
    unsafe {
        let sentinel = ptr::addr_of_mut!((*bb).list).cast::<apr_bucket>();
        let mut count = 0usize;
        loop {
            let bucket = (*bb).list.next;
            if bucket == sentinel {
                break;
            }
            count += 1;
            if bucket.is_null() || count > 65_536 {
                return Err(host_error());
            }
            if ptr::eq((*bucket).type_, ptr::addr_of!(ap_bucket_type_eor)) {
                return Ok(());
            }
            delete_data(bucket)?;
        }
        Ok(())
    }
}

pub(super) unsafe fn reject(
    filter: *mut ap_filter_t,
    bb: *mut apr_bucket_brigade,
    saved: *mut NativeRequest,
) -> Result<apr_status_t, Error> {
    unsafe {
        let r = (*filter).r;
        let action = {
            let decision = (*saved).terminal.as_ref().map(OwnedDecision::view);
            decision_action::from_decision(decision.as_ref())
        };
        let status = request::decision_status(r, saved);
        let rejection = rejection_route(action, status, DONE).ok_or_else(host_error)?;
        discard_storage(saved)?;
        discard_prefix(bb)?;
        (*saved).error_emitting = true;
        ap_remove_output_filter(filter);
        match rejection {
            // Reuse the existing actual Apache abort/HostAction path. This
            // policy outcome is not a failed Native session. EOR stays in bb.
            Rejection::TransportAbort => Ok(response::abort_output(r, saved)),
            Rejection::Http(status) => {
                // The actual host error handler changes status/headers and
                // emits through the remaining filters. Never clean EOR here
                // or access saved/r/filter after this reentrant callback.
                ap_die(status, r);
                Ok(AP_FILTER_ERROR as _)
            }
        }
    }
}

unsafe fn upstream_error(
    filter: *mut ap_filter_t,
    bb: *mut apr_bucket_brigade,
    saved: *mut NativeRequest,
) -> Result<apr_status_t, Error> {
    unsafe {
        // All earlier original bytes/metadata were captured, not forwarded.
        // The existing ERROR bucket is now first, as required by Apache.
        discard_storage(saved)?;
        let next = (*filter).next;
        mark_failed((*filter).r, saved);
        (*saved).error_emitting = true;
        ap_remove_output_filter(filter);
        Ok(ap_pass_brigade(next, bb))
    }
}

unsafe fn validate_eos_tail(bb: *mut apr_bucket_brigade) -> Result<(), Error> {
    unsafe {
        let sentinel = ptr::addr_of_mut!((*bb).list).cast::<apr_bucket>();
        let mut bucket = (*bb).list.next;
        let mut count = 0usize;
        while bucket != sentinel {
            count += 1;
            if bucket.is_null() || count > 65_536 {
                return Err(host_error());
            }
            let kind = (*bucket).type_.as_ref().ok_or_else(host_error)?;
            if kind.is_metadata == apr_bucket_type_t_APR_BUCKET_DATA
                || ptr::eq((*bucket).type_, ptr::addr_of!(apr_bucket_type_eos))
                || ptr::eq((*bucket).type_, ptr::addr_of!(ap_bucket_type_error))
                || (ptr::eq((*bucket).type_, ptr::addr_of!(ap_bucket_type_eor))
                    && (*bucket).link.next != sentinel)
            {
                return Err(host_error());
            }
            bucket = (*bucket).link.next;
        }
        Ok(())
    }
}

/// APR_BRIGADE_PREPEND(input, captured), expanded through generated fields.
/// The captured brigade never owns EOR. EOR stays in the original caller-owned
/// input while the complete captured prefix is spliced immediately before it.
unsafe fn prepend_capture(
    input: *mut apr_bucket_brigade,
    captured: *mut apr_bucket_brigade,
) -> Result<(), Error> {
    unsafe {
        if input == captured {
            return Err(host_error());
        }
        let source_sentinel = ptr::addr_of_mut!((*captured).list).cast::<apr_bucket>();
        let destination_sentinel = ptr::addr_of_mut!((*input).list).cast::<apr_bucket>();
        let first = (*captured).list.next;
        let last = (*captured).list.prev;
        let previous_first = (*input).list.next;
        if first.is_null()
            || last.is_null()
            || previous_first.is_null()
            || first == source_sentinel
            || last == source_sentinel
        {
            return Err(host_error());
        }
        (*first).link.prev = destination_sentinel;
        (*last).link.next = previous_first;
        (*previous_first).link.prev = last;
        (*input).list.next = first;
        (*captured).list.next = source_sentinel;
        (*captured).list.prev = source_sentinel;
        Ok(())
    }
}

unsafe fn replay(
    filter: *mut ap_filter_t,
    input_tail: *mut apr_bucket_brigade,
    saved: *mut NativeRequest,
) -> Result<apr_status_t, Error> {
    unsafe {
        let out = (*saved).response_capture_brigade as *mut apr_bucket_brigade;
        if out.is_null() || (*saved).headers_committed || (*saved).body_committed {
            return Err(host_error());
        }
        with_capture(saved, |state| state.start_replay())?.map_err(|_| host_error())?;
        let has_body = with_capture(saved, |state| state.bytes())? != 0;
        // Invocation is the conservative monotonic commitment boundary. The
        // Native owner call precedes it. No Rust context access follows pass:
        // a final EOR can destroy the request pool inside the downstream chain.
        (*saved).session.set_response_commit_state(true, has_body)?;
        (*saved).headers_committed = true;
        (*saved).body_committed = has_body;
        let next = (*filter).next;
        prepend_capture(input_tail, out)?;
        ap_remove_output_filter(filter);
        // One invocation preserves FLUSH/data/EOS/tail order and avoids
        // reusing a downstream filter that may remove itself on that EOS.
        Ok(ap_pass_brigade(next, input_tail))
    }
}

pub(super) unsafe fn output(
    filter: *mut ap_filter_t,
    bb: *mut apr_bucket_brigade,
    saved: *mut NativeRequest,
) -> Result<apr_status_t, Error> {
    unsafe {
        if with_capture(saved, |state| state.stage())? != Stage::Collecting
            || (*saved).headers_committed
            || (*saved).body_committed
        {
            return Err(host_error());
        }
        let r = (*filter).r;
        ensure_spool(r, saved)?;
        let out = (*saved).response_capture_brigade as *mut apr_bucket_brigade;
        let file = (*saved).response_capture_file as *mut apr_file_t;
        let sentinel = ptr::addr_of_mut!((*bb).list).cast::<apr_bucket>();
        let mut visits = 0usize;
        loop {
            let bucket = (*bb).list.next;
            if bucket == sentinel {
                break;
            }
            visits += 1;
            if bucket.is_null() || visits > 65_536 {
                return Err(host_error());
            }
            let kind = (*bucket).type_.as_ref().ok_or_else(host_error)?;
            if ptr::eq((*bucket).type_, ptr::addr_of!(ap_bucket_type_error)) {
                return upstream_error(filter, bb, saved);
            }
            if kind.is_metadata == apr_bucket_type_t_APR_BUCKET_DATA {
                let mut data = ptr::null();
                let mut length = 0usize;
                let read = kind.read.ok_or_else(host_error)?;
                if read(
                    bucket,
                    &mut data,
                    &mut length,
                    apr_read_type_e_APR_BLOCK_READ,
                ) != 0
                    || (length != 0 && data.is_null())
                    || length > isize::MAX as usize
                {
                    return Err(host_error());
                }
                let offset = with_capture(saved, |state| state.bytes())?;
                with_capture(saved, |state| state.reserve_data(length))?
                    .map_err(|_| host_error())?;
                if length != 0 {
                    let chunk = slice::from_raw_parts(data.cast::<u8>(), length);
                    let mut written = 0usize;
                    if apr_file_write_full(file, data.cast(), length, &mut written) != 0
                        || written != length
                    {
                        return Err(host_error());
                    }
                    (*saved).session.append_response_body(chunk)?;
                    let replay_bucket = apr_bucket_file_create(
                        file,
                        offset.try_into().map_err(|_| host_error())?,
                        length,
                        (*r).pool,
                        (*(*r).connection).bucket_alloc,
                    );
                    request::append_bucket(out, replay_bucket)?;
                }
                // Reading a file bucket may insert its remainder. Removing the
                // now-read bucket follows that resulting ring, not an old next.
                delete_data(bucket)?;
                continue;
            }
            let eos = ptr::eq((*bucket).type_, ptr::addr_of!(apr_bucket_type_eos));
            let metadata = if ptr::eq((*bucket).type_, ptr::addr_of!(ap_bucket_type_eor)) {
                // reserve_metadata rejects EOR without consuming/destroying it.
                Metadata::Eor
            } else if eos {
                Metadata::Eos
            } else if ptr::eq((*bucket).type_, ptr::addr_of!(apr_bucket_type_flush)) {
                Metadata::Flush
            } else {
                Metadata::Other
            };
            with_capture(saved, |state| state.reserve_metadata(metadata))?
                .map_err(|_| host_error())?;
            let setaside = kind.setaside.ok_or_else(host_error)?;
            if setaside(bucket, (*r).pool) != 0 {
                return Err(host_error());
            }
            detach(bucket)?;
            request::append_bucket(out, bucket)?;
            if !eos {
                continue;
            }
            validate_eos_tail(bb)?;
            let decision = (*saved).session.finish_response_body()?;
            with_capture(saved, |state| state.finish_inspection())?.map_err(|_| host_error())?;
            (*saved).response_eos = true;
            if decision::is_disruptive(Some(&decision.view())) {
                (*saved).terminal = Some(decision);
                return reject(filter, bb, saved);
            }
            return replay(filter, bb, saved);
        }
        // Data and FLUSH/metadata remain private. Apache may supply more
        // brigades later; success here means retained, not downstream commit.
        Ok(0)
    }
}
