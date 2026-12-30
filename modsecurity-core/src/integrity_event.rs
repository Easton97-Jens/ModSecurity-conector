// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/integrity_event.c` and
//! `common/include/msconnector/integrity_event.h`.
//!
//! Deterministic, process-local correlation hashes (64-bit FNV-1a) over the
//! normalized event view ([`crate::event_protocol::view`]). They do not
//! authenticate event records and give no tamper-resistant audit integrity.
//!
//! The byte layout follows C exactly: strings with their NUL terminator (a
//! missing string as the empty string), `int` values and `uint64_t` values
//! in native byte order, the previous hash first.
//!
//! NUL bytes: a hash cannot fail closed, so strings are hashed like C up to
//! their first NUL. Comparisons on the way (view, QUIC id, case id) are exact
//! (crate NUL policy), so an event with a NUL byte may hash differently from
//! C; such an event is not serializable ([`crate::event::write_json_ex`]) and
//! is never part of a written chain.

use crate::event::{self, Event};
use crate::event_protocol;

/// `FNV_OFFSET`: the 64-bit FNV offset basis.
const FNV_OFFSET: u64 = 14_695_981_039_346_656_037;
/// `FNV_PRIME`: the 64-bit FNV prime.
const FNV_PRIME: u64 = 1_099_511_628_211;

/// `hash_bytes_continue`: FNV-1a over `data`.
fn hash_bytes_continue(hash: u64, data: &[u8]) -> u64 {
    data.iter().fold(hash, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
    })
}

/// `hash_string_continue` over raw bytes: the C string in `bytes` (up to its
/// first NUL) plus the terminator.
fn hash_c_string_continue(hash: u64, bytes: &[u8]) -> u64 {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    hash_bytes_continue(hash_bytes_continue(hash, &bytes[..end]), &[0])
}

/// `hash_string_continue`: a missing string hashes like `""`.
fn hash_string_continue(hash: u64, value: Option<&str>) -> u64 {
    hash_c_string_continue(hash, value.map_or(&b""[..], str::as_bytes))
}

/// `hash_int_continue`: a C `int` in native byte order.
fn hash_int_continue(hash: u64, value: i32) -> u64 {
    hash_bytes_continue(hash, &value.to_ne_bytes())
}

/// `msconnector_non_crypto_hash_bytes`: FNV-1a over `data`; a missing
/// buffer gives the offset basis.
#[must_use]
pub fn non_crypto_hash_bytes(data: Option<&[u8]>) -> u64 {
    data.map_or(FNV_OFFSET, |data| hash_bytes_continue(FNV_OFFSET, data))
}

/// `msconnector_non_crypto_hash_string`: FNV-1a over the C string including
/// its terminator; a missing string hashes like `""`.
#[must_use]
pub fn non_crypto_hash_string(value: Option<&str>) -> u64 {
    hash_string_continue(FNV_OFFSET, value)
}

/// `safe_connection_id_for_event_hash`: on HTTP/3 or QUIC only a
/// non-reversible connection id is hashed.
fn safe_connection_id<'a>(event: &Event<'a>) -> Option<&'a str> {
    let value = event.protocol.connection_id?;
    let protocol = &event.protocol;
    if protocol.negotiated_protocol == Some("h3")
        || protocol.downstream_protocol == Some("h3")
        || protocol.transport == Some("quic_udp")
    {
        return event::is_nonreversible_quic_connection_id(Some(value.as_bytes())).then_some(value);
    }
    Some(value)
}

/// `msconnector_integrity_event_hash`: the chain hash of `event` after
/// `previous_hash`, computed over its normalized view. A missing event
/// hashes only `previous_hash`.
#[must_use]
pub fn hash(event: Option<&Event<'_>>, previous_hash: u64) -> u64 {
    let mut hash = hash_bytes_continue(FNV_OFFSET, &previous_hash.to_ne_bytes());
    let Some(view) = event_protocol::view(event) else {
        return hash;
    };
    let (m, d, h, p, r, f, b) = (
        &view.meta,
        &view.decision,
        &view.http,
        &view.protocol,
        &view.request,
        &view.flags,
        &view.body,
    );
    let transport_case_id = m
        .transport_case_id
        .filter(|id| event::is_bounded_transport_case_id(Some(id.as_bytes())));
    let provenance_valid = event::transport_provenance_is_valid(Some(&view));
    let provenance = |value| if provenance_valid { value } else { None };
    let mut safe_uri = [0u8; event::URI_SAFE_BUFFER_SIZE];
    let uri = event::uri_redact_query_bytes(r.uri, &mut safe_uri);

    for value in [
        m.timestamp,
        m.level,
        m.message_id,
        m.message,
        m.event,
        m.connector,
        m.integration_mode,
        m.run_id,
        transport_case_id,
        m.transaction_id,
    ] {
        hash = hash_string_continue(hash, value);
    }
    hash = hash_int_continue(hash, d.phase as i32);
    hash = hash_int_continue(hash, d.status as i32);
    for value in [
        d.action,
        d.requested_action,
        d.actual_action,
        d.rule_id,
        d.reason,
    ] {
        hash = hash_string_continue(hash, value);
    }
    for value in [h.http_status, h.original_http_status, h.visible_http_status] {
        hash = hash_int_continue(hash, value);
    }
    for value in [
        h.transport_result,
        h.http_reason_phrase,
        h.http_default_message,
    ] {
        hash = hash_string_continue(hash, value);
    }
    hash = hash_c_string_continue(hash, p.requested_protocol.unwrap_or_default());
    for value in [
        p.downstream_protocol,
        p.upstream_protocol,
        p.negotiated_protocol,
        p.transport,
        p.alpn,
        p.stream_id,
        safe_connection_id(&view),
        p.quic_version,
        provenance(p.stream_reset_code),
        provenance(p.reset_by),
        provenance(p.reset_code),
    ] {
        hash = hash_string_continue(hash, value);
    }
    for value in [
        p.connection_reused,
        p.quic_connection_id_present,
        p.fallback_used,
        p.stream_reset,
    ] {
        hash = hash_int_continue(hash, value);
    }
    hash = hash_string_continue(hash, r.method);
    hash = hash_c_string_continue(hash, &safe_uri);
    for value in [r.client_ip, b.content_type, b.limit_outcome] {
        hash = hash_string_continue(hash, value);
    }
    hash = hash_bytes_continue(hash, &b.bytes_seen.to_ne_bytes());
    hash = hash_bytes_continue(hash, &b.bytes_inspected.to_ne_bytes());
    hash = hash_int_continue(hash, f.late_intervention);
    hash = hash_string_continue(hash, f.late_intervention_mode);
    for value in [
        f.response_started,
        f.response_committed,
        f.headers_sent,
        f.body_started,
        f.body_truncated,
        f.connection_aborted,
        f.client_disconnected,
        f.upstream_disconnected,
        f.cancelled,
        f.eos_seen,
    ] {
        hash = hash_int_continue(hash, value);
    }
    hash = hash_int_continue(hash, i32::from(f.redacted != 0 || uri.redacted));
    hash = hash_int_continue(
        hash,
        i32::from(f.truncated != 0 || !provenance_valid || uri.truncated),
    );
    for value in [f.timeout_stage, f.write_result, f.cleanup_reason] {
        hash = hash_string_continue(hash, provenance(value));
    }
    hash
}

/// `msconnector_integrity_event_chain_verify`: whether `event_hash` is the
/// chain hash of `event` after `previous_hash`.
#[must_use]
pub fn chain_verify(previous_hash: u64, event_hash: u64, event: Option<&Event<'_>>) -> bool {
    hash(event, previous_hash) == event_hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv1a_reference_values() {
        assert_eq!(non_crypto_hash_bytes(None), FNV_OFFSET);
        assert_eq!(non_crypto_hash_bytes(Some(b"")), 0xcbf2_9ce4_8422_2325);
        assert_eq!(non_crypto_hash_bytes(Some(b"a")), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(
            non_crypto_hash_string(Some("a")),
            non_crypto_hash_bytes(Some(b"a\0"))
        );
        assert_eq!(
            non_crypto_hash_string(None),
            non_crypto_hash_string(Some(""))
        );
        assert_eq!(
            non_crypto_hash_string(Some("a\0b")),
            non_crypto_hash_string(Some("a"))
        );
    }

    #[test]
    fn chain_links_previous_hash_and_event() {
        let mut event = Event::new();
        event.meta.message_id = Some(event::REQUEST_BLOCKED);
        event.decision.rule_id = Some("942100");
        let first = hash(Some(&event), 0);
        assert!(chain_verify(0, first, Some(&event)));
        assert!(!chain_verify(1, first, Some(&event)));
        assert_ne!(hash(Some(&event), first), first);
        assert_eq!(
            hash(None, 7),
            non_crypto_hash_bytes(Some(&7u64.to_ne_bytes()))
        );
    }

    #[test]
    fn raw_flag_values_and_redaction_enter_the_hash() {
        let mut event = Event::new();
        event.flags.eos_seen = 1;
        let one = hash(Some(&event), 0);
        event.flags.eos_seen = 2;
        assert_ne!(hash(Some(&event), 0), one, "C hashes the raw int value");
        event.flags.eos_seen = 1;
        event.request.uri = Some(b"/a?b");
        let redacted = hash(Some(&event), 0);
        event.flags.redacted = 1;
        event.request.uri = Some(b"/a?c");
        assert_eq!(hash(Some(&event), 0), redacted);
    }

    #[test]
    fn raw_quic_connection_ids_are_not_hashed() {
        let mut event = Event::new();
        event.protocol.transport = Some("quic_udp");
        let without = hash(Some(&event), 0);
        event.protocol.connection_id = Some("raw-cid");
        assert_eq!(hash(Some(&event), 0), without);
        event.protocol.transport = Some("tcp");
        let with_id = hash(Some(&event), 0);
        event.protocol.connection_id = None;
        assert_ne!(
            hash(Some(&event), 0),
            with_id,
            "outside QUIC the id is hashed"
        );
    }
}
