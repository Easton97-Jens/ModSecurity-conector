// SPDX-License-Identifier: Apache-2.0
//! Finite monotonic budget shared by the writes and reads of one exchange.
use std::io;

/// Maximum socket connect or command-exchange time, in nanoseconds.
pub const EXCHANGE_NS: u64 = 500_000_000;

/// Tracks an exchange independently from the native transaction lifetime.
pub struct ExchangeBudget {
    deadline: u64,
    next_command: bool,
}

impl ExchangeBudget {
    /// Starts a finite connect budget at the supplied monotonic time.
    pub fn new(now: u64) -> io::Result<Self> {
        Ok(Self {
            deadline: now
                .checked_add(EXCHANGE_NS)
                .ok_or_else(|| io::Error::other("clock overflow"))?,
            next_command: true,
        })
    }

    /// Starts a new command budget only at its first nonempty write.
    pub fn before_write(&mut self, now: u64) -> io::Result<()> {
        if self.next_command {
            let deadline = now
                .checked_add(EXCHANGE_NS)
                .ok_or_else(|| io::Error::other("clock overflow"))?;
            self.deadline = deadline;
            self.next_command = false;
        }
        self.check(now)
    }

    /// Marks the command as flushed without extending the reply's deadline.
    pub fn flushed(&mut self) {
        self.next_command = true;
    }

    /// The absolute monotonic deadline for the current exchange.
    pub fn deadline(&self) -> u64 {
        self.deadline
    }

    /// Rejects expired budgets before an I/O retry or readiness wait.
    pub fn check(&self, now: u64) -> io::Result<()> {
        if now >= self.deadline {
            Err(io::Error::from(io::ErrorKind::TimedOut))
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_command_rearms_after_origin_idle_on_same_budget() {
        let mut budget = ExchangeBudget::new(0).unwrap();
        budget.before_write(1).unwrap();
        budget.flushed();
        budget.check(EXCHANGE_NS - 1).unwrap();
        // A two-second origin wait must not exhaust the next command's budget.
        budget.before_write(2_000_000_000).unwrap();
        assert_eq!(budget.deadline(), 2_500_000_000);
    }

    #[test]
    fn partial_writes_and_reply_reads_never_extend_exchange() {
        let mut budget = ExchangeBudget::new(10).unwrap();
        budget.before_write(20).unwrap();
        let deadline = budget.deadline();
        budget.before_write(deadline - 1).unwrap();
        assert_eq!(budget.deadline(), deadline);
        budget.flushed();
        assert_eq!(
            budget.check(deadline).unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
    }

    #[test]
    fn monotonic_deadline_overflow_is_an_error() {
        assert!(ExchangeBudget::new(u64::MAX).is_err());
    }
}
