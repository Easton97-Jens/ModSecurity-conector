// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/late_intervention.c` and
//! `common/include/msconnector/late_intervention.h`.
//!
//! Common late-intervention decision model. It models only host-observed
//! protocol and lifecycle facts; connectors keep ownership of the transport
//! calls. A stream reset is never inferred from a protocol label alone: it
//! needs a multiplexed protocol, a known stream id and host support.
//!
//! Mapping decisions:
//! - The C enums keep their discriminants (`#[repr(i32)]`). The C flags are
//!   only tested for truth, so they map to `bool`.
//! - A NULL policy or context pointer maps to `None` and selects the C
//!   defaults ([`LateInterventionPolicy::new`], [`LateInterventionContext::new`]).
//! - C stores any integer in the policy actions and sanitizes it when it
//!   resolves: [`LateInterventionAction::StreamReset`] and every value
//!   outside the enum become [`LateInterventionAction::LogOnly`].
//!   [`LateInterventionPolicy::from_raw`] applies the same sanitizing to raw C
//!   values up front; because sanitizing is idempotent, [`resolve`] then
//!   returns what C returns for the raw policy.
//! - A raw C protocol value outside the enum behaves like
//!   [`ProtocolKind::Unknown`] in every C function except the name lookup
//!   (see [`protocol_kind_name_raw`]); an adapter maps it with
//!   `ProtocolKind::from_raw(raw).unwrap_or(ProtocolKind::Unknown)`.
//!
//! Intended deviation from C: [`protocol_kind_parse`] compares the whole
//! value, so an alias followed by a NUL byte and more bytes (`"h2\0x"`) is
//! [`ProtocolKind::Unknown`]. C's `strcmp` stops at the NUL and would accept
//! it. Unknown is the fail-closed answer: it never enables a stream reset.

/// `msconnector_protocol_kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ProtocolKind {
    /// `MSCONNECTOR_PROTOCOL_UNKNOWN`
    Unknown = 0,
    /// `MSCONNECTOR_PROTOCOL_HTTP_1_1`
    Http1_1 = 1,
    /// `MSCONNECTOR_PROTOCOL_HTTP_2`
    Http2 = 2,
    /// `MSCONNECTOR_PROTOCOL_HTTP_3`
    Http3 = 3,
}

impl ProtocolKind {
    /// Maps a raw C `msconnector_protocol_kind` value to the enum; `None`
    /// for a value outside the C enum. No C counterpart.
    #[must_use]
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Unknown),
            1 => Some(Self::Http1_1),
            2 => Some(Self::Http2),
            3 => Some(Self::Http3),
            _ => None,
        }
    }
}

/// `msconnector_late_intervention_action`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum LateInterventionAction {
    /// `MSCONNECTOR_LATE_INTERVENTION_LOG_ONLY`
    LogOnly = 0,
    /// `MSCONNECTOR_LATE_INTERVENTION_DENY_IF_POSSIBLE`
    DenyIfPossible = 1,
    /// `MSCONNECTOR_LATE_INTERVENTION_ABORT_CONNECTION`
    AbortConnection = 2,
    /// `MSCONNECTOR_LATE_INTERVENTION_STREAM_RESET`
    StreamReset = 3,
}

impl LateInterventionAction {
    /// Maps a raw C `msconnector_late_intervention_action` value to the enum;
    /// `None` for a value outside the C enum. No C counterpart.
    #[must_use]
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::LogOnly),
            1 => Some(Self::DenyIfPossible),
            2 => Some(Self::AbortConnection),
            3 => Some(Self::StreamReset),
            _ => None,
        }
    }
}

/// `msconnector_late_intervention_policy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LateInterventionPolicy {
    /// Action once the response started, outside strict mode.
    pub default_action: LateInterventionAction,
    /// Action once the response started, in strict mode.
    pub strict_action: LateInterventionAction,
}

impl LateInterventionPolicy {
    /// `msconnector_late_intervention_policy_init`: default
    /// [`LateInterventionAction::LogOnly`], strict
    /// [`LateInterventionAction::AbortConnection`]. The C no-op for a NULL
    /// policy has no counterpart.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            default_action: LateInterventionAction::LogOnly,
            strict_action: LateInterventionAction::AbortConnection,
        }
    }

    /// A policy from raw C action values, each sanitized like
    /// `msconnector_late_intervention_policy_action_sanitize`:
    /// [`LateInterventionAction::StreamReset`] and values outside the C enum
    /// become [`LateInterventionAction::LogOnly`]. No C counterpart (C keeps
    /// the raw values and sanitizes in [`resolve`]); the results of
    /// [`resolve`] and [`resolve_for_context`] are the same.
    #[must_use]
    pub const fn from_raw(default_action: i32, strict_action: i32) -> Self {
        Self {
            default_action: sanitize_policy_action_raw(default_action),
            strict_action: sanitize_policy_action_raw(strict_action),
        }
    }
}

impl Default for LateInterventionPolicy {
    /// Same as [`LateInterventionPolicy::new`].
    fn default() -> Self {
        Self::new()
    }
}

/// `msconnector_late_intervention_context`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LateInterventionContext {
    /// Host-observed protocol of the request.
    pub protocol: ProtocolKind,
    /// Stream id; meaningful only with `has_stream_id`.
    pub stream_id: u64,
    /// The host knows the stream id.
    pub has_stream_id: bool,
    /// The request input ended (recorded, not used by the decision).
    pub input_ended: bool,
    /// The response output ended: nothing can be enforced any more.
    pub output_ended: bool,
    /// Response headers were committed to the client.
    pub response_headers_committed: bool,
    /// Response body bytes were sent.
    pub response_body_started: bool,
    /// The host can reset a single stream.
    pub stream_reset_supported: bool,
}

impl LateInterventionContext {
    /// `msconnector_late_intervention_context_init`: protocol
    /// [`ProtocolKind::Unknown`], stream id `0`, every flag `false`. The C
    /// no-op for a NULL context has no counterpart.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            protocol: ProtocolKind::Unknown,
            stream_id: 0,
            has_stream_id: false,
            input_ended: false,
            output_ended: false,
            response_headers_committed: false,
            response_body_started: false,
            stream_reset_supported: false,
        }
    }
}

impl Default for LateInterventionContext {
    /// Same as [`LateInterventionContext::new`].
    fn default() -> Self {
        Self::new()
    }
}

/// `msconnector_protocol_kind_name`.
#[must_use]
pub const fn protocol_kind_name(protocol: ProtocolKind) -> &'static str {
    match protocol {
        ProtocolKind::Http1_1 => "http1",
        ProtocolKind::Http2 => "h2",
        ProtocolKind::Http3 => "h3",
        ProtocolKind::Unknown => "unknown",
    }
}

/// `msconnector_protocol_kind_name` over the raw C value: a value outside
/// the C enum is `"unknown"`, as in C.
#[must_use]
pub const fn protocol_kind_name_raw(protocol: i32) -> &'static str {
    match ProtocolKind::from_raw(protocol) {
        Some(protocol) => protocol_kind_name(protocol),
        None => "unknown",
    }
}

/// `msconnector_protocol_kind_parse`: exact, case-sensitive alias lists.
///
/// - HTTP/1.1: `1.1`, `HTTP/1.1`, `HTTP 1.1`, `http1`, `h1`
/// - HTTP/2: `2`, `2.0`, `HTTP/2`, `HTTP/2.0`, `HTTP 2`, `HTTP 2.0`, `http2`,
///   `h2`
/// - HTTP/3: `3`, `3.0`, `HTTP/3`, `HTTP/3.0`, `HTTP 3`, `HTTP 3.0`, `http3`,
///   `h3`
///
/// `None`, the empty string and everything else are
/// [`ProtocolKind::Unknown`]. Intended deviation: a value with a NUL byte is
/// unknown (see the module documentation).
#[must_use]
pub fn protocol_kind_parse(value: Option<&str>) -> ProtocolKind {
    match value {
        Some("1.1" | "HTTP/1.1" | "HTTP 1.1" | "http1" | "h1") => ProtocolKind::Http1_1,
        Some("2" | "2.0" | "HTTP/2" | "HTTP/2.0" | "HTTP 2" | "HTTP 2.0" | "http2" | "h2") => {
            ProtocolKind::Http2
        }
        Some("3" | "3.0" | "HTTP/3" | "HTTP/3.0" | "HTTP 3" | "HTTP 3.0" | "http3" | "h3") => {
            ProtocolKind::Http3
        }
        _ => ProtocolKind::Unknown,
    }
}

/// `msconnector_protocol_is_multiplexed`: HTTP/2 and HTTP/3.
#[must_use]
pub const fn protocol_is_multiplexed(protocol: ProtocolKind) -> bool {
    matches!(protocol, ProtocolKind::Http2 | ProtocolKind::Http3)
}

/// `msconnector_late_intervention_policy_action_sanitize` (static in C):
/// a policy may not ask for a stream reset directly, because a reset is safe
/// only after [`resolve_for_context`] has checked the transport, the stream
/// identity and the host capability.
const fn sanitize_policy_action(action: LateInterventionAction) -> LateInterventionAction {
    match action {
        LateInterventionAction::LogOnly
        | LateInterventionAction::DenyIfPossible
        | LateInterventionAction::AbortConnection => action,
        LateInterventionAction::StreamReset => LateInterventionAction::LogOnly,
    }
}

/// `msconnector_late_intervention_policy_action_sanitize` over the raw C
/// value: a value outside the C enum is [`LateInterventionAction::LogOnly`],
/// as in C.
const fn sanitize_policy_action_raw(action: i32) -> LateInterventionAction {
    match LateInterventionAction::from_raw(action) {
        Some(action) => sanitize_policy_action(action),
        None => LateInterventionAction::LogOnly,
    }
}

/// `msconnector_late_intervention_action_name`.
#[must_use]
pub const fn action_name(action: LateInterventionAction) -> &'static str {
    match action {
        LateInterventionAction::LogOnly => "log_only",
        LateInterventionAction::DenyIfPossible => "deny_if_possible",
        LateInterventionAction::AbortConnection => "abort_connection",
        LateInterventionAction::StreamReset => "stream_reset",
    }
}

/// `msconnector_late_intervention_action_name` over the raw C value: a
/// value outside the C enum is `"unknown"`, as in C.
#[must_use]
pub const fn action_name_raw(action: i32) -> &'static str {
    match LateInterventionAction::from_raw(action) {
        Some(action) => action_name(action),
        None => "unknown",
    }
}

/// `msconnector_late_intervention_resolve`: before the response started
/// (neither headers committed nor body started) the answer is
/// [`LateInterventionAction::DenyIfPossible`]; afterwards it is the
/// sanitized strict action in strict mode and the sanitized default action
/// otherwise. `None` uses [`LateInterventionPolicy::new`].
#[must_use]
pub fn resolve(
    policy: Option<&LateInterventionPolicy>,
    response_headers_committed: bool,
    response_body_started: bool,
    strict_mode: bool,
) -> LateInterventionAction {
    let policy = policy.copied().unwrap_or_default();
    if response_headers_committed || response_body_started {
        if strict_mode {
            return sanitize_policy_action(policy.strict_action);
        }
        return sanitize_policy_action(policy.default_action);
    }
    LateInterventionAction::DenyIfPossible
}

/// `msconnector_late_intervention_resolve_for_context`: an ended output is
/// [`LateInterventionAction::LogOnly`]; otherwise [`resolve`] decides from
/// the context's response flags. Its
/// [`LateInterventionAction::AbortConnection`] becomes
/// [`LateInterventionAction::StreamReset`] only for HTTP/2 or HTTP/3 with a
/// known stream id and host reset support, and never for HTTP/2 stream `0`
/// (connection control, which cannot carry `RST_STREAM`); HTTP/3 stream `0`
/// is a valid request stream. `None` uses [`LateInterventionContext::new`].
#[must_use]
pub fn resolve_for_context(
    policy: Option<&LateInterventionPolicy>,
    context: Option<&LateInterventionContext>,
    strict_mode: bool,
) -> LateInterventionAction {
    let context = context.copied().unwrap_or_default();
    if context.output_ended {
        return LateInterventionAction::LogOnly;
    }
    let action = resolve(
        policy,
        context.response_headers_committed,
        context.response_body_started,
        strict_mode,
    );
    if !matches!(action, LateInterventionAction::AbortConnection)
        || !protocol_is_multiplexed(context.protocol)
        || !context.has_stream_id
        || !context.stream_reset_supported
        || (matches!(context.protocol, ProtocolKind::Http2) && context.stream_id == 0)
    {
        return action;
    }
    LateInterventionAction::StreamReset
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_ACTIONS: [LateInterventionAction; 4] = [
        LateInterventionAction::LogOnly,
        LateInterventionAction::DenyIfPossible,
        LateInterventionAction::AbortConnection,
        LateInterventionAction::StreamReset,
    ];

    const ALL_PROTOCOLS: [ProtocolKind; 4] = [
        ProtocolKind::Unknown,
        ProtocolKind::Http1_1,
        ProtocolKind::Http2,
        ProtocolKind::Http3,
    ];

    fn context(protocol: ProtocolKind, stream_id: u64) -> LateInterventionContext {
        LateInterventionContext {
            protocol,
            stream_id,
            has_stream_id: true,
            response_headers_committed: true,
            stream_reset_supported: true,
            ..LateInterventionContext::new()
        }
    }

    #[test]
    fn discriminants_match_c() {
        assert_eq!(ProtocolKind::Unknown as i32, 0);
        assert_eq!(ProtocolKind::Http1_1 as i32, 1);
        assert_eq!(ProtocolKind::Http2 as i32, 2);
        assert_eq!(ProtocolKind::Http3 as i32, 3);
        assert_eq!(LateInterventionAction::LogOnly as i32, 0);
        assert_eq!(LateInterventionAction::DenyIfPossible as i32, 1);
        assert_eq!(LateInterventionAction::AbortConnection as i32, 2);
        assert_eq!(LateInterventionAction::StreamReset as i32, 3);
        for raw in 0..4 {
            assert_eq!(ProtocolKind::from_raw(raw).map(|p| p as i32), Some(raw));
            assert_eq!(
                LateInterventionAction::from_raw(raw).map(|a| a as i32),
                Some(raw)
            );
        }
        assert_eq!(ProtocolKind::from_raw(4), None);
        assert_eq!(LateInterventionAction::from_raw(-1), None);
    }

    #[test]
    fn names_match_c() {
        assert_eq!(protocol_kind_name(ProtocolKind::Unknown), "unknown");
        assert_eq!(protocol_kind_name(ProtocolKind::Http1_1), "http1");
        assert_eq!(protocol_kind_name(ProtocolKind::Http2), "h2");
        assert_eq!(protocol_kind_name(ProtocolKind::Http3), "h3");
        assert_eq!(protocol_kind_name_raw(2), "h2");
        assert_eq!(protocol_kind_name_raw(4), "unknown");
        assert_eq!(protocol_kind_name_raw(-1), "unknown");
        assert_eq!(action_name(LateInterventionAction::LogOnly), "log_only");
        assert_eq!(
            action_name(LateInterventionAction::DenyIfPossible),
            "deny_if_possible"
        );
        assert_eq!(
            action_name(LateInterventionAction::AbortConnection),
            "abort_connection"
        );
        assert_eq!(
            action_name(LateInterventionAction::StreamReset),
            "stream_reset"
        );
        assert_eq!(action_name_raw(3), "stream_reset");
        assert_eq!(action_name_raw(4), "unknown");
        assert_eq!(action_name_raw(i32::MIN), "unknown");
    }

    #[test]
    fn parse_uses_exact_alias_lists() {
        for alias in ["1.1", "HTTP/1.1", "HTTP 1.1", "http1", "h1"] {
            assert_eq!(protocol_kind_parse(Some(alias)), ProtocolKind::Http1_1);
        }
        for alias in [
            "2", "2.0", "HTTP/2", "HTTP/2.0", "HTTP 2", "HTTP 2.0", "http2", "h2",
        ] {
            assert_eq!(protocol_kind_parse(Some(alias)), ProtocolKind::Http2);
        }
        for alias in [
            "3", "3.0", "HTTP/3", "HTTP/3.0", "HTTP 3", "HTTP 3.0", "http3", "h3",
        ] {
            assert_eq!(protocol_kind_parse(Some(alias)), ProtocolKind::Http3);
        }
        // Near misses: case, whitespace, prefixes, other spellings.
        for miss in [
            "",
            "1",
            "1.0",
            "HTTP/1.0",
            "http/1.1",
            "Http/1.1",
            "H2",
            "h2 ",
            " h2",
            "h2c",
            "HTTP/2 ",
            "http/2",
            "HTTP2",
            "HTTP/3.00",
            "h4",
            "unknown",
            "HTTP 1.1\t",
        ] {
            assert_eq!(
                protocol_kind_parse(Some(miss)),
                ProtocolKind::Unknown,
                "{miss:?}"
            );
        }
        assert_eq!(protocol_kind_parse(None), ProtocolKind::Unknown);
    }

    #[test]
    fn parse_rejects_alias_with_nul() {
        // Intended deviation: C's strcmp stops at the NUL and returns h2.
        assert_eq!(protocol_kind_parse(Some("h2\0x")), ProtocolKind::Unknown);
        assert_eq!(protocol_kind_parse(Some("h2\0")), ProtocolKind::Unknown);
        assert_eq!(protocol_kind_parse(Some("\0")), ProtocolKind::Unknown);
    }

    #[test]
    fn multiplexed_is_h2_and_h3() {
        assert!(!protocol_is_multiplexed(ProtocolKind::Unknown));
        assert!(!protocol_is_multiplexed(ProtocolKind::Http1_1));
        assert!(protocol_is_multiplexed(ProtocolKind::Http2));
        assert!(protocol_is_multiplexed(ProtocolKind::Http3));
    }

    #[test]
    fn defaults_match_c_init() {
        let policy = LateInterventionPolicy::new();
        assert_eq!(policy.default_action, LateInterventionAction::LogOnly);
        assert_eq!(
            policy.strict_action,
            LateInterventionAction::AbortConnection
        );
        assert_eq!(LateInterventionPolicy::default(), policy);
        let context = LateInterventionContext::new();
        assert_eq!(context.protocol, ProtocolKind::Unknown);
        assert_eq!(context.stream_id, 0);
        assert!(!context.has_stream_id);
        assert!(!context.input_ended);
        assert!(!context.output_ended);
        assert!(!context.response_headers_committed);
        assert!(!context.response_body_started);
        assert!(!context.stream_reset_supported);
        assert_eq!(LateInterventionContext::default(), context);
    }

    #[test]
    fn resolve_matches_c() {
        // Before the response started: always deny if possible.
        for strict in [false, true] {
            assert_eq!(
                resolve(None, false, false, strict),
                LateInterventionAction::DenyIfPossible
            );
        }
        // Defaults after the response started.
        for (headers, body) in [(true, false), (false, true), (true, true)] {
            assert_eq!(
                resolve(None, headers, body, false),
                LateInterventionAction::LogOnly
            );
            assert_eq!(
                resolve(None, headers, body, true),
                LateInterventionAction::AbortConnection
            );
        }
        // Policy actions are sanitized: a direct stream reset is log-only.
        for action in ALL_ACTIONS {
            let policy = LateInterventionPolicy {
                default_action: action,
                strict_action: action,
            };
            let expected = if action == LateInterventionAction::StreamReset {
                LateInterventionAction::LogOnly
            } else {
                action
            };
            assert_eq!(resolve(Some(&policy), true, false, false), expected);
            assert_eq!(resolve(Some(&policy), false, true, true), expected);
            assert_eq!(
                resolve(Some(&policy), false, false, true),
                LateInterventionAction::DenyIfPossible
            );
        }
    }

    #[test]
    fn raw_policy_values_are_sanitized_like_c() {
        assert_eq!(
            LateInterventionPolicy::from_raw(0, 2),
            LateInterventionPolicy::new()
        );
        assert_eq!(
            LateInterventionPolicy::from_raw(1, 2).default_action,
            LateInterventionAction::DenyIfPossible
        );
        for raw in [3, 4, -1, 100, i32::MIN, i32::MAX] {
            let policy = LateInterventionPolicy::from_raw(raw, raw);
            assert_eq!(policy.default_action, LateInterventionAction::LogOnly);
            assert_eq!(policy.strict_action, LateInterventionAction::LogOnly);
            assert_eq!(
                resolve(Some(&policy), true, true, true),
                LateInterventionAction::LogOnly
            );
        }
    }

    #[test]
    fn output_ended_is_log_only() {
        let mut ctx = context(ProtocolKind::Http2, 1);
        ctx.output_ended = true;
        assert_eq!(
            resolve_for_context(None, Some(&ctx), true),
            LateInterventionAction::LogOnly
        );
        ctx.response_headers_committed = false;
        assert_eq!(
            resolve_for_context(None, Some(&ctx), false),
            LateInterventionAction::LogOnly
        );
    }

    #[test]
    fn abort_upgrades_to_stream_reset_only_when_safe() {
        let strict = Some(&LateInterventionPolicy::new());
        for protocol in ALL_PROTOCOLS {
            let expected = if protocol_is_multiplexed(protocol) {
                LateInterventionAction::StreamReset
            } else {
                LateInterventionAction::AbortConnection
            };
            assert_eq!(
                resolve_for_context(strict, Some(&context(protocol, 1)), true),
                expected
            );
        }
        // HTTP/2 stream 0 is connection control; HTTP/3 stream 0 is valid.
        assert_eq!(
            resolve_for_context(strict, Some(&context(ProtocolKind::Http2, 0)), true),
            LateInterventionAction::AbortConnection
        );
        assert_eq!(
            resolve_for_context(strict, Some(&context(ProtocolKind::Http3, 0)), true),
            LateInterventionAction::StreamReset
        );
        assert_eq!(
            resolve_for_context(strict, Some(&context(ProtocolKind::Http2, u64::MAX)), true),
            LateInterventionAction::StreamReset
        );
        // Missing stream id or missing host support: no reset.
        let mut no_id = context(ProtocolKind::Http2, 1);
        no_id.has_stream_id = false;
        assert_eq!(
            resolve_for_context(strict, Some(&no_id), true),
            LateInterventionAction::AbortConnection
        );
        let mut no_support = context(ProtocolKind::Http3, 1);
        no_support.stream_reset_supported = false;
        assert_eq!(
            resolve_for_context(strict, Some(&no_support), true),
            LateInterventionAction::AbortConnection
        );
        // Only an abort is upgraded.
        let deny = LateInterventionPolicy {
            default_action: LateInterventionAction::DenyIfPossible,
            strict_action: LateInterventionAction::DenyIfPossible,
        };
        assert_eq!(
            resolve_for_context(Some(&deny), Some(&context(ProtocolKind::Http2, 1)), true),
            LateInterventionAction::DenyIfPossible
        );
        // Before the response started there is nothing to upgrade.
        let mut early = context(ProtocolKind::Http2, 1);
        early.response_headers_committed = false;
        assert_eq!(
            resolve_for_context(strict, Some(&early), true),
            LateInterventionAction::DenyIfPossible
        );
    }

    #[test]
    fn null_policy_and_context_use_defaults() {
        assert_eq!(
            resolve_for_context(None, None, false),
            LateInterventionAction::DenyIfPossible
        );
        assert_eq!(
            resolve_for_context(None, None, true),
            LateInterventionAction::DenyIfPossible
        );
        assert_eq!(
            resolve_for_context(None, Some(&context(ProtocolKind::Http3, 9)), false),
            LateInterventionAction::LogOnly
        );
        assert_eq!(
            resolve_for_context(None, Some(&context(ProtocolKind::Http3, 9)), true),
            LateInterventionAction::StreamReset
        );
    }
}
