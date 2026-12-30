// SPDX-License-Identifier: Apache-2.0
//! Scoped pinned futures; no detached task or 'static native-state escape.

use super::{error, Error, ErrorCode};
use std::{
    future::{poll_fn, Future},
    pin::Pin,
    task::Poll,
};

pub(super) struct Pool<'a, T> {
    slots: Vec<Pin<Box<dyn Future<Output = T> + 'a>>>,
    maximum: usize,
    cursor: usize,
}
impl<'a, T: 'a> Pool<'a, T> {
    pub(super) fn new(maximum: usize) -> Self {
        Self {
            slots: Vec::with_capacity(maximum),
            maximum,
            cursor: 0,
        }
    }
    pub(super) fn len(&self) -> usize {
        self.slots.len()
    }
    pub(super) fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }
    pub(super) fn push(&mut self, future: impl Future<Output = T> + 'a) -> Result<(), Error> {
        if self.len() >= self.maximum {
            return Err(error(
                ErrorCode::RuntimeUnavailable,
                "owner task admission is exhausted",
            ));
        }
        self.slots.push(Box::pin(future));
        Ok(())
    }
    pub(super) async fn next(&mut self) -> T {
        poll_fn(|context| {
            let size = self.len();
            for step in 0..size {
                let index = (self.cursor + step) % size;
                if let Poll::Ready(value) = self.slots[index].as_mut().poll(context) {
                    // Dropping a completed future cannot drop the returned
                    // connection; ownership is already in value on this owner.
                    drop(self.slots.swap_remove(index));
                    self.cursor = if self.slots.is_empty() {
                        0
                    } else {
                        index % self.len()
                    };
                    return Poll::Ready(value);
                }
            }
            if size != 0 {
                self.cursor = (self.cursor + 1) % size;
            }
            Poll::Pending
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::Cell,
        rc::Rc,
        task::{Context, Waker},
    };
    struct Lease(Rc<Cell<usize>>);
    impl Drop for Lease {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn cancelling_the_poll_retains_queued_ownership_until_the_pool_drops() {
        let drops = Rc::new(Cell::new(0));
        let lease = Lease(Rc::clone(&drops));
        let mut pool = Pool::new(1);
        pool.push(async move {
            let held = lease;
            std::future::pending::<()>().await;
            drop(held);
        })
        .unwrap();
        {
            let mut next = std::pin::pin!(pool.next());
            assert!(next
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop()))
                .is_pending());
        }
        assert_eq!(drops.get(), 0);
        assert_eq!(pool.len(), 1);
        assert_eq!(
            pool.push(async {}).unwrap_err().code,
            ErrorCode::RuntimeUnavailable
        );
        drop(pool);
        assert_eq!(drops.get(), 1);
    }
    #[test]
    fn ready_peers_progress_beside_pending_input_and_capacity_recovers() {
        let mut pool = Pool::new(2);
        pool.push(std::future::pending::<u32>()).unwrap();
        pool.push(async { 7 }).unwrap();
        let mut next = Box::pin(pool.next());
        assert_eq!(
            next.as_mut().poll(&mut Context::from_waker(Waker::noop())),
            Poll::Ready(7)
        );
        drop(next);
        assert_eq!(pool.len(), 1);
        pool.push(async { 9 }).unwrap();
        let mut next = std::pin::pin!(pool.next());
        assert_eq!(
            next.as_mut().poll(&mut Context::from_waker(Waker::noop())),
            Poll::Ready(9)
        );
    }
}
