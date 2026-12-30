// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/rule_event.c` and
//! `common/include/msconnector/rule_event.h`.
//!
//! Events about rule loading: a summary event with the per-source rule
//! counts, and the event of a rule loading error.
//!
//! Mapping decisions:
//! - [`load_event_ex`] writes the reason into the caller buffer as C does
//!   and returns the event borrowing it; `None` is the C return 0.
//! - `msconnector_rule_load_event` is a C stub that always returns 0 (its
//!   event parameter is even `const`); [`load_event`] keeps it for API
//!   parity.

use crate::cbuf;
use crate::error::{self, Error};
use crate::event::Event;
use crate::rule_load_stats::RuleLoadStats;
use crate::status::Status;

/// `msconnector_rule_load_event_ex`: the `rule_load` event for `stats`,
/// with the reason `"inline=N file=N remote=N"` written into
/// `reason_buffer` (C string).
///
/// `None` for missing stats or an empty buffer (buffer untouched), and when
/// the reason does not fit; then `reason_buffer[0]` is NUL, as in C.
pub fn load_event_ex<'a>(
    stats: Option<&RuleLoadStats>,
    connector: Option<&'a str>,
    transaction_id: Option<&'a str>,
    reason_buffer: &'a mut [u8],
) -> Option<Event<'a>> {
    let stats = stats?;
    if reason_buffer.is_empty() {
        return None;
    }
    let reason = format!(
        "inline={} file={} remote={}",
        stats.inline_rules, stats.file_rules, stats.remote_rules
    );
    if cbuf::snprintf(reason_buffer, reason.as_bytes()) {
        reason_buffer[0] = 0;
        return None;
    }
    let reason_buffer: &'a [u8] = reason_buffer;
    let reason = std::str::from_utf8(&reason_buffer[..reason.len()]).ok()?;
    let mut event = Event::new();
    event.meta.level = Some("info");
    event.meta.message_id = Some("MSCONN_EVENT_RULE_LOAD");
    event.meta.message = Some("Rules loaded by common rule loader.");
    event.meta.event = Some("rule_load");
    event.meta.connector = connector;
    event.meta.transaction_id = transaction_id;
    event.decision.status = Status::Ok;
    event.decision.reason = Some(reason);
    Some(event)
}

/// `msconnector_rule_load_event`: a C stub that never produces an event
/// (always `false`); use [`load_event_ex`].
#[must_use]
pub const fn load_event(
    _stats: Option<&RuleLoadStats>,
    _event: Option<&Event<'_>>,
    _connector: Option<&str>,
    _transaction_id: Option<&str>,
) -> bool {
    false
}

/// `msconnector_rule_error_event`: [`error::to_event`] for a rule loading
/// error.
#[must_use]
pub fn error_event<'a>(
    error: Option<&'a Error>,
    connector: Option<&'a str>,
    transaction_id: Option<&'a str>,
) -> Option<Event<'a>> {
    error::to_event(error, connector, transaction_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;

    fn stats() -> RuleLoadStats {
        RuleLoadStats {
            inline_rules: 2,
            file_rules: 30,
            remote_rules: 0,
        }
    }

    #[test]
    fn load_event_borrows_the_formatted_reason() {
        let mut buffer = [b'x'; 64];
        let event = load_event_ex(Some(&stats()), Some("nginx"), None, &mut buffer).expect("event");
        assert_eq!(event.decision.reason, Some("inline=2 file=30 remote=0"));
        assert_eq!(event.meta.event, Some("rule_load"));
        assert_eq!(event.meta.connector, Some("nginx"));
    }

    #[test]
    fn too_small_or_missing_input_gives_no_event() {
        let mut exact = [b'x'; 25];
        assert!(load_event_ex(Some(&stats()), None, None, &mut exact).is_none());
        assert_eq!(
            &exact[..3],
            b"\0nl",
            "C leaves the cut reason behind the cleared first byte"
        );
        let mut fits = [b'x'; 26];
        assert!(load_event_ex(Some(&stats()), None, None, &mut fits).is_some());
        let mut buffer = [b'x'; 8];
        assert!(load_event_ex(None, None, None, &mut buffer).is_none());
        assert_eq!(buffer[0], b'x');
        assert!(load_event_ex(Some(&stats()), None, None, &mut []).is_none());
        assert!(!load_event(Some(&stats()), None, None, None));
    }

    #[test]
    fn error_event_is_the_error_conversion() {
        let error = Error::with(ErrorCode::RuleParseFailed, "bad rule", "rule_loader");
        let event = error_event(Some(&error), Some("apache"), Some("t1")).expect("event");
        assert_eq!(event.meta.message, Some("bad rule"));
        assert!(error_event(None, None, None).is_none());
    }
}
