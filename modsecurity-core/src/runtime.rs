//! Ports of the connector runtime from `common/runtime` (C).
//!
//! Only the parts that need no native binding live here so far; the
//! runtime core (`msconnector_runtime.c`), the response-companion
//! transport and the HTTP authorization service follow.

pub mod response_companion_client;
pub mod response_companion_protocol;
