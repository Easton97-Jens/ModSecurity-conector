// SPDX-License-Identifier: Apache-2.0
//! # modsecurity-connector-traefik
//!
//! Traefik forwardAuth and native UDS adapters for the Rust migration.
//!
//! Reference: the retained C and Go connector in `connectors/traefik` (integration
//! mode `http-forwardauth-service` and transaction-contract profiles
//! `traefik-forwardauth`, `traefik-native-uds` in its `capabilities.json`).
//!
//! The MSE1 engine service has its own binary. MTP1 framing and an owner-driven
//! private TrustedBinding are available for forwardAuth integration. The full
//! HTTP service/controller/worker and host replacement remain separate work.

#![forbid(unsafe_code)]

/// Absolute-deadline Tokio socket adapters for native-owner service futures.
#[cfg(feature = "native-engine")]
pub mod authorization_io;
/// Single-owner bounded asynchronous forwardAuth controller.
#[cfg(feature = "native-engine")]
pub mod authorization_service;
/// Bounded request-side MSE1 client over a caller-owned synchronous transport.
pub mod engine_request;
/// Bounded response and explicit completion on the original MSE1 transaction.
pub mod engine_response;
pub mod engine_wire;
/// Owner-thread MTP1 reservations for the private forwardAuth binding.
#[cfg(feature = "native-engine")]
pub mod provenance;
/// Strict MTP1 framing for the private forwardAuth provenance control channel.
/// See provenance for its private listener and reservation lifecycle.
#[cfg(feature = "native-engine")]
pub mod provenance_wire;

/// Integration mode of the template connector (`capabilities.json`).
pub const INTEGRATION_MODE: &str = "http-forwardauth-service";

/// Transaction-contract profiles of the template connector
/// (`capabilities.json`).
pub const CONTRACT_PROFILES: &[&str] = &["traefik-forwardauth", "traefik-native-uds"];
