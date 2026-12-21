// SPDX-License-Identifier: Apache-2.0
//! Default [`RequestInspector`] for the ext_proc connector.
//!
//! Current behavior: the transaction id is resolved through the ported
//! Common transaction-id chain (header source first, then the configured
//! fallback order). Intervention decisions stay `Continue` until the
//! libmodsecurity engine-backed inspection lands; no substitute block
//! policy ships here.

use envoy_types::pb::envoy::config::core::v3::HeaderMap;

use crate::{to_core_headers, Outcome, RequestInspector};
use modsecurity_core::transaction_id;

/// Common-configured inspector using the ported Common logic.
#[derive(Debug, Clone)]
pub struct ModSecurityInspector {
    /// Header the Common transaction-id resolution consults (the
    /// `transaction_id` mapping of `msconnector_config`).
    pub transaction_id_header: String,
}

impl ModSecurityInspector {
    /// Inspector resolving transaction ids from `x-request-id` unless
    /// configured otherwise.
    #[must_use]
    pub fn new() -> Self {
        Self {
            transaction_id_header: "x-request-id".to_string(),
        }
    }
}

impl Default for ModSecurityInspector {
    fn default() -> Self {
        Self::new()
    }
}

impl RequestInspector for ModSecurityInspector {
    fn inspect_request_headers(&self, _headers: &HeaderMap) -> Outcome {
        // Engine-backed inspection is the next migration milestone; until it
        // lands this connector performs no intervention on its own.
        Outcome::Continue
    }

    fn transaction_id(&self, headers: &HeaderMap) -> Option<String> {
        let core_headers = to_core_headers(headers);
        let context = transaction_id::TransactionIdContext {
            header_name: Some(self.transaction_id_header.as_str()),
            request_headers: Some(&core_headers),
            ..transaction_id::TransactionIdContext::default()
        };
        match transaction_id::resolve(&context) {
            Ok(result) => result.value_str().map(str::to_string),
            Err(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use envoy_types::pb::envoy::config::core::v3::HeaderValue;

    /// A header in Envoy's wire form: the value travels in `raw_value`.
    fn header_value(key: &str, value: &str) -> HeaderValue {
        let mut header = HeaderValue::default();
        header.key = key.to_string();
        header.raw_value = value.as_bytes().to_vec();
        header
    }

    fn header_map(pairs: &[(&str, &str)]) -> HeaderMap {
        let mut map = HeaderMap::default();
        map.headers = pairs
            .iter()
            .map(|(key, value)| header_value(key, value))
            .collect();
        map
    }

    #[test]
    fn continue_is_default_outcome() {
        let inspector = ModSecurityInspector::new();
        assert_eq!(
            inspector.inspect_request_headers(&header_map(&[("host", "example.com")])),
            Outcome::Continue
        );
    }

    #[test]
    fn transaction_id_from_header() {
        let inspector = ModSecurityInspector::new();
        let headers = header_map(&[("x-request-id", "txn-from-header")]);
        assert_eq!(
            inspector.transaction_id(&headers).as_deref(),
            Some("txn-from-header")
        );
    }

    #[test]
    fn transaction_id_missing_yields_none() {
        let inspector = ModSecurityInspector::new();
        let headers = header_map(&[("host", "example.com")]);
        assert_eq!(inspector.transaction_id(&headers), None);
    }

    #[test]
    fn transaction_id_from_string_value_fallback() {
        // Senders that use the string field `value` instead of `raw_value`.
        let mut header = HeaderValue::default();
        header.key = "x-request-id".to_string();
        header.value = "txn-legacy".to_string();
        let mut headers = HeaderMap::default();
        headers.headers = vec![header];
        let inspector = ModSecurityInspector::new();
        assert_eq!(
            inspector.transaction_id(&headers).as_deref(),
            Some("txn-legacy")
        );
    }
}
