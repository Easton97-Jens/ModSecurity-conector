//! # modsecurity-core
//!
//! Rust port of the connector-neutral Common logic from `common/src` (C),
//! with behavior preservation as the porting contract. Each module cites its
//! C origin and keeps the C semantics, including error-code tables, bounded
//! buffers and fail-closed parsing.
//!
//! The engine binding lives in `modsecurity-rs`; this crate is pure logic
//! with no native dependency, so every module is unit-testable on its own.
//!
//! Port status is tracked in `RUST_MIGRATION_PLAN.local.md`.

#![deny(clippy::all)]
#![warn(missing_docs)]

pub mod block_statuses;
pub mod error;
pub mod headers;
pub mod http_status;
pub mod json_escape;
pub mod log_sanitize;
pub mod origin;
pub mod path_policy;
pub mod redaction;
pub mod status;
pub mod transaction_id;
