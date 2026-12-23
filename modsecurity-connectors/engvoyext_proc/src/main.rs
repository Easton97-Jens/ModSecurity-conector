// SPDX-License-Identifier: Apache-2.0
//! Production Envoy entry point; all native service ownership is shared.
#![forbid(unsafe_code)]

use modsecurity_connector_envoy_ext_proc::application::{serve, Invocation};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    serve(Invocation::ExtProc).await
}
