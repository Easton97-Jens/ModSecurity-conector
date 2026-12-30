// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/event.c` and `common/include/msconnector/event.h`.
//!
//! The connector-neutral event model for metadata-only log records, the
//! default message/level tables, the URI query redaction and the byte-exact
//! JSON writer. String fields are borrowed; the event never holds request or
//! response bodies.
//!
//! Mapping decisions:
//! - `msconnector_event_init` and `msconnector_event_set_*` are constructors
//!   ([`Event::new`], [`Event::phase4_hard_abort_after_200`]).
//! - All `int` flags stay `i32`: the integrity hash (`integrity_event`) hashes
//!   their exact value, so `2` and `1` must stay distinguishable.
//! - `msconnector_event_integrity.sequence` is a C `unsigned long`, 64 bits on
//!   the supported LP64 targets, hence `u64`.
//! - The writer reports through [`WriteOutcome`] (C return value plus the
//!   `truncated` out-flag) and writes exactly the C bytes into `dst`.
//!
//! The writer validates every field before writing (as C does), so most C
//! truncation paths after that validation cannot be reached: the escaped
//! fields always fit their buffers, and the provenance and optional-field
//! buffers (3072, 512 and 64 bytes) hold the largest validated content (see
//! the `provenance_fits_its_c_buffer` test). Only the URI can still truncate
//! after validation; the port models the URI buffers exactly and builds the
//! rest without the unreachable size checks.
//!
//! Intended deviation from C (crate NUL policy): C stops every string at its
//! first NUL byte. Here a NUL byte in any string field makes the event
//! unserializable ([`write_json_ex`] fails with `truncated`), a URI with a
//! NUL counts as redacted and is not copied ([`uri_redact_query_ex`]), and
//! [`transport_provenance_is_valid`] rejects a NUL. A message id with a NUL
//! is unknown to [`default_message`] and [`default_level`].

use crate::cbuf;
use crate::http_status;
use crate::json_escape;
use crate::limits;
use crate::phase::{self, Phase};
use crate::status::Status;

/// `MSCONN_EVENT_REQUEST_BLOCKED`.
pub const REQUEST_BLOCKED: &str = "MSCONN_EVENT_REQUEST_BLOCKED";
/// `MSCONN_EVENT_RESPONSE_BLOCKED`.
pub const RESPONSE_BLOCKED: &str = "MSCONN_EVENT_RESPONSE_BLOCKED";
/// `MSCONN_EVENT_BODY_LIMIT`.
pub const BODY_LIMIT: &str = "MSCONN_EVENT_BODY_LIMIT";
/// `MSCONN_EVENT_PHASE4_LATE_INTERVENTION`.
pub const PHASE4_LATE_INTERVENTION: &str = "MSCONN_EVENT_PHASE4_LATE_INTERVENTION";
/// `MSCONN_EVENT_PHASE4_HARD_ABORT_AFTER_200`.
pub const PHASE4_HARD_ABORT_AFTER_200: &str = "MSCONN_EVENT_PHASE4_HARD_ABORT_AFTER_200";
/// `MSCONN_EVENT_UNSUPPORTED_CAPABILITY`.
pub const UNSUPPORTED_CAPABILITY: &str = "MSCONN_EVENT_UNSUPPORTED_CAPABILITY";
/// `MSCONN_EVENT_INTERNAL_ERROR`.
pub const INTERNAL_ERROR: &str = "MSCONN_EVENT_INTERNAL_ERROR";
/// `MSCONN_EVENT_CONFIG_ERROR`.
pub const CONFIG_ERROR: &str = "MSCONN_EVENT_CONFIG_ERROR";
/// `MSCONN_EVENT_RULE_PARSE_ERROR`.
pub const RULE_PARSE_ERROR: &str = "MSCONN_EVENT_RULE_PARSE_ERROR";
/// `MSCONN_EVENT_ENGINE_TIMEOUT`.
pub const ENGINE_TIMEOUT: &str = "MSCONN_EVENT_ENGINE_TIMEOUT";
/// `MSCONN_EVENT_ENGINE_UNAVAILABLE`.
pub const ENGINE_UNAVAILABLE: &str = "MSCONN_EVENT_ENGINE_UNAVAILABLE";
/// `MSCONN_EVENT_INVALID_ENGINE_RESPONSE`.
pub const INVALID_ENGINE_RESPONSE: &str = "MSCONN_EVENT_INVALID_ENGINE_RESPONSE";
/// `MSCONN_EVENT_CONNECTOR_ERROR`.
pub const CONNECTOR_ERROR: &str = "MSCONN_EVENT_CONNECTOR_ERROR";
/// `MSCONN_EVENT_PROTOCOL_ERROR`.
pub const PROTOCOL_ERROR: &str = "MSCONN_EVENT_PROTOCOL_ERROR";
/// `MSCONN_EVENT_CLIENT_CANCEL`.
pub const CLIENT_CANCEL: &str = "MSCONN_EVENT_CLIENT_CANCEL";
/// `MSCONN_EVENT_UPSTREAM_DISCONNECT`.
pub const UPSTREAM_DISCONNECT: &str = "MSCONN_EVENT_UPSTREAM_DISCONNECT";
/// `MSCONNECTOR_EVENT_URI_REDACTION`: replaces a non-empty query.
pub const URI_REDACTION: &str = "<redacted>";
/// `MSCONNECTOR_EVENT_URI_SAFE_BUFFER_SIZE`: raw-text limit (with NUL) of
/// the URI representation shared by JSONL and the integrity chain.
pub const URI_SAFE_BUFFER_SIZE: usize = 256;

/// `EVENT_TEXT_SIZE`.
const TEXT_SIZE: usize = URI_SAFE_BUFFER_SIZE;
/// `EVENT_TEXT_INPUT_SIZE`: at most this many source bytes are read.
const TEXT_INPUT_SIZE: usize = limits::MAX_JSON_FIELD_LENGTH;
/// `EVENT_TRANSPORT_PROVENANCE_FIELD_SIZE`.
const TRANSPORT_PROVENANCE_FIELD_SIZE: usize = 64;
/// `EVENT_TRANSPORT_PROVENANCE_MAX_LENGTH`.
const TRANSPORT_PROVENANCE_MAX_LENGTH: usize = TRANSPORT_PROVENANCE_FIELD_SIZE - 1;
/// Longest transport case id (`is_bounded_transport_case_id`).
const TRANSPORT_CASE_ID_MAX_LENGTH: usize = 128;
/// C size of the provenance buffer (`provenance_json`).
const PROVENANCE_BUFFER_SIZE: usize = TEXT_SIZE * 12;

/// `msconnector_event_meta`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Meta<'a> {
    /// `timestamp`.
    pub timestamp: Option<&'a str>,
    /// `level` (`"info"` after [`Event::new`]).
    pub level: Option<&'a str>,
    /// `message_id`, one of the `MSCONN_EVENT_*` ids.
    pub message_id: Option<&'a str>,
    /// `message`.
    pub message: Option<&'a str>,
    /// `event`: the event name.
    pub event: Option<&'a str>,
    /// `connector`.
    pub connector: Option<&'a str>,
    /// `integration_mode`.
    pub integration_mode: Option<&'a str>,
    /// `run_id`: bounded run identity from the canonical harness.
    pub run_id: Option<&'a str>,
    /// `transport_case_id`: bounded client-to-host correlation token.
    pub transport_case_id: Option<&'a str>,
    /// `transaction_id`.
    pub transaction_id: Option<&'a str>,
}

/// `msconnector_event_decision`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decision<'a> {
    /// `phase`.
    pub phase: Phase,
    /// `status`.
    pub status: Status,
    /// `action`.
    pub action: Option<&'a str>,
    /// `requested_action`.
    pub requested_action: Option<&'a str>,
    /// `actual_action`: what the host was observed to do.
    pub actual_action: Option<&'a str>,
    /// `rule_id`.
    pub rule_id: Option<&'a str>,
    /// `reason`.
    pub reason: Option<&'a str>,
}

impl Default for Decision<'_> {
    fn default() -> Self {
        Self {
            phase: Phase::Connection,
            status: Status::Ok,
            action: None,
            requested_action: None,
            actual_action: None,
            rule_id: None,
            reason: None,
        }
    }
}

/// `msconnector_event_http`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Http<'a> {
    /// `http_status`.
    pub http_status: i32,
    /// `original_http_status`.
    pub original_http_status: i32,
    /// `visible_http_status`.
    pub visible_http_status: i32,
    /// `transport_result`.
    pub transport_result: Option<&'a str>,
    /// `http_reason_phrase`.
    pub http_reason_phrase: Option<&'a str>,
    /// `http_default_message`.
    pub http_default_message: Option<&'a str>,
}

/// `msconnector_event_protocol`: downstream/upstream protocol provenance.
///
/// `connection_id` is an opaque non-reversible token; a raw QUIC connection
/// id must never be stored here.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Protocol<'a> {
    /// `requested_protocol` as the exact observed bytes, without a C terminator.
    pub requested_protocol: Option<&'a [u8]>,
    /// `downstream_protocol`.
    pub downstream_protocol: Option<&'a str>,
    /// `upstream_protocol`.
    pub upstream_protocol: Option<&'a str>,
    /// `negotiated_protocol`.
    pub negotiated_protocol: Option<&'a str>,
    /// `transport`.
    pub transport: Option<&'a str>,
    /// `alpn`.
    pub alpn: Option<&'a str>,
    /// `stream_id`.
    pub stream_id: Option<&'a str>,
    /// `connection_id`.
    pub connection_id: Option<&'a str>,
    /// `quic_version`.
    pub quic_version: Option<&'a str>,
    /// `stream_reset_code`.
    pub stream_reset_code: Option<&'a str>,
    /// `reset_by`.
    pub reset_by: Option<&'a str>,
    /// `reset_code`.
    pub reset_code: Option<&'a str>,
    /// `connection_reused`.
    pub connection_reused: i32,
    /// `quic_connection_id_present`.
    pub quic_connection_id_present: i32,
    /// `fallback_used`.
    pub fallback_used: i32,
    /// `stream_reset`.
    pub stream_reset: i32,
}

/// `msconnector_event_request`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Request<'a> {
    /// `method`.
    pub method: Option<&'a str>,
    /// `uri`: serialized with its query redacted.
    pub uri: Option<&'a [u8]>,
    /// `client_ip`.
    pub client_ip: Option<&'a str>,
}

/// `msconnector_event_flags`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Flags<'a> {
    /// `late_intervention`.
    pub late_intervention: i32,
    /// `late_intervention_mode` (`off`, `safe` or `strict`).
    pub late_intervention_mode: Option<&'a str>,
    /// `response_started`.
    pub response_started: i32,
    /// `response_committed`.
    pub response_committed: i32,
    /// `headers_sent`.
    pub headers_sent: i32,
    /// `body_started`.
    pub body_started: i32,
    /// `body_truncated`.
    pub body_truncated: i32,
    /// `connection_aborted`.
    pub connection_aborted: i32,
    /// `client_disconnected`.
    pub client_disconnected: i32,
    /// `upstream_disconnected`.
    pub upstream_disconnected: i32,
    /// `cancelled`.
    pub cancelled: i32,
    /// `eos_seen`.
    pub eos_seen: i32,
    /// `timeout_stage`.
    pub timeout_stage: Option<&'a str>,
    /// `write_result`.
    pub write_result: Option<&'a str>,
    /// `cleanup_reason`.
    pub cleanup_reason: Option<&'a str>,
    /// `redacted`.
    pub redacted: i32,
    /// `truncated`: already-authenticated source truncation.
    pub truncated: i32,
}

/// `msconnector_event_body`: payload-free body observations.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Body<'a> {
    /// `content_type`: a header value, never body-derived.
    pub content_type: Option<&'a str>,
    /// `limit_outcome` (`at_limit`, `over_limit`, `process_partial`, `reject`).
    pub limit_outcome: Option<&'a str>,
    /// `bytes_seen`.
    pub bytes_seen: u64,
    /// `bytes_inspected`.
    pub bytes_inspected: u64,
}

/// `msconnector_event_integrity`: process-local, non-cryptographic
/// correlation values (not tamper evidence).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Integrity {
    /// `sequence` (C `unsigned long`).
    pub sequence: u64,
    /// `previous_hash`.
    pub previous_hash: u64,
    /// `event_hash`.
    pub event_hash: u64,
}

/// `msconnector_event`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event<'a> {
    /// `meta`.
    pub meta: Meta<'a>,
    /// `decision`.
    pub decision: Decision<'a>,
    /// `http`.
    pub http: Http<'a>,
    /// `protocol`.
    pub protocol: Protocol<'a>,
    /// `request`.
    pub request: Request<'a>,
    /// `flags`.
    pub flags: Flags<'a>,
    /// `body`.
    pub body: Body<'a>,
    /// `integrity`.
    pub integrity: Integrity,
}

impl Default for Event<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> Event<'a> {
    /// `msconnector_event_init`: level `"info"`, phase connection, status
    /// ok; everything else absent or zero.
    #[must_use]
    pub fn new() -> Self {
        Self {
            meta: Meta {
                level: Some("info"),
                ..Meta::default()
            },
            decision: Decision::default(),
            http: Http::default(),
            protocol: Protocol::default(),
            request: Request::default(),
            flags: Flags::default(),
            body: Body::default(),
            integrity: Integrity::default(),
        }
    }

    /// `msconnector_event_set_phase4_hard_abort_after_200`: a response-body
    /// deny that arrived after HTTP 200 was committed and was enforced by
    /// aborting the connection.
    #[must_use]
    pub fn phase4_hard_abort_after_200(
        connector: Option<&'a str>,
        transaction_id: Option<&'a str>,
        rule_id: Option<&'a str>,
        reason: Option<&'a str>,
    ) -> Self {
        let mut event = Self::new();
        event.meta.level = Some(default_level(Some(PHASE4_HARD_ABORT_AFTER_200)));
        event.meta.message_id = Some(PHASE4_HARD_ABORT_AFTER_200);
        event.meta.message = Some(default_message(Some(PHASE4_HARD_ABORT_AFTER_200)));
        event.meta.event = Some("phase4_hard_abort_after_200");
        event.meta.connector = connector;
        event.meta.transaction_id = transaction_id;
        event.decision.phase = Phase::ResponseBody;
        event.decision.status = Status::Blocked;
        event.decision.action = Some("abort_connection");
        event.decision.requested_action = Some("deny");
        event.decision.actual_action = Some("abort_connection");
        event.http.http_status = 403;
        event.http.original_http_status = 200;
        event.http.visible_http_status = 200;
        event.http.transport_result = Some("connection_aborted");
        event.http.http_reason_phrase = Some(http_status::reason_phrase(403));
        event.http.http_default_message = Some(http_status::default_message(403));
        event.decision.rule_id = rule_id;
        event.decision.reason = reason;
        event.flags.late_intervention = 1;
        event.flags.late_intervention_mode = Some("strict");
        event.flags.response_started = 1;
        event.flags.response_committed = 1;
        event.flags.headers_sent = 1;
        event.flags.body_started = 1;
        event.flags.connection_aborted = 1;
        event
    }

    /// Text fields for the crate NUL check; raw URI and requested protocol are checked separately.
    fn strings(&self) -> [Option<&'a str>; 37] {
        let (m, d, h, p, r, f, b) = (
            &self.meta,
            &self.decision,
            &self.http,
            &self.protocol,
            &self.request,
            &self.flags,
            &self.body,
        );
        [
            m.timestamp,
            m.level,
            m.message_id,
            m.message,
            m.event,
            m.connector,
            m.integration_mode,
            m.run_id,
            m.transport_case_id,
            m.transaction_id,
            d.action,
            d.requested_action,
            d.actual_action,
            d.rule_id,
            d.reason,
            h.transport_result,
            h.http_reason_phrase,
            h.http_default_message,
            p.downstream_protocol,
            p.upstream_protocol,
            p.negotiated_protocol,
            p.transport,
            p.alpn,
            p.stream_id,
            p.connection_id,
            p.quic_version,
            p.stream_reset_code,
            p.reset_by,
            p.reset_code,
            r.method,
            r.client_ip,
            f.late_intervention_mode,
            f.timeout_stage,
            f.write_result,
            f.cleanup_reason,
            b.content_type,
            b.limit_outcome,
        ]
    }
}

/// `msconnector_event_status_name`: the decision status name; a missing
/// event reports `"error"`.
#[must_use]
pub fn status_name(event: Option<&Event<'_>>) -> &'static str {
    event
        .map_or(Status::Error, |event| event.decision.status)
        .name()
}

/// `msconnector_event_default_message`: the fixed message of a known
/// message id, otherwise `""`.
#[must_use]
pub fn default_message(message_id: Option<&str>) -> &'static str {
    match message_id {
        Some(REQUEST_BLOCKED) => "Request blocked by ModSecurity rule.",
        Some(RESPONSE_BLOCKED) => "Response blocked by ModSecurity rule.",
        Some(BODY_LIMIT) => "Body inspection limit exceeded.",
        Some(PHASE4_LATE_INTERVENTION) => {
            "Phase 4 intervention occurred after response output started."
        }
        Some(PHASE4_HARD_ABORT_AFTER_200) => {
            "Response already started with HTTP 200; Phase 4 requested a block; connection was aborted."
        }
        Some(UNSUPPORTED_CAPABILITY) => "Requested capability is not implemented.",
        Some(INTERNAL_ERROR) => "Internal connector error.",
        Some(CONFIG_ERROR) => "Connector configuration error.",
        Some(RULE_PARSE_ERROR) => "ModSecurity rule parsing failed.",
        Some(ENGINE_TIMEOUT) => "ModSecurity engine processing timed out.",
        Some(ENGINE_UNAVAILABLE) => "ModSecurity engine is unavailable.",
        Some(INVALID_ENGINE_RESPONSE) => "ModSecurity produced an invalid decision.",
        Some(CONNECTOR_ERROR) => "Connector processing failed.",
        Some(PROTOCOL_ERROR) => "Connector protocol processing failed.",
        Some(CLIENT_CANCEL) => "Client cancelled the transaction.",
        Some(UPSTREAM_DISCONNECT) => "Upstream disconnected during the transaction.",
        _ => "",
    }
}

/// `msconnector_event_default_level`: `"error"` for technical failures and
/// the hard abort, `"warn"` for blocks, limits and cancellations, otherwise
/// (and for a missing id) `"info"`.
#[must_use]
pub fn default_level(message_id: Option<&str>) -> &'static str {
    match message_id {
        Some(
            PHASE4_HARD_ABORT_AFTER_200
            | INTERNAL_ERROR
            | CONFIG_ERROR
            | RULE_PARSE_ERROR
            | ENGINE_TIMEOUT
            | ENGINE_UNAVAILABLE
            | INVALID_ENGINE_RESPONSE
            | CONNECTOR_ERROR
            | PROTOCOL_ERROR,
        ) => "error",
        Some(
            REQUEST_BLOCKED
            | RESPONSE_BLOCKED
            | BODY_LIMIT
            | PHASE4_LATE_INTERVENTION
            | UNSUPPORTED_CAPABILITY
            | CLIENT_CANCEL
            | UPSTREAM_DISCONNECT,
        ) => "warn",
        _ => "info",
    }
}

/// `is_bounded_transport_token`: empty or missing per `allow_empty`,
/// otherwise at most `maximum_length` bytes of `[A-Za-z0-9:._-]`.
fn is_bounded_transport_token(
    value: Option<&[u8]>,
    allow_empty: bool,
    maximum_length: usize,
) -> bool {
    match value {
        None | Some([]) => allow_empty,
        Some(bytes) => {
            bytes.len() <= maximum_length
                && bytes
                    .iter()
                    .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b':' | b'.' | b'_' | b'-'))
        }
    }
}

/// `is_bounded_transport_case_id` (also used by the integrity hash).
pub(crate) fn is_bounded_transport_case_id(value: Option<&[u8]>) -> bool {
    is_bounded_transport_token(value, false, TRANSPORT_CASE_ID_MAX_LENGTH)
}

/// `is_bounded_transport_value`.
fn is_bounded_transport_value(value: Option<&[u8]>) -> bool {
    is_bounded_transport_token(value, true, TRANSPORT_PROVENANCE_MAX_LENGTH)
}

/// `is_nonreversible_quic_connection_id` (also used by the integrity hash):
/// `sha256:` followed by 16 to 64 lowercase hex digits.
pub(crate) fn is_nonreversible_quic_connection_id(value: Option<&[u8]>) -> bool {
    let Some(digest) = value.and_then(|v| v.strip_prefix(b"sha256:")) else {
        return false;
    };
    (16..=64).contains(&digest.len())
        && digest
            .iter()
            .all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

/// `msconnector_event_transport_provenance_is_valid`: every bounded
/// transport provenance value is a token that serializes losslessly.
#[must_use]
pub fn transport_provenance_is_valid(event: Option<&Event<'_>>) -> bool {
    event.is_some_and(|event| {
        [
            event.protocol.stream_reset_code,
            event.protocol.reset_by,
            event.protocol.reset_code,
            event.flags.timeout_stage,
            event.flags.write_result,
            event.flags.cleanup_reason,
        ]
        .into_iter()
        .all(|value| is_bounded_transport_value(value.map(str::as_bytes)))
    })
}

/// `event_uri_query_is_redacted`: whether the first `?` within the bounded
/// input starts a non-empty query (a `?` at the input bound counts, as more
/// may follow). Returns `(redacted, input_size, query_offset)`.
fn uri_query(uri: &[u8]) -> (bool, usize, usize) {
    let size = uri.len().min(TEXT_INPUT_SIZE);
    for (index, &byte) in uri.iter().take(size).enumerate() {
        if byte == b'?' && (index + 1 < size || size == TEXT_INPUT_SIZE) {
            return (true, size, index);
        }
    }
    (false, size, 0)
}

/// `msconnector_event_uri_query_redacted`: whether serialization must
/// replace a non-empty query. A URI with a NUL byte always counts as
/// redacted (crate NUL policy).
#[must_use]
pub fn uri_query_redacted(uri: Option<&str>) -> bool {
    uri.is_some_and(|uri| uri.as_bytes().contains(&0) || uri_query(uri.as_bytes()).0)
}

/// Outcome of [`uri_redact_query_ex`]: the C return value and the
/// `truncated` out-flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UriRedaction {
    /// C return value: the query was replaced by [`URI_REDACTION`].
    pub redacted: bool,
    /// C `truncated`: the complete safe representation did not fit.
    pub truncated: bool,
}

/// `msconnector_event_uri_redact_query_ex`: copy the URI's safe
/// representation (path plus `?` and [`URI_REDACTION`] when the query is
/// non-empty) into `dst` as a C string, without decoding or re-encoding.
///
/// `dst[0]` is set to NUL first. A missing URI writes nothing and reports
/// neither redaction nor truncation. A URI with a NUL byte is not copied at
/// all and reports both (crate NUL policy; C would copy up to the NUL).
pub fn uri_redact_query_ex(uri: Option<&str>, dst: &mut [u8]) -> UriRedaction {
    uri_redact_query_bytes(uri.map(str::as_bytes), dst)
}

/// Byte-preserving query redaction with the same bounds and NUL policy as
/// [`uri_redact_query_ex`]. Invalid UTF-8 is escaped only by the JSON writer,
/// after redaction, rather than altering the native request target.
pub fn uri_redact_query_bytes(uri: Option<&[u8]>, dst: &mut [u8]) -> UriRedaction {
    if let Some(first) = dst.first_mut() {
        *first = 0;
    }
    let Some(uri) = uri else {
        return UriRedaction {
            redacted: false,
            truncated: false,
        };
    };
    if uri.contains(&0) {
        return UriRedaction {
            redacted: true,
            truncated: true,
        };
    }
    let (redacted, input_size, query_offset) = uri_query(uri);
    let safe_length = if redacted {
        query_offset + 1 + URI_REDACTION.len()
    } else {
        input_size
    };
    let Some(capacity) = dst.len().checked_sub(1) else {
        return UriRedaction {
            redacted,
            truncated: safe_length > 0 || input_size == TEXT_INPUT_SIZE,
        };
    };
    let copied = safe_length.min(capacity);
    if redacted {
        let prefix_copied = (query_offset + 1).min(copied);
        dst[..prefix_copied].copy_from_slice(&uri[..prefix_copied]);
        dst[prefix_copied..copied]
            .copy_from_slice(&URI_REDACTION.as_bytes()[..copied - prefix_copied]);
    } else {
        dst[..copied].copy_from_slice(&uri[..copied]);
    }
    dst[copied] = 0;
    UriRedaction {
        redacted,
        truncated: safe_length >= dst.len() || (!redacted && input_size == TEXT_INPUT_SIZE),
    }
}

/// `msconnector_event_uri_redact_query`: [`uri_redact_query_ex`] without
/// the truncation report; returns whether the query was redacted.
pub fn uri_redact_query(uri: Option<&str>, dst: &mut [u8]) -> bool {
    uri_redact_query_ex(uri, dst).redacted
}

/// `event_field_is_lossless`: the bounded source is below the input bound
/// and its escaped form fits `destination_size` with its NUL.
fn field_is_lossless(value: Option<&[u8]>, destination_size: usize) -> bool {
    let source = value.unwrap_or_default();
    let size = source.len().min(TEXT_INPUT_SIZE);
    size < TEXT_INPUT_SIZE
        && destination_size > 0
        && json_escape::escape_n(Some(&source[..size]), &mut []) < destination_size
}

/// `event_fields_are_lossless`: every field except the URI against its C
/// buffer size.
fn fields_are_lossless(event: &Event<'_>) -> bool {
    let (m, d, h, p, r, f, b) = (
        &event.meta,
        &event.decision,
        &event.http,
        &event.protocol,
        &event.request,
        &event.flags,
        &event.body,
    );
    let pf = TRANSPORT_PROVENANCE_FIELD_SIZE;
    [
        (m.timestamp.map(str::as_bytes), TEXT_SIZE),
        (m.level.map(str::as_bytes), 32),
        (m.message_id.map(str::as_bytes), TEXT_SIZE),
        (m.message.map(str::as_bytes), TEXT_SIZE),
        (m.event.map(str::as_bytes), TEXT_SIZE),
        (m.connector.map(str::as_bytes), TEXT_SIZE),
        (m.integration_mode.map(str::as_bytes), TEXT_SIZE),
        (m.run_id.map(str::as_bytes), TEXT_SIZE),
        (m.transport_case_id.map(str::as_bytes), TEXT_SIZE),
        (m.transaction_id.map(str::as_bytes), TEXT_SIZE),
        (d.action.map(str::as_bytes), 64),
        (d.requested_action.map(str::as_bytes), 64),
        (d.actual_action.map(str::as_bytes), 64),
        (h.transport_result.map(str::as_bytes), 64),
        (p.requested_protocol, 32),
        (p.downstream_protocol.map(str::as_bytes), 32),
        (p.upstream_protocol.map(str::as_bytes), 32),
        (p.negotiated_protocol.map(str::as_bytes), 32),
        (p.transport.map(str::as_bytes), 32),
        (p.alpn.map(str::as_bytes), 32),
        (p.stream_id.map(str::as_bytes), TEXT_SIZE),
        (p.connection_id.map(str::as_bytes), TEXT_SIZE),
        (p.quic_version.map(str::as_bytes), 64),
        (p.stream_reset_code.map(str::as_bytes), pf),
        (p.reset_by.map(str::as_bytes), pf),
        (p.reset_code.map(str::as_bytes), pf),
        (h.http_reason_phrase.map(str::as_bytes), TEXT_SIZE),
        (h.http_default_message.map(str::as_bytes), TEXT_SIZE),
        (d.rule_id.map(str::as_bytes), TEXT_SIZE),
        (d.reason.map(str::as_bytes), TEXT_SIZE),
        (r.method.map(str::as_bytes), 64),
        (r.client_ip.map(str::as_bytes), 64),
        (b.content_type.map(str::as_bytes), TEXT_SIZE),
        (b.limit_outcome.map(str::as_bytes), TEXT_SIZE),
        (f.late_intervention_mode.map(str::as_bytes), 32),
        (f.timeout_stage.map(str::as_bytes), pf),
        (f.write_result.map(str::as_bytes), pf),
        (f.cleanup_reason.map(str::as_bytes), pf),
    ]
    .into_iter()
    .all(|(value, size)| field_is_lossless(value, size))
}

/// `event_serialization_is_valid`, plus the crate NUL check.
fn serialization_is_valid(event: &Event<'_>) -> bool {
    event
        .strings()
        .into_iter()
        .flatten()
        .all(|s| !s.as_bytes().contains(&0))
        && event
            .protocol
            .requested_protocol
            .is_none_or(|value| !value.contains(&0))
        && event.request.uri.is_none_or(|uri| !uri.contains(&0))
        && fields_are_lossless(event)
        && transport_provenance_is_valid(Some(event))
        && event
            .meta
            .transport_case_id
            .is_none_or(|id| id.is_empty() || is_bounded_transport_case_id(Some(id.as_bytes())))
}

/// Outcome of [`write_json_ex`]: the C return value and the `truncated`
/// out-flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteOutcome {
    /// C return value: the JSON in `dst` is a lossless serialization.
    pub complete: bool,
    /// C `truncated`: source truncation (`flags.truncated`) or loss while
    /// serializing; also set when the event is invalid or `dst` too small.
    pub truncated: bool,
}

/// The escaped form of a validated field (it always fits its C buffer).
fn escaped(value: Option<&str>) -> Vec<u8> {
    json_escape::escape_to_string(value.map_or(&b""[..], str::as_bytes)).into_bytes()
}

/// The byte-preserving escaped form of a validated protocol field.
fn escaped_bytes(value: Option<&[u8]>) -> Vec<u8> {
    let source = value.unwrap_or_default();
    let size = json_escape::escape_n(Some(source), &mut []);
    let mut buffer = vec![0u8; size.saturating_add(1)];
    let written = json_escape::escape_n(Some(source), &mut buffer);
    buffer.truncate(written);
    buffer
}

/// JSON object builder for the fixed C member order.
struct Json(Vec<u8>);

impl Json {
    fn raw(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }

    /// `,"name":"value"` (`value` is already escaped).
    fn text(&mut self, name: &str, value: &[u8]) {
        self.raw(b",\"");
        self.raw(name.as_bytes());
        self.raw(b"\":\"");
        self.raw(value);
        self.raw(b"\"");
    }

    /// `,"name":"value"` only for a non-empty value (`append_escaped_protocol_string`,
    /// `format_optional_json_field`).
    fn optional_text(&mut self, name: &str, value: &[u8]) {
        if !value.is_empty() {
            self.text(name, value);
        }
    }

    /// `,"name":<number>`.
    fn number(&mut self, name: &str, value: impl std::fmt::Display) {
        self.raw(b",\"");
        self.raw(name.as_bytes());
        self.raw(b"\":");
        self.raw(value.to_string().as_bytes());
    }

    /// `,"name":true|false` (`json_bool`: any non-zero value is true).
    fn boolean(&mut self, name: &str, value: bool) {
        self.raw(b",\"");
        self.raw(name.as_bytes());
        self.raw(if value { b"\":true" } else { b"\":false" });
    }
}

/// `append_event_provenance` for validated input: run id and transport case
/// id when present, then all protocol metadata when any of it is present.
fn provenance(
    run_id: &[u8],
    transport_case_id: &[u8],
    texts: &[(&str, Vec<u8>); 15],
    flags: &[(&str, i32); 4],
) -> Vec<u8> {
    let mut json = Json(Vec::new());
    json.optional_text("run_id", run_id);
    json.optional_text("transport_case_id", transport_case_id);
    if texts.iter().any(|(_, value)| !value.is_empty()) || flags.iter().any(|&(_, flag)| flag != 0)
    {
        for (name, value) in texts {
            json.optional_text(name, value);
        }
        for &(name, flag) in flags {
            json.boolean(name, flag != 0);
        }
    }
    json.0
}

/// `msconnector_event_write_json_ex`: serialize `event` as one JSON object
/// into `dst` (C string).
///
/// `dst[0]` is set to NUL first. A missing event or an empty `dst` writes
/// nothing (`complete` and `truncated` false). An event that cannot be
/// serialized losslessly (field too long for its C buffer, invalid
/// transport provenance or case id, NUL byte) writes nothing and reports
/// `truncated`. A `dst` too small for the object writes nothing and reports
/// `truncated`. Otherwise the whole object is written; `complete` is false
/// when the URI lost content while serializing, and `truncated` also
/// reflects `flags.truncated`.
#[must_use]
pub fn write_json_ex(event: Option<&Event<'_>>, dst: &mut [u8]) -> WriteOutcome {
    if let Some(first) = dst.first_mut() {
        *first = 0;
    }
    let Some(event) = event else {
        return WriteOutcome {
            complete: false,
            truncated: false,
        };
    };
    if dst.is_empty() {
        return WriteOutcome {
            complete: false,
            truncated: false,
        };
    }
    if !serialization_is_valid(event) {
        return WriteOutcome {
            complete: false,
            truncated: true,
        };
    }

    let (m, d, h, p, r, f, b) = (
        &event.meta,
        &event.decision,
        &event.http,
        &event.protocol,
        &event.request,
        &event.flags,
        &event.body,
    );
    let mut serialization_truncated = false;

    let mut transport_case_id = escaped(m.transport_case_id);
    if !transport_case_id.is_empty() && !is_bounded_transport_case_id(Some(&transport_case_id)) {
        // Unreachable after validation; kept from C (correlation ids are
        // metadata tokens, never request-derived text).
        transport_case_id.clear();
        serialization_truncated = true;
    }

    let mut safe_uri = [0u8; TEXT_SIZE];
    let redaction = uri_redact_query_bytes(r.uri, &mut safe_uri);
    serialization_truncated |= redaction.truncated;
    let mut uri_buffer = [0u8; TEXT_SIZE];
    if json_escape::escape_n(Some(cbuf::c_str(&safe_uri)), &mut uri_buffer) >= TEXT_SIZE {
        serialization_truncated = true;
    }
    let uri = cbuf::c_str(&uri_buffer);

    let negotiated_protocol = escaped(p.negotiated_protocol);
    let downstream_protocol = escaped(p.downstream_protocol);
    let transport = escaped(p.transport);
    let mut connection_id = escaped(p.connection_id);
    if (negotiated_protocol == b"h3" || downstream_protocol == b"h3" || transport == b"quic_udp")
        && !connection_id.is_empty()
        && !is_nonreversible_quic_connection_id(Some(&connection_id))
    {
        connection_id.clear();
    }
    let texts = [
        ("requested_protocol", escaped_bytes(p.requested_protocol)),
        ("downstream_protocol", downstream_protocol),
        ("upstream_protocol", escaped(p.upstream_protocol)),
        ("negotiated_protocol", negotiated_protocol),
        ("transport", transport),
        ("alpn", escaped(p.alpn)),
        ("stream_id", escaped(p.stream_id)),
        ("connection_id", connection_id),
        ("quic_version", escaped(p.quic_version)),
        ("stream_reset_code", escaped(p.stream_reset_code)),
        ("reset_by", escaped(p.reset_by)),
        ("reset_code", escaped(p.reset_code)),
        ("timeout_stage", escaped(f.timeout_stage)),
        ("write_result", escaped(f.write_result)),
        ("cleanup_reason", escaped(f.cleanup_reason)),
    ];
    let provenance_json = provenance(
        &escaped(m.run_id),
        &transport_case_id,
        &texts,
        &[
            ("connection_reused", p.connection_reused),
            ("quic_connection_id_present", p.quic_connection_id_present),
            ("fallback_used", p.fallback_used),
            ("stream_reset", p.stream_reset),
        ],
    );
    debug_assert!(provenance_json.len() < PROVENANCE_BUFFER_SIZE);

    let truncated = f.truncated != 0 || serialization_truncated;
    let mut json = Json(Vec::with_capacity(2048));
    json.raw(b"{\"timestamp\":\"");
    json.raw(&escaped(m.timestamp));
    json.raw(b"\"");
    json.text("level", &escaped(m.level));
    json.text("message_id", &escaped(m.message_id));
    json.text("message", &escaped(m.message));
    json.text("event", &escaped(m.event));
    json.text("connector", &escaped(m.connector));
    json.text("integration_mode", &escaped(m.integration_mode));
    json.raw(&provenance_json);
    json.text("transaction_id", &escaped(m.transaction_id));
    json.text("phase", phase::name(d.phase).as_bytes());
    json.text("status", d.status.name().as_bytes());
    json.text("action", &escaped(d.action));
    json.text("requested_action", &escaped(d.requested_action));
    json.text("actual_action", &escaped(d.actual_action));
    json.number("http_status", h.http_status);
    json.number("original_http_status", h.original_http_status);
    json.number("visible_http_status", h.visible_http_status);
    json.text("transport_result", &escaped(h.transport_result));
    json.text("http_reason_phrase", &escaped(h.http_reason_phrase));
    json.text("http_default_message", &escaped(h.http_default_message));
    json.text("rule_id", &escaped(d.rule_id));
    json.text("reason", &escaped(d.reason));
    json.text("method", &escaped(r.method));
    json.text("uri", uri);
    json.text("client_ip", &escaped(r.client_ip));
    json.text("content_type", &escaped(b.content_type));
    json.number("body_bytes_seen", b.bytes_seen);
    json.number("body_bytes_inspected", b.bytes_inspected);
    json.optional_text("body_limit_outcome", &escaped(b.limit_outcome));
    json.boolean("late_intervention", f.late_intervention != 0);
    json.optional_text("late_intervention_mode", &escaped(f.late_intervention_mode));
    json.boolean("response_started", f.response_started != 0);
    json.boolean("response_committed", f.response_committed != 0);
    json.boolean("headers_sent", f.headers_sent != 0);
    json.boolean("body_started", f.body_started != 0);
    json.boolean("body_truncated", f.body_truncated != 0);
    json.boolean("connection_aborted", f.connection_aborted != 0);
    json.boolean("client_disconnected", f.client_disconnected != 0);
    json.boolean("upstream_disconnected", f.upstream_disconnected != 0);
    json.boolean("cancelled", f.cancelled != 0);
    json.boolean("eos_seen", f.eos_seen != 0);
    json.boolean("redacted", f.redacted != 0 || redaction.redacted);
    json.boolean("truncated", truncated);
    json.number("sequence", event.integrity.sequence);
    json.number("previous_event_hash", event.integrity.previous_hash);
    json.number("event_hash", event.integrity.event_hash);
    json.raw(b"}");

    let json = json.0;
    if json.len() >= dst.len() {
        dst[0] = 0;
        return WriteOutcome {
            complete: false,
            truncated: true,
        };
    }
    dst[..json.len()].copy_from_slice(&json);
    dst[json.len()] = 0;
    WriteOutcome {
        complete: !serialization_truncated,
        truncated,
    }
}

/// `msconnector_event_write_json`: [`write_json_ex`] without the
/// truncation report.
#[must_use]
pub fn write_json(event: Option<&Event<'_>>, dst: &mut [u8]) -> bool {
    write_json_ex(event, dst).complete
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(event: &Event<'_>) -> (String, WriteOutcome) {
        let mut dst = vec![0u8; limits::MAX_EVENT_JSON_BYTES];
        let outcome = write_json_ex(Some(event), &mut dst);
        (
            String::from_utf8(cbuf::c_str(&dst).to_vec()).expect("utf-8"),
            outcome,
        )
    }

    #[test]
    fn new_event_serializes_with_c_defaults() {
        let (text, outcome) = json(&Event::new());
        assert_eq!(
            outcome,
            WriteOutcome {
                complete: true,
                truncated: false
            }
        );
        assert_eq!(
            text,
            "{\"timestamp\":\"\",\"level\":\"info\",\"message_id\":\"\",\"message\":\"\",\"event\":\"\",\
             \"connector\":\"\",\"integration_mode\":\"\",\"transaction_id\":\"\",\"phase\":\"connection\",\
             \"status\":\"ok\",\"action\":\"\",\"requested_action\":\"\",\"actual_action\":\"\",\
             \"http_status\":0,\"original_http_status\":0,\"visible_http_status\":0,\"transport_result\":\"\",\
             \"http_reason_phrase\":\"\",\"http_default_message\":\"\",\"rule_id\":\"\",\"reason\":\"\",\
             \"method\":\"\",\"uri\":\"\",\"client_ip\":\"\",\"content_type\":\"\",\"body_bytes_seen\":0,\
             \"body_bytes_inspected\":0,\"late_intervention\":false,\"response_started\":false,\
             \"response_committed\":false,\"headers_sent\":false,\"body_started\":false,\
             \"body_truncated\":false,\"connection_aborted\":false,\"client_disconnected\":false,\
             \"upstream_disconnected\":false,\"cancelled\":false,\"eos_seen\":false,\"redacted\":false,\
             \"truncated\":false,\"sequence\":0,\"previous_event_hash\":0,\"event_hash\":0}"
        );
    }

    #[test]
    fn missing_event_or_empty_buffer_writes_nothing() {
        let mut dst = [b'x'; 4];
        assert_eq!(
            write_json_ex(None, &mut dst),
            WriteOutcome {
                complete: false,
                truncated: false
            }
        );
        assert_eq!(dst[0], 0);
        assert_eq!(
            write_json_ex(Some(&Event::new()), &mut []),
            WriteOutcome {
                complete: false,
                truncated: false
            }
        );
        let mut small = [b'x'; 64];
        assert_eq!(
            write_json_ex(Some(&Event::new()), &mut small),
            WriteOutcome {
                complete: false,
                truncated: true
            }
        );
        assert_eq!(small[0], 0);
    }

    #[test]
    fn query_is_redacted_and_marked() {
        let mut event = Event::new();
        event.request.uri = Some(b"/login?user=a\"b");
        let (text, outcome) = json(&event);
        assert!(outcome.complete);
        assert!(text.contains("\"uri\":\"/login?<redacted>\""));
        assert!(text.contains("\"redacted\":true"));
        event.request.uri = Some(b"/path?");
        let (text, _) = json(&event);
        assert!(text.contains("\"uri\":\"/path?\"") && text.contains("\"redacted\":false"));
    }

    #[test]
    fn raw_uri_is_redacted_before_utf8_validation_and_json_escaping() {
        let mut event = Event::new();
        event.request.uri = Some(b"/raw-\xff\xc3\xa4?private=\x80");
        let (text, outcome) = json(&event);
        assert!(outcome.complete && !outcome.truncated);
        assert!(text.contains("\"uri\":\"/raw-\\u00ffä?<redacted>\""));
        assert!(!text.contains("private") && !text.contains("\\u0080"));
        assert!(text.contains("\"redacted\":true"));
        event.request.uri = Some(b"/raw-\xff\0?secret");
        assert!(!json(&event).1.complete);
    }

    #[test]
    fn uri_redaction_matches_c_bounds() {
        let mut dst = [0u8; 8];
        let outcome = uri_redact_query_ex(Some("/a?b"), &mut dst);
        assert_eq!(
            outcome,
            UriRedaction {
                redacted: true,
                truncated: true
            }
        );
        assert_eq!(cbuf::c_str(&dst), b"/a?<red");
        assert_eq!(
            uri_redact_query_ex(None, &mut dst),
            UriRedaction {
                redacted: false,
                truncated: false
            }
        );
        assert_eq!(
            uri_redact_query_ex(Some(""), &mut []),
            UriRedaction {
                redacted: false,
                truncated: false
            }
        );
        assert_eq!(
            uri_redact_query_ex(Some("/"), &mut []),
            UriRedaction {
                redacted: false,
                truncated: true
            }
        );
        let at_bound = format!("{}?", "a".repeat(TEXT_INPUT_SIZE - 1));
        assert!(uri_query_redacted(Some(&at_bound)));
        assert!(!uri_query_redacted(Some("/x?")));
    }

    #[test]
    fn nul_bytes_fail_closed() {
        let mut event = Event::new();
        event.decision.reason = Some("a\0b");
        assert_eq!(
            json(&event).1,
            WriteOutcome {
                complete: false,
                truncated: true
            }
        );
        assert!(uri_query_redacted(Some("/a?\0secret")));
        let mut dst = [b'x'; 32];
        assert_eq!(
            uri_redact_query_ex(Some("/a\0?s"), &mut dst),
            UriRedaction {
                redacted: true,
                truncated: true
            }
        );
        assert_eq!(dst[0], 0);
        event.decision.reason = None;
        event.flags.write_result = Some("short\0write");
        assert!(!transport_provenance_is_valid(Some(&event)));
    }

    #[test]
    fn oversized_or_invalid_fields_are_rejected() {
        let mut event = Event::new();
        let level = "w".repeat(32);
        event.meta.level = Some(&level);
        assert_eq!(
            json(&event).1,
            WriteOutcome {
                complete: false,
                truncated: true
            }
        );
        event.meta.level = Some("warn");
        event.meta.transport_case_id = Some("case 1");
        assert_eq!(
            json(&event).1,
            WriteOutcome {
                complete: false,
                truncated: true
            }
        );
        event.meta.transport_case_id = Some("case-1");
        let (text, outcome) = json(&event);
        assert!(
            outcome.complete
                && text.contains(",\"transport_case_id\":\"case-1\",\"transaction_id\"")
        );
    }

    #[test]
    fn raw_quic_connection_ids_are_dropped() {
        let mut event = Event::new();
        event.protocol.negotiated_protocol = Some("h3");
        event.protocol.connection_id = Some("raw-cid");
        let (text, _) = json(&event);
        assert!(!text.contains("\"connection_id\""));
        assert!(text.contains("\"negotiated_protocol\":\"h3\",\"connection_reused\":false"));
        let hashed = format!("sha256:{}", "a".repeat(16));
        event.protocol.connection_id = Some(&hashed);
        assert!(json(&event)
            .0
            .contains(&format!("\"connection_id\":\"{hashed}\"")));
    }

    #[test]
    fn source_truncation_is_reported_but_complete() {
        let mut event = Event::new();
        event.flags.truncated = 2;
        let (text, outcome) = json(&event);
        assert_eq!(
            outcome,
            WriteOutcome {
                complete: true,
                truncated: true
            }
        );
        assert!(text.contains("\"truncated\":true"));
    }

    #[test]
    fn provenance_fits_its_c_buffer() {
        let longest = |size: usize| "\u{1}".repeat(size / 6);
        let text = longest(TEXT_SIZE - 1);
        let small = "a".repeat(31);
        let token = "a".repeat(TRANSPORT_PROVENANCE_MAX_LENGTH);
        let case_id = "a".repeat(TRANSPORT_CASE_ID_MAX_LENGTH);
        let (text, small, token) = (text.as_str(), small.as_str(), token.as_str());
        let mut event = Event::new();
        event.meta.run_id = Some(text);
        event.meta.transport_case_id = Some(&case_id);
        let p = &mut event.protocol;
        (
            p.requested_protocol,
            p.downstream_protocol,
            p.upstream_protocol,
        ) = (Some(small.as_bytes()), Some(small), Some(small));
        (p.negotiated_protocol, p.transport, p.alpn) = (Some(small), Some(small), Some(small));
        (p.stream_id, p.connection_id, p.quic_version) = (Some(text), Some(text), Some(token));
        (p.stream_reset_code, p.reset_by, p.reset_code) = (Some(token), Some(token), Some(token));
        let f = &mut event.flags;
        (f.timeout_stage, f.write_result, f.cleanup_reason) =
            (Some(token), Some(token), Some(token));
        event.protocol.stream_reset = 1;
        assert!(serialization_is_valid(&event));
        let (text, outcome) = json(&event);
        assert!(outcome.complete);
        let start = text.find(",\"run_id\"").expect("run id");
        let end = text.find(",\"transaction_id\"").expect("transaction id");
        assert!(end - start < PROVENANCE_BUFFER_SIZE, "{}", end - start);
    }

    #[test]
    fn defaults_and_status_name() {
        assert_eq!(default_message(None), "");
        assert_eq!(default_level(None), "info");
        assert_eq!(default_level(Some(BODY_LIMIT)), "warn");
        assert_eq!(default_level(Some(PROTOCOL_ERROR)), "error");
        assert_eq!(default_message(Some("MSCONN_EVENT_BODY_LIMIT\0x")), "");
        assert_eq!(status_name(None), "error");
        let event = Event::phase4_hard_abort_after_200(Some("nginx"), Some("t1"), None, Some("r"));
        assert_eq!(status_name(Some(&event)), "blocked");
        assert_eq!(event.meta.level, Some("error"));
        assert!(json(&event).1.complete);
    }

    #[test]
    fn framework_original_utf8_smoke_metadata_bound() {
        let unterminated = [b'x'; 1024];
        let mut bounded_json = [0xAA; 16384];
        let mut event = Event::new();
        event.meta.timestamp = Some("2026-08-24T00:00:00Z");
        event.meta.level = Some("error");
        event.meta.message_id = Some("MSCONN_EVENT_INTERNAL_ERROR");
        event.meta.event = event.meta.message_id;
        event.meta.connector = Some("event-json-smoke");
        event.meta.run_id = Some("run\"id");
        event.request.uri = Some(&unterminated);
        event.protocol.requested_protocol = Some(b"h2\"\\test");

        let outcome = write_json_ex(Some(&event), &mut bounded_json);
        // B0.1
        assert!(!outcome.complete);
        // B0.2
        assert!(outcome.truncated);
        assert_eq!(
            bounded_json[cbuf::c_str(&bounded_json).len()],
            0,
            "JSON terminator"
        );
    }
}
