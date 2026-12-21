// SPDX-License-Identifier: Apache-2.0
//! Proof-of-Concept: Allow/Deny flow for the HAProxy connector.
//!
//! Demonstrates a minimal ModSecurity evaluation using `modsecurity-core`
//! data structures for the request view and `modsecurity-rs` (mock backend)
//! for the native engine. Two outcomes are shown:
//!
//! - `Allow`: no rules loaded, no disruptive intervention.
//! - `Deny`: a `mock:block:403:1001` rule is loaded, the engine raises a
//!   disruptive intervention at the request-headers phase.

use modsecurity_core::{
    headers::Header,
    request::{Endpoint, Request},
};
use modsecurity_rs::{Engine, RuleSet, Transaction as NativeTransaction};

/// Result of one evaluated request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PocDecision {
    /// The request is allowed (no disruptive intervention).
    Allow,
    /// The request is denied with the given HTTP status and rule id.
    Deny {
        status: u16,
        rule_id: u32,
    },
}

/// Evaluates one request through ModSecurity P1 (request headers).
///
/// Uses [`modsecurity_core::Request`] / [`modsecurity_core::Header`] /
/// [`modsecurity_core::request::Endpoint`] for the request view and
/// [`modsecurity_rs::Engine`] / [`modsecurity_rs::RuleSet`] /
/// [`modsecurity_rs::Transaction`] for the engine evaluation.
///
/// # Errors
/// Returns an error when the engine, rules set or transaction cannot be
/// created or a phase call fails.
pub fn evaluate_request(block: bool) -> Result<PocDecision, Box<dyn std::error::Error>> {
    // --- Engine and rules (modsecurity-rs) -------------------------------
    let engine = Engine::new()?;
    let rules = RuleSet::new()?;
    if block {
        rules.add_plain("mock:block:403:1001")?;
    }

    // --- Request view (modsecurity-core) ---------------------------------
    let view = Request {
        method: Some("GET"),
        uri: Some("/"),
        http_version: Some("1.1"),
        hostname: Some("example.com"),
        client: Endpoint {
            address: Some("192.0.2.1"),
            port: 12345,
        },
        server: Endpoint {
            address: Some("198.51.100.1"),
            port: 80,
        },
        headers: &[Header {
            name: b"host",
            value: Some(b"example.com"),
        }],
        body: Default::default(),
    };

    // --- Native transaction (modsecurity-rs) -----------------------------
    let mut txn = NativeTransaction::new(&engine, &rules)?;
    txn.process_connection(
        view.client.address.unwrap(),
        view.client.port,
        view.server.address.unwrap(),
        view.server.port,
    )?;
    txn.process_uri(view.uri.unwrap(), view.method.unwrap(), view.http_version.unwrap())?;
    if let Some(hostname) = view.hostname {
        txn.set_request_hostname(hostname)?;
    }
    for header in view.headers {
        txn.add_request_header(header.name, header.value.unwrap_or_default())?;
    }
    txn.process_request_headers()?;

    // --- Decision ---------------------------------------------------------
    let intervention = txn.intervention();
    if intervention.reported && intervention.disruptive {
        Ok(PocDecision::Deny {
            status: intervention.status as u16,
            rule_id: txn
                .logged_rule_ids()
                .first()
                .copied()
                .unwrap_or(0) as u32,
        })
    } else {
        Ok(PocDecision::Allow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allow_without_rules() {
        assert_eq!(evaluate_request(false).unwrap(), PocDecision::Allow);
    }

    #[test]
    fn deny_with_block_rule() {
        match evaluate_request(true).unwrap() {
            PocDecision::Deny { status, rule_id } => {
                assert_eq!(status, 403);
                assert_eq!(rule_id, 1001);
            }
            PocDecision::Allow => panic!("expected Deny"),
        }
    }
}
