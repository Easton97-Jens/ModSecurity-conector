// SPDX-License-Identifier: Apache-2.0
//! Port of `common/include/msconnector/logging.h` (header-only).
//!
//! A connector-neutral log record and a logger that forwards it to the host.
//!
//! Mapping decisions:
//! - C's `msconnector_logger` (callback plus `userdata`) becomes the
//!   [`Logger`] trait; the implementor owns its state. Closures
//!   `Fn(&LogRecord)` are loggers too.
//! - C NULL strings map to `None`; a NULL logger, a NULL callback or a NULL
//!   record make [`log()`] a no-op, so the logger and the record are `Option`.
//!
//! Note: no C module includes this header today; the port keeps its public API.

/// `enum msconnector_log_level`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(i32)]
pub enum LogLevel {
    /// `MSCONNECTOR_LOG_TRACE`
    Trace = 0,
    /// `MSCONNECTOR_LOG_DEBUG`
    Debug = 1,
    /// `MSCONNECTOR_LOG_INFO`
    Info = 2,
    /// `MSCONNECTOR_LOG_WARN`
    Warn = 3,
    /// `MSCONNECTOR_LOG_ERROR`
    Error = 4,
}

/// `msconnector_log_record`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogRecord<'a> {
    /// C `level`.
    pub level: LogLevel,
    /// C `transaction_id`; `None` is `NULL`.
    pub transaction_id: Option<&'a str>,
    /// C `message`; `None` is `NULL`.
    pub message: Option<&'a str>,
    /// C `source`; `None` is `NULL`.
    pub source: Option<&'a str>,
}

/// `msconnector_logger`: receives every record passed to [`log()`].
pub trait Logger {
    /// C `callback(userdata, record)`.
    fn log(&self, record: &LogRecord<'_>);
}

impl<F: Fn(&LogRecord<'_>)> Logger for F {
    fn log(&self, record: &LogRecord<'_>) {
        self(record);
    }
}

/// `msconnector_log`: forward `record` to `logger` when both are present.
pub fn log(logger: Option<&dyn Logger>, record: Option<&LogRecord<'_>>) {
    if let (Some(logger), Some(record)) = (logger, record) {
        logger.log(record);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn levels_match_c() {
        let levels = [
            LogLevel::Trace,
            LogLevel::Debug,
            LogLevel::Info,
            LogLevel::Warn,
            LogLevel::Error,
        ];
        for (expected, level) in levels.into_iter().enumerate() {
            assert_eq!(level as i32, i32::try_from(expected).unwrap_or(-1));
        }
        assert!(LogLevel::Trace < LogLevel::Error);
    }

    #[test]
    fn log_forwards_only_with_logger_and_record() {
        let seen = RefCell::new(Vec::new());
        let logger = |record: &LogRecord<'_>| {
            seen.borrow_mut()
                .push((record.level, record.message.map(str::to_owned)));
        };
        let record = LogRecord {
            level: LogLevel::Warn,
            transaction_id: Some("tx-1"),
            message: Some("body limit reached"),
            source: Some("test"),
        };
        log(Some(&logger), Some(&record));
        log(Some(&logger), None);
        log(None, Some(&record));
        assert_eq!(
            *seen.borrow(),
            [(LogLevel::Warn, Some("body limit reached".to_owned()))]
        );
    }
}
