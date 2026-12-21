// SPDX-License-Identifier: Apache-2.0
//! # modsecurity-connector-traefik
//!
//! Traefik forwardAuth and native UDS adapters for the Rust migration.
//!
//! Template: the former C and Go connector in `connectors/traefik` (integration
//! mode `http-forwardauth-service` and transaction-contract profiles
//! `traefik-forwardauth`, `traefik-native-uds` in its `capabilities.json`). It
//! no longer builds; it is the reference for the rewrite.
//!
//! MSE1 framing is available for the native UDS profile. Its session and
//! host integration are pending, as is the forwardAuth service.

#![forbid(unsafe_code)]

pub mod engine_wire;

/// Integration mode of the template connector (`capabilities.json`).
pub const INTEGRATION_MODE: &str = "http-forwardauth-service";

/// Transaction-contract profiles of the template connector
/// (`capabilities.json`).
pub const CONTRACT_PROFILES: &[&str] = &["traefik-forwardauth", "traefik-native-uds"];
