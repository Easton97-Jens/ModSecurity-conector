// SPDX-License-Identifier: Apache-2.0
//! Port of `common/include/msconnector/phase.h` plus `msconnector_phase_name`,
//! which C defines in `common/src/transaction_state.c`.
//!
//! Connector-neutral transaction processing phases. The discriminants are
//! pinned to the C enum (`CONNECTION = 0` .. `LOGGING = 6`).
//!
//! Not expressible in Rust: C's `default: return "unknown"` branch for a
//! phase value outside `0..=6`. The Rust enum is closed, so [`name`] is
//! exhaustive and never returns `"unknown"`.

/// `enum msconnector_phase`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Phase {
    /// `MSCONNECTOR_PHASE_CONNECTION`
    Connection = 0,
    /// `MSCONNECTOR_PHASE_URI`
    Uri = 1,
    /// `MSCONNECTOR_PHASE_REQUEST_HEADERS`
    RequestHeaders = 2,
    /// `MSCONNECTOR_PHASE_REQUEST_BODY`
    RequestBody = 3,
    /// `MSCONNECTOR_PHASE_RESPONSE_HEADERS`
    ResponseHeaders = 4,
    /// `MSCONNECTOR_PHASE_RESPONSE_BODY`
    ResponseBody = 5,
    /// `MSCONNECTOR_PHASE_LOGGING`
    Logging = 6,
}

/// `msconnector_phase_name` (from `common/src/transaction_state.c`).
#[must_use]
pub fn name(phase: Phase) -> &'static str {
    match phase {
        Phase::Connection => "connection",
        Phase::Uri => "uri",
        Phase::RequestHeaders => "request_headers",
        Phase::RequestBody => "request_body",
        Phase::ResponseHeaders => "response_headers",
        Phase::ResponseBody => "response_body",
        Phase::Logging => "logging",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discriminants_match_c() {
        assert_eq!(Phase::Connection as i32, 0);
        assert_eq!(Phase::Uri as i32, 1);
        assert_eq!(Phase::RequestHeaders as i32, 2);
        assert_eq!(Phase::RequestBody as i32, 3);
        assert_eq!(Phase::ResponseHeaders as i32, 4);
        assert_eq!(Phase::ResponseBody as i32, 5);
        assert_eq!(Phase::Logging as i32, 6);
    }

    #[test]
    fn names_match_c() {
        assert_eq!(name(Phase::Connection), "connection");
        assert_eq!(name(Phase::Uri), "uri");
        assert_eq!(name(Phase::RequestHeaders), "request_headers");
        assert_eq!(name(Phase::RequestBody), "request_body");
        assert_eq!(name(Phase::ResponseHeaders), "response_headers");
        assert_eq!(name(Phase::ResponseBody), "response_body");
        assert_eq!(name(Phase::Logging), "logging");
    }
}
