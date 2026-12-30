// SPDX-License-Identifier: Apache-2.0
//! Bounded per-module request context. No transport is cloned or recreated.
use crate::AdapterError;

/// A single outstanding owner for this first buffered profile. An unexpected
/// overlapping callback fails explicitly instead of replacing its transaction.
pub struct ContextSlot<T> {
    next: i32,
    pending: Option<(i32, T)>,
}

impl<T> Default for ContextSlot<T> {
    fn default() -> Self {
        Self {
            next: 1,
            pending: None,
        }
    }
}

impl<T> ContextSlot<T> {
    /// Whether a new request can begin before opening a native connection.
    pub fn available(&self) -> bool {
        self.pending.is_none() && self.next < i32::MAX
    }

    /// Stores the original owner and returns a positive, nonreused SDK context.
    ///
    /// # Errors
    /// Rejects overlap and context exhaustion without replacing the old owner.
    pub fn store(&mut self, value: T) -> Result<i32, AdapterError> {
        if !self.available() {
            return Err(AdapterError::Context);
        }
        let context = self.next;
        self.next += 1;
        self.pending = Some((context, value));
        Ok(context)
    }

    /// Consumes the matching owner once. A mismatched callback drops the pending
    /// owner and fails closed; it can never borrow another request's transaction.
    ///
    /// # Errors
    /// Rejects missing, stale, zero or mismatched callback context.
    pub fn take(&mut self, context: i32) -> Result<T, AdapterError> {
        let (expected, value) = self.pending.take().ok_or(AdapterError::Context)?;
        if context != expected {
            return Err(AdapterError::Context);
        }
        Ok(value)
    }
}
