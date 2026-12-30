// SPDX-License-Identifier: Apache-2.0
//! # modsecurity-core
//!
//! Rust port of the connector-neutral Common logic from `common/src` (C)
//! and of the ported parts of `common/runtime` ([`runtime`]),
//! with behavior preservation as the porting contract. Each module cites its
//! C origin and keeps the C semantics, including error-code tables, bounded
//! buffers and fail-closed parsing.
//!
//! The engine binding lives in `modsecurity-rs`; this crate links no native
//! library, so every module is unit-testable on its own. The few POSIX
//! calls that `std` lacks are confined to [`os`], which uses no `unsafe`.
//!
//! Port status is tracked in `RUST_MIGRATION_PLAN.local.md`.

#![deny(clippy::all)]
#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod adapter;
pub mod adapter_contract;
pub mod adapter_metadata;
pub mod artifact_layout;
pub mod block_statuses;
pub mod blocking;
pub mod body_policy;
pub mod build_contract;
pub mod capabilities;
pub mod capability_matrix;
pub mod config;
pub mod config_parser;
pub mod connector_manifest;
pub mod crs;
pub mod decision;
pub mod decision_action;
pub mod directive_adapter;
pub mod directive_spec;
pub mod directives;
pub mod dos_guard;
pub mod error;
pub mod event;
pub mod event_jsonl;
pub mod event_protocol;
pub mod flow_guard;
pub mod generic_mapper;
pub mod headers;
pub mod http_status;
pub mod integrity_event;
pub mod intervention;
pub mod json_escape;
pub mod late_intervention;
pub mod lifecycle_status;
pub mod limits;
pub mod log_sanitize;
pub mod logging;
pub mod memory;
pub mod modsecurity_engine;
pub mod native_result;
pub mod options;
pub mod origin;
pub mod origin_governance;
pub mod os;
pub mod path_policy;
pub mod phase;
pub mod phase_release;
pub mod profile_registry;
pub mod redaction;
pub mod request;
pub mod request_helpers;
pub mod request_mapper_contract;
pub mod resource_limits;
pub mod response;
pub mod response_helpers;
pub mod response_mapper_contract;
pub mod rule_error;
pub mod rule_event;
pub mod rule_id;
pub mod rule_load_stats;
pub mod rule_loader;
pub mod rule_merge;
pub mod runtime;
pub mod runtime_paths;
pub mod runtime_report;
pub mod status;
pub mod transaction_contract;
pub mod transaction_id;
pub mod transaction_state;

/// C buffer helpers shared by the ported writers (not a C module).
mod cbuf;
