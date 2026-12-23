// SPDX-License-Identifier: Apache-2.0
//! Standalone canonical Envoy ext_authz with the mandatory response observer.
//!
//! The public binary name and port 50051 are preserved. The canonical composite
//! requires loopback and uses the same operator configuration, limits, native
//! owner, original transactions and shutdown as engvoyext_proc. Existing demo
//! rules apply only when neither operator configuration input is present.
#![forbid(unsafe_code)]

use modsecurity_connector_envoy_ext_proc::application::{serve, Invocation};

const RULES_FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/rules/poc.conf");

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    serve(Invocation::ExtAuthz {
        default_rules: RULES_FILE,
    })
    .await
}
