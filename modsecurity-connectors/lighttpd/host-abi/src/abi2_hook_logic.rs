// SPDX-License-Identifier: Apache-2.0
//! Rust implementation draft of the owned ABI-2 hook bookkeeping.
//! Host is a Rust adapter over bindgen declarations and unchanged external APIs.
//! This file alone is not a linked/qualified lighttpd integration.
#![forbid(unsafe_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum BodyResult {
    Continue = 0,
    Error = 1,
    Abort = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidRange,
    Overflow,
    Callback(BodyResult),
    RequestHandler(i32),
    Host,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BodyState {
    pub http1: bool,
    pub response_started: bool,
    pub response_eos: bool,
    pub suppressed: bool,
    pub response_offset: i64,
    pub request_eos: bool,
    pub request_length: i64,
    pub request_bytes_in: i64,
    pub request_bytes_out: i64,
    pub response_remaining: i64,
    pub decoded_response: bool,
    pub decoder_done: bool,
    pub written: i64,
}

/// Methods must copy state and release every Rust borrow before calling a plugin.
/// No borrowed bytes may escape a callback. Only native actual state may supply
/// EOS/commit/error; reset alone never creates EOS or a normal native finish.
pub trait Host {
    fn state(&self) -> Result<BodyState, Error>;
    fn response_state(&self, offset: i64, eos: bool, suppressed: bool) -> Result<(), Error>;
    fn request_eos(&self, eos: bool) -> Result<(), Error>;
    fn response_callback(&self, bytes: &[u8], offset: i64, eos: bool) -> BodyResult;
    fn request_callback(
        &self,
        queue_offset: i64,
        length: i64,
        stream_offset: i64,
        eos: bool,
    ) -> Result<(), Error>;
    fn upstream_abort_callback(&self) -> BodyResult;
    fn clear_unsent_queue_preserving_written(&self, written: i64) -> Result<(), Error>;
    fn backend_error(&self) -> Result<(), Error>;
}

pub fn entity(host: &impl Host, bytes: &[u8], eos: bool) -> Result<(), Error> {
    let before = host.state()?;
    if !before.http1 || before.response_eos || before.suppressed || (bytes.is_empty() && !eos) {
        return Ok(());
    }
    let length = i64::try_from(bytes.len()).map_err(|_| Error::Overflow)?;
    if before.response_offset < 0 {
        return Err(Error::InvalidRange);
    }
    before
        .response_offset
        .checked_add(length)
        .ok_or(Error::Overflow)?;
    let result = host.response_callback(bytes, before.response_offset, eos);
    if result != BodyResult::Continue {
        return Err(Error::Callback(result));
    }
    // The callback can legitimately clear or replace the host response. Reload
    // state, matching the original C's post-callback increment; retain no borrow.
    let after = host.state()?;
    let next = after
        .response_offset
        .checked_add(length)
        .ok_or(Error::Overflow)?;
    host.response_state(next, after.response_eos || eos, after.suppressed)
}

pub fn entity_close(host: &impl Host) -> Result<(), Error> {
    entity(host, &[], true)
}

/// Invoke exactly at the original h1 reader's post-read/pre-handoff seam.
/// Delegating the whole old reader and observing only its return is insufficient
/// to distinguish every partial-read/parser/error branch at this position.
pub fn request_progress(host: &impl Host, before: i64) -> Result<(), Error> {
    let after = host.state()?;
    if before < 0 || after.request_bytes_in < before || after.request_bytes_out < 0 {
        return Err(Error::InvalidRange);
    }
    let eos = !after.request_eos
        && after.request_length >= 0
        && after.request_bytes_in == after.request_length;
    let length = after.request_bytes_in - before;
    if length != 0 || eos {
        let queue_offset = before
            .checked_sub(after.request_bytes_out)
            .ok_or(Error::Overflow)?;
        if queue_offset < 0 {
            return Err(Error::InvalidRange);
        }
        host.request_callback(queue_offset, length, before, eos)?;
        if eos {
            host.request_eos(true)?;
        }
    }
    Ok(())
}

/// The Rust gw_recv_response port calls this before its authorizer/close path.
/// true means the original upstream EOF was incomplete and normal EOS is refused.
pub fn incomplete_upstream_finish(host: &impl Host) -> Result<bool, Error> {
    let state = host.state()?;
    if state.response_started
        && (state.response_remaining > 0 || (state.decoded_response && !state.decoder_done))
    {
        if !state.response_eos {
            host.response_state(state.response_offset, true, state.suppressed)?;
            let _result = host.upstream_abort_callback();
            // Callback result was also ignored by the existing EOF patch; the
            // host always enters backend-error and closes this gateway stream.
        }
        host.backend_error()?;
        return Ok(true);
    }
    Ok(false)
}

pub fn abort_response(host: &impl Host) -> Result<bool, Error> {
    let state = host.state()?;
    if !state.http1 || !state.response_started || state.written <= 0 {
        return Ok(false);
    }
    host.clear_unsent_queue_preserving_written(state.written)?;
    host.backend_error()?;
    Ok(true)
}

pub fn body_clear(host: &impl Host) -> Result<(), Error> {
    host.response_state(0, false, false)
}
pub fn request_reset(host: &impl Host) -> Result<(), Error> {
    host.request_eos(false)
}

pub fn with_suppressed<T>(
    host: &impl Host,
    action: impl FnOnce() -> Result<T, Error>,
) -> Result<T, Error> {
    let before = host.state()?;
    host.response_state(before.response_offset, before.response_eos, true)?;
    let result = action();
    let after = host.state()?;
    host.response_state(after.response_offset, after.response_eos, before.suppressed)?;
    result
}

/// Add sizeof(callback row), not a one-byte step, only after HANDLER_GO_ON.
/// The real specialized response_prepare port owns the callback pointer walk.
pub fn next_response_step(step: u32, callback_row_size: usize) -> Result<u32, Error> {
    let bytes = u32::try_from(callback_row_size).map_err(|_| Error::Overflow)?;
    step.checked_add(bytes).ok_or(Error::Overflow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    struct Fixture {
        state: RefCell<BodyState>,
        output: RefCell<Vec<(Vec<u8>, i64, bool)>>,
        result: Cell<BodyResult>,
        aborts: Cell<usize>,
        failures: Cell<usize>,
        queue_clear: Cell<Option<i64>>,
        request: RefCell<Vec<(i64, i64, i64, bool)>>,
    }
    impl Fixture {
        fn new() -> Self {
            Self {
                state: RefCell::new(BodyState {
                    http1: true,
                    response_started: true,
                    request_length: 6,
                    ..BodyState::default()
                }),
                output: RefCell::new(Vec::new()),
                result: Cell::new(BodyResult::Continue),
                aborts: Cell::new(0),
                failures: Cell::new(0),
                queue_clear: Cell::new(None),
                request: RefCell::new(Vec::new()),
            }
        }
    }
    impl Host for Fixture {
        fn state(&self) -> Result<BodyState, Error> {
            Ok(*self.state.borrow())
        }
        fn response_state(&self, offset: i64, eos: bool, suppressed: bool) -> Result<(), Error> {
            let mut s = self.state.borrow_mut();
            s.response_offset = offset;
            s.response_eos = eos;
            s.suppressed = suppressed;
            Ok(())
        }
        fn request_eos(&self, eos: bool) -> Result<(), Error> {
            self.state.borrow_mut().request_eos = eos;
            Ok(())
        }
        fn response_callback(&self, bytes: &[u8], offset: i64, eos: bool) -> BodyResult {
            self.output.borrow_mut().push((bytes.to_vec(), offset, eos));
            self.result.get()
        }
        fn request_callback(&self, q: i64, l: i64, s: i64, e: bool) -> Result<(), Error> {
            self.request.borrow_mut().push((q, l, s, e));
            Ok(())
        }
        fn upstream_abort_callback(&self) -> BodyResult {
            self.aborts.set(self.aborts.get() + 1);
            self.result.get()
        }
        fn clear_unsent_queue_preserving_written(&self, n: i64) -> Result<(), Error> {
            self.queue_clear.set(Some(n));
            Ok(())
        }
        fn backend_error(&self) -> Result<(), Error> {
            self.failures.set(self.failures.get() + 1);
            Ok(())
        }
    }

    #[test]
    fn borrowed_entity_ranges_are_monotonic_and_eos_is_single() {
        let h = Fixture::new();
        entity(&h, b"ab", false).unwrap();
        entity(&h, b"c", false).unwrap();
        entity_close(&h).unwrap();
        entity_close(&h).unwrap();
        assert_eq!(
            *h.output.borrow(),
            vec![
                (b"ab".to_vec(), 0, false),
                (b"c".to_vec(), 2, false),
                (vec![], 3, true)
            ]
        );
    }
    #[test]
    fn callback_abort_does_not_advance_the_range() {
        let h = Fixture::new();
        h.result.set(BodyResult::Abort);
        assert_eq!(
            entity(&h, b"x", false),
            Err(Error::Callback(BodyResult::Abort))
        );
        assert_eq!(h.state.borrow().response_offset, 0);
    }
    #[test]
    fn transfer_framing_is_suppressed_and_offsets_do_not_move() {
        let h = Fixture::new();
        with_suppressed(&h, || entity(&h, b"0\r\nX-End: yes\r\n\r\n", false)).unwrap();
        assert!(h.output.borrow().is_empty());
        assert!(!h.state.borrow().suppressed);
        assert_eq!(h.state.borrow().response_offset, 0);
    }
    #[test]
    fn request_queue_offsets_and_single_eos_are_original_ranges() {
        let h = Fixture::new();
        h.state.borrow_mut().request_bytes_in = 3;
        request_progress(&h, 0).unwrap();
        h.state.borrow_mut().request_bytes_out = 1;
        h.state.borrow_mut().request_bytes_in = 6;
        request_progress(&h, 3).unwrap();
        request_progress(&h, 6).unwrap();
        assert_eq!(*h.request.borrow(), vec![(0, 3, 0, false), (2, 3, 3, true)]);
    }
    #[test]
    fn incomplete_upstream_does_not_create_normal_eos() {
        let h = Fixture::new();
        h.state.borrow_mut().response_remaining = 4;
        assert!(incomplete_upstream_finish(&h).unwrap());
        assert_eq!(h.aborts.get(), 1);
        assert!(h.output.borrow().is_empty());
        assert_eq!(h.failures.get(), 1);
    }
    #[test]
    fn strict_abort_preserves_actual_written_count_and_drops_unsent_data() {
        let h = Fixture::new();
        h.state.borrow_mut().written = 12;
        assert!(abort_response(&h).unwrap());
        assert_eq!(h.queue_clear.get(), Some(12));
        assert_eq!(h.failures.get(), 1);
    }
    #[test]
    fn reset_creates_no_eos_or_success() {
        let h = Fixture::new();
        entity(&h, b"a", false).unwrap();
        body_clear(&h).unwrap();
        request_reset(&h).unwrap();
        assert_eq!(h.output.borrow().len(), 1);
        assert!(!h.state.borrow().response_eos);
        assert_eq!(next_response_step(16, 16).unwrap(), 32);
    }
}
