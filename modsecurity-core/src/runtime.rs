// SPDX-License-Identifier: Apache-2.0
//! Ports of the connector runtime from `common/runtime` (C).
//!
//! Only the parts that need no native binding live here; the native
//! `Ops` implementation over `modsecurity-rs` belongs to the connector
//! crates. The runtime core (`msconnector_runtime.c`) is being ported in
//! parts ([`connector_runtime`]); MRC1 server connections/private listener
//! use its live companion leases. Request authorization shares that Runtime;
//! HTTP head parsing, TCP connection handling and bounded loopback admission are
//! present. Controller/CLI, worker scheduling and service/host adoption remain
//! migration work.

pub mod async_io;
pub mod connector_runtime;
pub mod http_authorization_service;
pub mod private_unix;
pub mod response_companion_client;
pub mod response_companion_protocol;
pub mod response_companion_transport;
mod socket_io;
