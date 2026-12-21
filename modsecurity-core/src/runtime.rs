// SPDX-License-Identifier: Apache-2.0
//! Ports of the connector runtime from `common/runtime` (C).
//!
//! Only the parts that need no native binding live here; the native
//! `Ops` implementation over `modsecurity-rs` belongs to the connector
//! crates. The runtime core (`msconnector_runtime.c`) is being ported in
//! parts ([`connector_runtime`]); the response-companion transport and the
//! HTTP authorization service follow.

pub mod connector_runtime;
pub mod response_companion_client;
pub mod response_companion_protocol;
