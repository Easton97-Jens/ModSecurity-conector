// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/memory.c` and `common/include/msconnector/memory.h`.
//!
//! Byte-budget accounting of the C checked allocator, and a secure zeroing
//! helper.
//!
//! Mapping decision: Rust owns allocation, so [`MemoryBudget`] keeps only the
//! accounting of `msconnector_allocator` (`bytes_allocated`, `max_bytes`) and
//! has no `alloc`/`free` callbacks or `userdata`. The caller reserves budget
//! with [`MemoryBudget::alloc_checked`] before it allocates, and returns it
//! with [`MemoryBudget::free_checked`] when the allocation is released (or
//! when its own allocation fails after a successful reservation). The C
//! early returns for a NULL allocator, a NULL pointer or a missing callback
//! have no counterpart.

use core::sync::atomic::{compiler_fence, Ordering};

use zeroize::Zeroize;

/// The accounting part of `msconnector_allocator`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryBudget {
    bytes_allocated: usize,
    max_bytes: usize,
}

impl MemoryBudget {
    /// `msconnector_allocator_init`: nothing allocated, budget `max_bytes`.
    #[must_use]
    pub const fn new(max_bytes: usize) -> Self {
        Self {
            bytes_allocated: 0,
            max_bytes,
        }
    }

    /// C `bytes_allocated`.
    #[must_use]
    pub const fn bytes_allocated(&self) -> usize {
        self.bytes_allocated
    }

    /// C `max_bytes`.
    #[must_use]
    pub const fn max_bytes(&self) -> usize {
        self.max_bytes
    }

    /// The accounting of `msconnector_alloc_checked`: reserve `size` bytes.
    ///
    /// Refuses (`false`, nothing changes) a zero `size` and any `size` that
    /// does not fit the remaining budget. The check is written like C,
    /// without overflow: `size > max_bytes` or
    /// `bytes_allocated > max_bytes - size`.
    #[must_use]
    pub const fn alloc_checked(&mut self, size: usize) -> bool {
        if size == 0 {
            return false;
        }
        if size > self.max_bytes || self.bytes_allocated > self.max_bytes - size {
            return false;
        }
        self.bytes_allocated += size;
        true
    }

    /// The accounting of `msconnector_free_checked`: return `size` bytes;
    /// a `size` larger than the allocated total saturates at `0`.
    pub const fn free_checked(&mut self, size: usize) {
        self.bytes_allocated = self.bytes_allocated.saturating_sub(size);
    }

    /// `msconnector_allocator_within_limit`: `bytes_allocated <= max_bytes`.
    #[must_use]
    pub const fn within_limit(&self) -> bool {
        self.bytes_allocated <= self.max_bytes
    }
}

/// `msconnector_secure_zero`: zero `bytes` using the [`zeroize`] crate's
/// secure-zeroing primitive. This prevents the compiler from eliding the
/// zeroing as dead stores. `zeroize::Zeroize::zeroize` is implemented with
/// `write_volatile` internally and is the standard safe Rust abstraction for
/// this purpose; no project-owned `unsafe` is needed here.
///
/// The zeroing covers every byte of `bytes` and is ordered with a compiler
/// fence (`SeqCst`) so that later code cannot be reordered before it.
pub fn secure_zero(bytes: &mut [u8]) {
    bytes.zeroize();
    compiler_fence(Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_matches_c() {
        let budget = MemoryBudget::new(64);
        assert_eq!(budget.bytes_allocated(), 0);
        assert_eq!(budget.max_bytes(), 64);
        assert!(budget.within_limit());
    }

    #[test]
    fn alloc_checks_budget_like_c() {
        let mut budget = MemoryBudget::new(10);
        assert!(!budget.alloc_checked(0));
        assert!(!budget.alloc_checked(11));
        assert_eq!(budget.bytes_allocated(), 0);
        assert!(budget.alloc_checked(4));
        assert!(budget.alloc_checked(6));
        assert_eq!(budget.bytes_allocated(), 10);
        assert!(!budget.alloc_checked(1));
        assert_eq!(budget.bytes_allocated(), 10);
        assert!(budget.within_limit());
    }

    #[test]
    fn alloc_never_overflows() {
        let mut budget = MemoryBudget::new(usize::MAX);
        assert!(budget.alloc_checked(usize::MAX - 1));
        assert!(!budget.alloc_checked(2));
        assert!(!budget.alloc_checked(usize::MAX));
        assert!(budget.alloc_checked(1));
        assert_eq!(budget.bytes_allocated(), usize::MAX);
        assert!(!budget.alloc_checked(1));

        let mut zero = MemoryBudget::new(0);
        assert!(!zero.alloc_checked(1));
        assert!(!zero.alloc_checked(usize::MAX));
    }

    #[test]
    fn free_saturates_at_zero() {
        let mut budget = MemoryBudget::new(10);
        assert!(budget.alloc_checked(5));
        budget.free_checked(3);
        assert_eq!(budget.bytes_allocated(), 2);
        budget.free_checked(3);
        assert_eq!(budget.bytes_allocated(), 0);
        budget.free_checked(usize::MAX);
        assert_eq!(budget.bytes_allocated(), 0);
        assert!(budget.alloc_checked(10));
        budget.free_checked(0);
        assert_eq!(budget.bytes_allocated(), 10);
    }

    #[test]
    fn secure_zero_clears_every_byte() {
        let mut secret = *b"top-secret-token";
        secure_zero(&mut secret);
        assert_eq!(secret, [0u8; 16]);
        let mut partial = *b"abcdef";
        secure_zero(&mut partial[1..4]);
        assert_eq!(&partial, b"a\0\0\0ef");
        let mut empty: [u8; 0] = [];
        secure_zero(&mut empty);
    }
}
