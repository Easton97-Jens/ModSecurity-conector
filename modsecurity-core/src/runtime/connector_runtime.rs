// SPDX-License-Identifier: Apache-2.0
//! Port of `common/runtime/msconnector_runtime.c` and
//! `common/runtime/msconnector_runtime.h`, the connector-neutral runtime
//! core, in parts (wave E2).
//!
//! Ported so far:
//! - E2a: [`private_directory_ancestors_are_safe`], the ownership and
//!   permission check of a private Unix-socket directory and its ancestors.
//! - E2b: the runtime configuration file ([`RuntimeConfig::load`]: C
//!   `runtime_defaults`, `load_runtime_config`, `parse_runtime_config_line`,
//!   the `assign_*_config_value` family and `validate_runtime_*`), its
//!   snapshot ([`RuntimeConfig::snapshot`],
//!   `msconnector_runtime_config_snapshot_get`) and the configuration
//!   getters of the runtime.
//! - E2c: the runtime lifecycle ([`Runtime::create`], `start_runtime`,
//!   `msconnector_runtime_destroy` as [`Drop`],
//!   [`Runtime::config_check`]), the event integration mode and the
//!   transaction profile.
//! - E2d1: the runtime transaction ([`RuntimeTransaction`], in
//!   `runtime_transaction.rs`) from its begin through the request body to
//!   finish, cleanup and snapshot, with its integrity-chained JSONL events.
//!   [`RuntimeOps`] adds the native request-body length and the
//!   `ProcessPartial` observation, which C reads from its native
//!   transaction.
//!
//! Mapping decisions:
//! - The C runtime owns its configuration strings in fixed buffers and
//!   points `msconnector_config` at them. [`RuntimeConfig`] owns `String`s
//!   and lends a [`Config`] through [`RuntimeConfig::config`]; the C buffer
//!   sizes stay as length limits with C's messages.
//! - C writes messages into a caller buffer of `error_len` bytes and may
//!   truncate them; here the whole message is returned as `Err(String)`.
//! - The getters take a runtime; C's `NULL`-runtime fallbacks are the
//!   public defaults ([`RESPONSE_COMPANION_CAPACITY`], …), except
//!   [`error_http_status`], where a missing runtime selects the generic
//!   mapping.
//! - C `validate_runtime_body_policy` rejects body modes outside the enum;
//!   [`BodyMode`] cannot hold one, so that check always passes.
//! - C `start_runtime` fills a callback table with the libModSecurity
//!   `native_*` functions. Here [`Runtime::create`] takes a factory for an
//!   [`Ops`] implementation that also loads rules ([`RuntimeOps`]); the
//!   implementation over `modsecurity-rs` lives in the connector crates.
//!   The rule-loading refusals keep C's messages and source.
//! - C's failures without a Rust counterpart are gone: a NULL output
//!   pointer, a failed allocation and a failed `pthread_mutex_init`. The
//!   event sink is a [`Mutex`]. Installing the file at creation, reading it
//!   and closing it still use a poisoned lock, because a panic cannot leave
//!   these steps half done; writing a
//!   transaction event fails on one, like C's failed `pthread_mutex_lock`
//!   (see `runtime_transaction.rs`).
//! - C keeps the event file line-buffered (`setvbuf(_IOLBF)`); the runtime
//!   keeps an unbuffered [`File`] and is to write each event as one whole
//!   line, so nothing is pending at close.
//! - The profile is copied instead of borrowed by pointer.
//!
//! Intended deviations from C (all fail closed):
//! - E2a: a path containing a NUL byte is unsafe (crate NUL policy; C would
//!   check the part before the NUL); the check is available on Linux only
//!   ([`os::SUPPORTED`]), while C also runs it on other POSIX systems.
//! - E2b: a configuration line containing a NUL byte fails like an overlong
//!   line ("configuration line is too long"), which is what C does for
//!   every line but the last (C would use the part of the last line before
//!   the NUL). A key or value that is not UTF-8 makes its line invalid
//!   ("invalid configuration line N"; C would store the bytes of a string
//!   value), while comments and blank lines may hold any bytes. A connector
//!   name or configuration path with a NUL byte is treated as missing.
//! - E2c: an integration mode with a NUL byte is refused (C would use the
//!   part before the NUL).

use std::fs::{self, File, Metadata};
use std::io::{self, BufRead, BufReader};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use crate::body_policy::{BodyMode, BodyPolicy};
use crate::config::{self, Config};
use crate::config_parser;
use crate::directive_adapter;
use crate::error::{self, Error, ErrorCode};
use crate::event_jsonl;
use crate::memory;
use crate::modsecurity_engine::{Engine, Ops};
use crate::options::{BoolOption, Phase4Mode};
use crate::os;
use crate::path_policy;
use crate::request_mapper_contract::{MapperRequirement, RequestMapperContract};
use crate::resource_limits::{self, ResourceLimits};
use crate::response_mapper_contract::ResponseMapperContract;
use crate::rule_loader::{Backend, RuleLoader};
use crate::transaction_contract::{self, Profile};

mod runtime_transaction;

pub use runtime_transaction::{
    valid_trusted_provenance_text, BodyProgress, CompanionRegistry, CompanionSession,
    CompanionStats, HostAction, ResponseHandle, RuntimeTransaction, TransactionSnapshot,
    TrustedProvenance, PROVENANCE_TEXT_SIZE,
};

/// `RUNTIME_PATH_SIZE`: the C path buffer, including its NUL.
pub const RUNTIME_PATH_SIZE: usize = 4096;

/// Group- or other-writable (`S_IWGRP | S_IWOTH`).
const GROUP_OR_OTHER_WRITABLE: u32 = 0o022;

/// The sticky bit (`S_ISVTX`).
const STICKY: u32 = 0o1000;

/// `msconnector_runtime_private_directory_ancestors_are_safe`: whether `path`
/// is a canonical absolute directory whose every ancestor protects it.
///
/// `path` must equal its `realpath` result and be a directory (not followed
/// if it is a symlink). Every ancestor up to `/` must be a directory owned by
/// the effective UID or by the trusted UID 0, because a foreign owner can
/// change permissions before replacing a child. A group- or other-writable
/// ancestor must also carry the sticky bit, and its child must be owned by
/// the effective UID, so another user of a shared directory cannot replace
/// the child. Any failure to inspect a component makes the path unsafe.
#[must_use]
pub fn private_directory_ancestors_are_safe(path: &str) -> bool {
    if !os::SUPPORTED
        || !path.starts_with('/')
        || path.len() >= RUNTIME_PATH_SIZE
        || path.contains('\0')
    {
        return false;
    }
    let Ok(canonical) = fs::canonicalize(path) else {
        return false;
    };
    if canonical.as_os_str().as_bytes() != path.as_bytes() {
        return false;
    }
    let Ok(mut child) = fs::symlink_metadata(path) else {
        return false;
    };
    if !child.is_dir() {
        return false;
    }
    // A canonical path has no `.`, `..`, empty or trailing components, so
    // `Path::parent` walks exactly the ancestors C reaches by cutting at the
    // last `/`.
    let mut current = Path::new(path);
    while let Some(parent) = current.parent() {
        let Ok(status) = fs::symlink_metadata(parent) else {
            return false;
        };
        if !ancestor_protects(&status, &child) {
            return false;
        }
        child = status;
        current = parent;
    }
    true
}

/// One step of the ancestor walk: `parent` is a trusted directory that keeps
/// `child` from being replaced by another user.
fn ancestor_protects(parent: &Metadata, child: &Metadata) -> bool {
    let euid = os::effective_uid();
    if !parent.is_dir() || (parent.uid() != euid && parent.uid() != 0) {
        return false;
    }
    let shared = parent.mode() & GROUP_OR_OTHER_WRITABLE != 0;
    !shared || (parent.mode() & STICKY != 0 && child.uid() == euid)
}

// ---------------------------------------------------------------------------
// E2b: runtime configuration
// ---------------------------------------------------------------------------

/// `RUNTIME_NAME_SIZE`: the connector-name buffer, including its NUL.
pub const RUNTIME_NAME_SIZE: usize = 64;
/// `RUNTIME_INLINE_RULE_SIZE`: the inline-rules buffer, including its NUL.
pub const RUNTIME_INLINE_RULE_SIZE: usize = 8192;
/// `RUNTIME_HEADER_NAME_SIZE`: the buffers of the remote-rules key, the
/// transaction id and the transaction-id header, including their NUL.
pub const RUNTIME_HEADER_NAME_SIZE: usize = 256;
/// `RUNTIME_CONFIG_LINE_SIZE`: the `fgets` buffer of one configuration
/// line, including its newline and NUL.
pub const RUNTIME_CONFIG_LINE_SIZE: usize = 12288;

/// `MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_CAPACITY`: default pending limit.
pub const RESPONSE_COMPANION_CAPACITY: usize = transaction_contract::CORRELATION_CAPACITY;
/// `MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_ACTIVE_CAPACITY`: default total
/// limit.
pub const RESPONSE_COMPANION_ACTIVE_CAPACITY: usize = 128;
/// `MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_MAX_CAPACITY`.
pub const RESPONSE_COMPANION_MAX_CAPACITY: usize = 1024;
/// `MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_DEFAULT_TTL_MS`.
pub const RESPONSE_COMPANION_DEFAULT_TTL_MS: u64 = 30_000;
/// `MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_MIN_TTL_MS`.
pub const RESPONSE_COMPANION_MIN_TTL_MS: u64 = 1_000;
/// `MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_MAX_TTL_MS`.
pub const RESPONSE_COMPANION_MAX_TTL_MS: u64 = 600_000;

/// The C default of the transaction-id header.
const DEFAULT_TRANSACTION_ID_HEADER: &str = "x-request-id";

/// The configuration strings the C runtime keeps in
/// `msconnector_runtime_owned_config`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct OwnedStrings {
    rules_inline: Option<String>,
    rules_file: Option<String>,
    rules_remote_key: Option<String>,
    rules_remote_url: Option<String>,
    transaction_id: Option<String>,
    transaction_id_header: String,
    event_path: Option<String>,
}

/// The response-companion limits of a runtime (C
/// `msconnector_runtime.response_companion`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompanionLimits {
    /// Unclaimed handoffs, `1..=total_limit`.
    pub pending_limit: usize,
    /// Pending plus claimed entries, `..=RESPONSE_COMPANION_MAX_CAPACITY`.
    pub total_limit: usize,
    /// Capability lifetime in milliseconds.
    pub ttl_ms: u64,
}

impl Default for CompanionLimits {
    fn default() -> Self {
        Self {
            pending_limit: RESPONSE_COMPANION_CAPACITY,
            total_limit: RESPONSE_COMPANION_ACTIVE_CAPACITY,
            ttl_ms: RESPONSE_COMPANION_DEFAULT_TTL_MS,
        }
    }
}

/// The configuration part of `struct msconnector_runtime`: connector name,
/// parsed settings, body policy, resource limits and response-companion
/// limits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeConfig {
    connector_name: String,
    /// The scalar fields of `msconnector_config`; its strings live in
    /// `owned` and are lent by [`RuntimeConfig::config`].
    settings: Config<'static>,
    owned: OwnedStrings,
    body_policy: BodyPolicy,
    limits: ResourceLimits,
    companion: CompanionLimits,
}

/// `msconnector_runtime_config_snapshot`: a payload-free copy of the parsed
/// and defaulted runtime values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeConfigSnapshot {
    /// Always `1`.
    pub schema_version: u32,
    /// `enabled=on`.
    pub enabled: bool,
    /// `use_error_log=on`.
    pub use_error_log: bool,
    /// Request body handling.
    pub request_body_mode: BodyMode,
    /// Response body handling.
    pub response_body_mode: BodyMode,
    /// Phase-4 policy.
    pub phase4_mode: Phase4Mode,
    /// Block status.
    pub default_block_status: i32,
    /// Error status.
    pub default_error_status: i32,
    /// Late-intervention budget in milliseconds (`0` disables it).
    pub late_intervention_timeout_ms: usize,
    /// Header count limit.
    pub max_header_count: usize,
    /// Header name limit.
    pub max_header_name_size: usize,
    /// Header value limit.
    pub max_header_value_size: usize,
    /// Total header bytes limit.
    pub max_total_header_bytes: usize,
    /// Event JSON limit.
    pub max_event_json_bytes: usize,
    /// Response-companion pending limit.
    pub response_companion_pending_limit: usize,
    /// Response-companion total limit.
    pub response_companion_total_limit: usize,
    /// Response-companion capability lifetime.
    pub response_companion_ttl_ms: u64,
}

impl RuntimeConfig {
    /// Build a native host configuration using the same bounded values and
    /// validation as the file parser. Values are owned; no host-pool borrow
    /// survives this call.
    ///
    /// # Errors
    /// Invalid connector identity, empty/NUL-bearing entries, unknown keys,
    /// invalid values, or a configuration rejected by the normal validator.
    pub fn from_pairs(connector_name: &str, values: &[(&str, &str)]) -> Result<Self, String> {
        if connector_name.is_empty() || connector_name.contains('\0') {
            return Err("connector name is required".to_owned());
        }
        let name = bounded_value(connector_name, RUNTIME_NAME_SIZE, "connector_name")?;
        let mut runtime = Self::defaults(name);
        for &(key, value) in values {
            if key.is_empty() || value.is_empty() || key.contains('\0') || value.contains('\0') {
                return Err("invalid configuration entry".to_owned());
            }
            runtime.assign(key, value)?;
        }
        config::apply_defaults(&mut runtime.settings);
        runtime.validate()?;
        Ok(runtime)
    }

    /// `runtime_defaults`: an unset configuration, buffered request bodies,
    /// no response bodies, the limit ceilings, the companion defaults and
    /// the `x-request-id` transaction-id header.
    fn defaults(connector_name: String) -> Self {
        Self {
            connector_name,
            settings: Config::default(),
            owned: OwnedStrings {
                transaction_id_header: DEFAULT_TRANSACTION_ID_HEADER.to_owned(),
                ..OwnedStrings::default()
            },
            body_policy: BodyPolicy {
                request_body_mode: BodyMode::Buffered,
                response_body_mode: BodyMode::None,
            },
            limits: ResourceLimits::new(),
            companion: CompanionLimits::default(),
        }
    }

    /// `load_runtime_config`: read `config_path` line by line, apply the
    /// defaults and validate the result.
    ///
    /// # Errors
    /// The C message of the first failure: a missing name or path, an
    /// overlong name, an unreadable file, an invalid line or a failed
    /// validation.
    pub fn load(connector_name: &str, config_path: &str) -> Result<Self, String> {
        if connector_name.is_empty()
            || config_path.is_empty()
            || connector_name.contains('\0')
            || config_path.contains('\0')
        {
            return Err("connector name and config path are required".to_owned());
        }
        let name = bounded_value(connector_name, RUNTIME_NAME_SIZE, "connector_name")?;
        let mut runtime = Self::defaults(name);
        let file = File::open(config_path)
            .map_err(|e| format!("cannot open config {config_path}: {}", strerror(&e)))?;
        let mut reader = BufReader::new(file);
        let mut line = Vec::with_capacity(RUNTIME_CONFIG_LINE_SIZE);
        let mut line_number: u64 = 0;
        loop {
            let at_end = read_config_chunk(&mut reader, &mut line)
                .map_err(|_| "failed while reading connector configuration".to_owned())?;
            if line.is_empty() {
                break;
            }
            line_number += 1;
            runtime.parse_line(&line, line_number, at_end)?;
        }
        config::apply_defaults(&mut runtime.settings);
        runtime.validate()?;
        Ok(runtime)
    }

    /// `parse_runtime_config_line`: one `fgets` chunk; `at_end` is C's
    /// `feof` after reading it.
    fn parse_line(&mut self, line: &[u8], line_number: u64, at_end: bool) -> Result<(), String> {
        let invalid = || format!("invalid configuration line {line_number}");
        if line.contains(&0) || (!line.contains(&b'\n') && !at_end) {
            return Err("configuration line is too long".to_owned());
        }
        let content = trim_c_space(line);
        if content.is_empty() || content[0] == b'#' {
            return Ok(());
        }
        let Some(separator) = content.iter().position(|&b| b == b'=') else {
            return Err(invalid());
        };
        let key = trim_c_space(&content[..separator]);
        let value = trim_c_space(&content[separator + 1..]);
        if key.is_empty() || value.is_empty() {
            return Err(invalid());
        }
        let (Ok(key), Ok(value)) = (std::str::from_utf8(key), std::str::from_utf8(value)) else {
            return Err(invalid());
        };
        self.assign(key, value)
    }

    /// `assign_config_value`: dispatch one key in C's order.
    fn assign(&mut self, key: &str, value: &str) -> Result<(), String> {
        if matches!(
            key,
            "request_body_limit" | "response_body_limit" | "body_limit_action"
        ) {
            return Err(format!(
                "unknown configuration key: {key} was removed; configure native \
                 SecRequestBodyLimit/SecRequestBodyLimitAction or \
                 SecResponseBodyLimit/SecResponseBodyLimitAction in engine rules"
            ));
        }
        self.assign_boolean(key, value)
            .or_else(|| self.assign_owned(key, value))
            .or_else(|| self.assign_body_mode(key, value))
            .or_else(|| self.assign_limit(key, value))
            .or_else(|| self.assign_special(key, value))
            .or_else(|| self.assign_response_companion(key, value))
            .unwrap_or_else(|| Err(format!("unknown configuration key: {key}")))
    }

    /// `assign_boolean_config_value`; `None` for another key.
    fn assign_boolean(&mut self, key: &str, value: &str) -> Option<Result<(), String>> {
        let (target, message) = match key {
            "enabled" => (&mut self.settings.enable, "invalid enabled value"),
            "use_error_log" => (
                &mut self.settings.use_error_log,
                "invalid use_error_log value",
            ),
            _ => return None,
        };
        Some(match config_parser::parse_bool(value) {
            Some(parsed) => {
                *target = parsed;
                Ok(())
            }
            None => Err(message.to_owned()),
        })
    }

    /// `assign_owned_config_value`; `None` for another key.
    fn assign_owned(&mut self, key: &str, value: &str) -> Option<Result<(), String>> {
        let owned = &mut self.owned;
        let (target, size) = match key {
            "rules_inline" => (&mut owned.rules_inline, RUNTIME_INLINE_RULE_SIZE),
            "rules_file" => (&mut owned.rules_file, RUNTIME_PATH_SIZE),
            "rules_remote_key" => (&mut owned.rules_remote_key, RUNTIME_HEADER_NAME_SIZE),
            "rules_remote_url" => (&mut owned.rules_remote_url, RUNTIME_PATH_SIZE),
            "transaction_id" => (&mut owned.transaction_id, RUNTIME_HEADER_NAME_SIZE),
            "transaction_id_header" => {
                return Some(
                    bounded_value(value, RUNTIME_HEADER_NAME_SIZE, key)
                        .map(|value| owned.transaction_id_header = value),
                );
            }
            "event_path" | "phase4_event_log" => (&mut owned.event_path, RUNTIME_PATH_SIZE),
            _ => return None,
        };
        Some(bounded_value(value, size, key).map(|value| *target = Some(value)))
    }

    /// `assign_body_mode_config_value`; `None` for another key.
    fn assign_body_mode(&mut self, key: &str, value: &str) -> Option<Result<(), String>> {
        let (target, message) = match key {
            "request_body_mode" => (
                &mut self.body_policy.request_body_mode,
                "request_body_mode must be none, buffered or streaming",
            ),
            "response_body_mode" => (
                &mut self.body_policy.response_body_mode,
                "response_body_mode must be none, buffered or streaming",
            ),
            _ => return None,
        };
        Some(match parse_body_mode(value) {
            Some(parsed) => {
                *target = parsed;
                Ok(())
            }
            None => Err(message.to_owned()),
        })
    }

    /// `assign_limit_config_value`; `None` for another key.
    fn assign_limit(&mut self, key: &str, value: &str) -> Option<Result<(), String>> {
        let limits = &mut self.limits;
        let (target, message) = match key {
            "max_header_count" => (
                &mut limits.max_header_count,
                "invalid max_header_count value",
            ),
            "max_header_name_size" => (
                &mut limits.max_header_name_size,
                "invalid max_header_name_size value",
            ),
            "max_header_value_size" => (
                &mut limits.max_header_value_size,
                "invalid max_header_value_size value",
            ),
            "max_total_header_bytes" => (
                &mut limits.max_total_header_bytes,
                "invalid max_total_header_bytes value",
            ),
            "max_event_json_bytes" => (
                &mut limits.max_event_json_bytes,
                "invalid max_event_json_bytes value",
            ),
            _ => return None,
        };
        // `msconnector_parse_size` already rejects 0, as C checks again.
        Some(match config_parser::parse_size(value) {
            Some(parsed) => {
                *target = parsed;
                Ok(())
            }
            None => Err(message.to_owned()),
        })
    }

    /// `assign_special_config_value`; `None` for another key.
    fn assign_special(&mut self, key: &str, value: &str) -> Option<Result<(), String>> {
        let settings = &mut self.settings;
        let result = match key {
            "phase4_mode" => config_parser::parse_phase4_mode(value)
                .map(|parsed| settings.phase4_mode = parsed)
                .ok_or("invalid phase4_mode value"),
            "late_intervention_timeout" => config_parser::parse_nonnegative_size(value)
                .map(|parsed| settings.late_intervention_timeout_ms = parsed)
                .ok_or("late_intervention_timeout must be a nonnegative millisecond value"),
            "default_block_status" => config_parser::parse_http_status(value)
                .map(|parsed| settings.default_block_status = parsed)
                .ok_or("invalid default_block_status value"),
            "default_error_status" => config_parser::parse_http_status(value)
                .map(|parsed| settings.default_error_status = parsed)
                .ok_or("invalid default_error_status value"),
            _ => return None,
        };
        Some(result.map_err(str::to_owned))
    }

    /// `assign_response_companion_config_value`; `None` for another key.
    fn assign_response_companion(&mut self, key: &str, value: &str) -> Option<Result<(), String>> {
        let companion = &mut self.companion;
        let parsed = config_parser::parse_size(value);
        let result = match key {
            "response_companion_pending_limit" => parsed
                .filter(|&limit| limit <= RESPONSE_COMPANION_MAX_CAPACITY)
                .map(|limit| companion.pending_limit = limit)
                .ok_or("response_companion_pending_limit must be between 1 and 1024"),
            "response_companion_total_limit" => parsed
                .filter(|&limit| limit <= RESPONSE_COMPANION_MAX_CAPACITY)
                .map(|limit| companion.total_limit = limit)
                .ok_or("response_companion_total_limit must be between 1 and 1024"),
            "response_companion_ttl" => parsed
                .and_then(|ttl| u64::try_from(ttl).ok())
                .filter(|ttl| {
                    (RESPONSE_COMPANION_MIN_TTL_MS..=RESPONSE_COMPANION_MAX_TTL_MS).contains(ttl)
                })
                .map(|ttl| companion.ttl_ms = ttl)
                .ok_or("response_companion_ttl must be between 1000 and 600000 milliseconds"),
            _ => return None,
        };
        Some(result.map_err(str::to_owned))
    }

    /// `validate_runtime_config`: the configuration, the limits, the body
    /// policy, the rule source, the event path and the directive table, in
    /// this order.
    fn validate(&self) -> Result<(), String> {
        config::validate(Some(&self.config())).map_err(str::to_owned)?;
        self.validate_limits()?;
        self.validate_rule_source()?;
        validate_event_path(self.owned.event_path.as_deref())?;
        directive_adapter::validate_all().map_err(str::to_owned)
    }

    /// `validate_runtime_limits`.
    fn validate_limits(&self) -> Result<(), String> {
        if !resource_limits::validate(Some(&self.limits)) {
            return Err("invalid resource limits".to_owned());
        }
        if self.limits.max_event_json_bytes > usize::MAX - 2 {
            return Err("max_event_json_bytes is too large".to_owned());
        }
        if self.companion.pending_limit > self.companion.total_limit {
            return Err("response_companion_pending_limit must not exceed \
                        response_companion_total_limit"
                .to_owned());
        }
        Ok(())
    }

    /// `validate_runtime_rule_source`.
    fn validate_rule_source(&self) -> Result<(), String> {
        let owned = &self.owned;
        if owned.rules_remote_key.is_some() || owned.rules_remote_url.is_some() {
            return Err("remote rule loading is disabled by security policy".to_owned());
        }
        if self.settings.enable == BoolOption::On
            && owned.rules_inline.is_none()
            && owned.rules_file.is_none()
        {
            return Err("enabled connector requires inline or file rules".to_owned());
        }
        Ok(())
    }

    /// The `msconnector_config` of this runtime, its strings borrowed from
    /// the runtime as in C.
    #[must_use]
    pub fn config(&self) -> Config<'_> {
        Config {
            rules_inline: self.owned.rules_inline.as_deref(),
            rules_file: self.owned.rules_file.as_deref(),
            rules_remote_key: self.owned.rules_remote_key.as_deref(),
            rules_remote_url: self.owned.rules_remote_url.as_deref(),
            transaction_id: self.owned.transaction_id.as_deref(),
            phase4_log_path: self.owned.event_path.as_deref(),
            ..self.settings
        }
    }

    /// Partition an unopened event destination for an independent process owner.
    ///
    /// Each process owns its own predecessor chain; sharing an append path does
    /// not coordinate that chain. The suffix is appended to the operator path,
    /// and all ordinary destination validation and private-file checks remain.
    /// An absent or empty event destination stays disabled.
    ///
    /// # Errors
    /// An unsafe partition identifier or resulting runtime configuration.
    pub fn with_event_partition(mut self, partition: &str) -> Result<Self, String> {
        if partition.is_empty()
            || partition.len() > 32
            || !partition
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        {
            return Err("event partition requires 1..=32 ASCII identifier bytes".to_owned());
        }
        if let Some(path) = self
            .owned
            .event_path
            .as_mut()
            .filter(|path| !path.is_empty())
        {
            path.push_str(".worker-");
            path.push_str(partition);
        }
        self.validate()?;
        Ok(self)
    }

    /// The connector name given to [`RuntimeConfig::load`].
    #[must_use]
    pub fn connector_name(&self) -> &str {
        &self.connector_name
    }

    /// The `transaction_id_header` value (default `x-request-id`).
    #[must_use]
    pub fn transaction_id_header(&self) -> &str {
        &self.owned.transaction_id_header
    }

    /// The parsed body policy.
    #[must_use]
    pub const fn body_policy(&self) -> BodyPolicy {
        self.body_policy
    }

    /// The parsed resource limits.
    #[must_use]
    pub const fn limits(&self) -> ResourceLimits {
        self.limits
    }

    /// The parsed response-companion limits.
    #[must_use]
    pub const fn companion_limits(&self) -> CompanionLimits {
        self.companion
    }

    /// `msconnector_runtime_config_snapshot_get`.
    #[must_use]
    pub const fn snapshot(&self) -> RuntimeConfigSnapshot {
        RuntimeConfigSnapshot {
            schema_version: 1,
            enabled: matches!(self.settings.enable, BoolOption::On),
            use_error_log: matches!(self.settings.use_error_log, BoolOption::On),
            request_body_mode: self.body_policy.request_body_mode,
            response_body_mode: self.body_policy.response_body_mode,
            phase4_mode: self.settings.phase4_mode,
            default_block_status: self.settings.default_block_status,
            default_error_status: self.settings.default_error_status,
            late_intervention_timeout_ms: self.settings.late_intervention_timeout_ms,
            max_header_count: self.limits.max_header_count,
            max_header_name_size: self.limits.max_header_name_size,
            max_header_value_size: self.limits.max_header_value_size,
            max_total_header_bytes: self.limits.max_total_header_bytes,
            max_event_json_bytes: self.limits.max_event_json_bytes,
            response_companion_pending_limit: self.companion.pending_limit,
            response_companion_total_limit: self.companion.total_limit,
            response_companion_ttl_ms: self.companion.ttl_ms,
        }
    }

    /// `msconnector_runtime_request_contract`: the default contract with
    /// this runtime's header count limit; the request body is unsupported
    /// in body mode `none`, otherwise optional.
    #[must_use]
    pub const fn request_contract(&self) -> RequestMapperContract {
        let mut contract = RequestMapperContract::new();
        contract.max_header_count = self.limits.max_header_count;
        contract.request_body = body_requirement(self.body_policy.request_body_mode);
        contract
    }

    /// `msconnector_runtime_response_contract`: as
    /// [`RuntimeConfig::request_contract`] for the response.
    #[must_use]
    pub const fn response_contract(&self) -> ResponseMapperContract {
        let mut contract = ResponseMapperContract::new();
        contract.max_header_count = self.limits.max_header_count;
        contract.response_body = body_requirement(self.body_policy.response_body_mode);
        contract
    }

    /// `msconnector_runtime_request_body_mode`.
    #[must_use]
    pub const fn request_body_mode(&self) -> BodyMode {
        self.body_policy.request_body_mode
    }

    /// `msconnector_runtime_response_body_mode`.
    #[must_use]
    pub const fn response_body_mode(&self) -> BodyMode {
        self.body_policy.response_body_mode
    }

    /// `msconnector_runtime_phase4_mode`.
    #[must_use]
    pub const fn phase4_mode(&self) -> Phase4Mode {
        self.settings.phase4_mode
    }

    /// `msconnector_runtime_total_header_limit`.
    #[must_use]
    pub const fn total_header_limit(&self) -> usize {
        self.limits.max_total_header_bytes
    }

    /// `msconnector_runtime_header_count_limit`.
    #[must_use]
    pub const fn header_count_limit(&self) -> usize {
        self.limits.max_header_count
    }

    /// `msconnector_runtime_error_log_enabled`.
    #[must_use]
    pub const fn error_log_enabled(&self) -> bool {
        matches!(self.settings.use_error_log, BoolOption::On)
    }

    /// `msconnector_runtime_late_intervention_timeout_ms`: the parsed
    /// budget; `0` disables it. The runtime owns no timer.
    #[must_use]
    pub const fn late_intervention_timeout_ms(&self) -> usize {
        self.settings.late_intervention_timeout_ms
    }

    /// `msconnector_runtime_response_companion_pending_limit`.
    #[must_use]
    pub const fn response_companion_pending_limit(&self) -> usize {
        self.companion.pending_limit
    }

    /// `msconnector_runtime_response_companion_total_limit`.
    #[must_use]
    pub const fn response_companion_total_limit(&self) -> usize {
        self.companion.total_limit
    }

    /// `msconnector_runtime_response_companion_ttl_ms`.
    #[must_use]
    pub const fn response_companion_ttl_ms(&self) -> u64 {
        self.companion.ttl_ms
    }
}

/// `msconnector_runtime_error_http_status`: configuration, rule, host,
/// engine, I/O and internal failures use the runtime's
/// `default_error_status`; every other code, and every code without a
/// runtime, uses [`error::http_status`].
#[must_use]
pub fn error_http_status(runtime: Option<&RuntimeConfig>, code: ErrorCode) -> i32 {
    match (runtime, code) {
        (
            Some(runtime),
            ErrorCode::InvalidConfig
            | ErrorCode::RuleParseFailed
            | ErrorCode::RuleLoadFailed
            | ErrorCode::HostApiFailure
            | ErrorCode::ModsecurityFailure
            | ErrorCode::Io
            | ErrorCode::Internal,
        ) => runtime.settings.default_error_status,
        _ => error::http_status(code),
    }
}

impl Drop for RuntimeConfig {
    /// C `msconnector_runtime_destroy` zeroes the whole runtime before
    /// freeing it; the owned strings (rules, remote key, paths) are wiped
    /// here, also when loading fails.
    fn drop(&mut self) {
        wipe(&mut self.connector_name);
        let owned = &mut self.owned;
        for value in [
            &mut owned.rules_inline,
            &mut owned.rules_file,
            &mut owned.rules_remote_key,
            &mut owned.rules_remote_url,
            &mut owned.transaction_id,
            &mut owned.event_path,
        ]
        .into_iter()
        .flatten()
        {
            wipe(value);
        }
        wipe(&mut owned.transaction_id_header);
    }
}

/// Overwrite the whole allocation of `value` with zeros and leave it empty.
fn wipe(value: &mut String) {
    let mut bytes = std::mem::take(value).into_bytes();
    bytes.resize(bytes.capacity(), 0);
    memory::secure_zero(&mut bytes);
}

// ---------------------------------------------------------------------------
// E2c: runtime lifecycle
// ---------------------------------------------------------------------------

/// `RUNTIME_INTEGRATION_MODE_SIZE`: the integration-mode buffer, including
/// its NUL.
pub const RUNTIME_INTEGRATION_MODE_SIZE: usize = 64;

/// The source C reports for the rule-loading callbacks.
const NATIVE_SOURCE: &str = "libmodsecurity";

/// The native engine of a [`Runtime`]: the engine callbacks ([`Ops`]) plus
/// the rule-loading callbacks C passes to its rule loader
/// (`rules_add_inline`, `rules_add_file`).
///
/// The implementation over `modsecurity-rs` belongs to the connector crates;
/// it sets the connector name (`msc_set_connector_info`) in [`Ops::init`].
pub trait RuntimeOps: Ops {
    /// C `rules_add_inline` (`msc_rules_add`): whether the engine accepted
    /// `rules`. The runtime reports a refusal as
    /// [`ErrorCode::RuleParseFailed`].
    fn rules_add_inline(&self, rules_set: &mut Self::RulesSet, rules: &str) -> bool;

    /// C `rules_add_file` (`msc_rules_add_file`): whether the engine loaded
    /// the rules in `path`. The runtime reports a refusal as
    /// [`ErrorCode::RuleLoadFailed`].
    fn rules_add_file(&self, rules_set: &mut Self::RulesSet, path: &str) -> bool;

    /// C `msc_get_request_body_length`: the request-body bytes the native
    /// transaction retained so far.
    fn request_body_length(&self, transaction: &Self::Transaction<'_>) -> usize;

    /// C `msconnector_native_transaction.request_partial_observed`: the
    /// engine accepted only part of an appended request body (its
    /// `ProcessPartial` limit action).
    fn request_partial_observed(&self, transaction: &Self::Transaction<'_>) -> bool;
}

/// C `msconnector_rule_loader_backend` of `start_runtime`: loads into the
/// engine's rule set.
struct EngineRules<'a, O: RuntimeOps> {
    ops: &'a O,
    rules_set: &'a mut O::RulesSet,
}

impl<O: RuntimeOps> Backend for EngineRules<'_, O> {
    fn add_inline(&mut self, rules: &str) -> Result<(), Error> {
        if self.ops.rules_add_inline(self.rules_set, rules) {
            return Ok(());
        }
        Err(Error::with(
            ErrorCode::RuleParseFailed,
            "libmodsecurity rejected inline rules",
            NATIVE_SOURCE,
        ))
    }

    fn add_file(&mut self, path: &str) -> Result<(), Error> {
        if self.ops.rules_add_file(self.rules_set, path) {
            return Ok(());
        }
        Err(Error::with(
            ErrorCode::RuleLoadFailed,
            "libmodsecurity rejected rules file",
            NATIVE_SOURCE,
        ))
    }
}

/// The shared event sink (C `event_file` and `previous_event_hash`,
/// serialized by `event_lock`).
#[derive(Debug, Default)]
struct EventSink {
    file: Option<File>,
    /// The integrity hash of the last written event (`0` before the first).
    previous_event_hash: u64,
}

impl Drop for EventSink {
    fn drop(&mut self) {
        if let Some(file) = self.file.take() {
            if let Err(error) = os::close(file) {
                eprintln!(
                    "msconnector warning: closing the event log failed: {}",
                    strerror(&error)
                );
            }
        }
    }
}

/// A validated event destination prepared before a native host drops privileges.
/// Clones retain the same descriptor, mutex and predecessor chain. This handle
/// contains no engine or transaction and cannot change its destination.
#[derive(Clone, Debug)]
pub struct PreparedEvents {
    connector: String,
    path: Option<String>,
    sink: Arc<Mutex<EventSink>>,
}

impl PreparedEvents {
    /// Validate the complete configuration and open its private event file only
    /// when enabled. Uses the ordinary ownership/mode/no-symlink checks.
    ///
    /// # Errors
    /// Configuration validation or private file opening failed.
    pub fn open(configuration: &RuntimeConfig) -> Result<Self, String> {
        configuration.validate()?;
        let mut sink = EventSink::default();
        if configuration.settings.enable == BoolOption::On {
            if let Some(path) = configuration
                .owned
                .event_path
                .as_deref()
                .filter(|path| !path.is_empty())
            {
                sink.file = Some(event_jsonl::open_private_event_file(path).map_err(|error| {
                    format!("cannot open event_path {path}: {}", strerror(&error))
                })?);
            }
        }
        Ok(Self {
            connector: configuration.connector_name.clone(),
            path: configuration.owned.event_path.clone(),
            sink: Arc::new(Mutex::new(sink)),
        })
    }

    fn validate_for(&self, configuration: &RuntimeConfig) -> Result<(), String> {
        if self.connector != configuration.connector_name
            || self.path != configuration.owned.event_path
        {
            return Err("prepared events do not match the runtime destination".into());
        }
        let sink = self
            .sink
            .lock()
            .map_err(|_| "prepared event synchronization failed".to_owned())?;
        if configuration.settings.enable == BoolOption::On
            && configuration
                .owned
                .event_path
                .as_deref()
                .is_some_and(|path| !path.is_empty())
            && sink.file.is_none()
        {
            return Err("enabled runtime requires an opened prepared event file".into());
        }
        Ok(())
    }
}

/// `struct msconnector_runtime`: the loaded configuration, the started
/// engine with its rules, the event sink and the per-process transaction
/// counter.
///
/// Dropping the runtime is `msconnector_runtime_destroy`: the engine is
/// cleaned up, then the event file is closed (a failed close is reported on
/// standard error, as C does), and the configuration strings are wiped.
pub struct Runtime<O: RuntimeOps> {
    configuration: RuntimeConfig,
    integration_mode: String,
    profile: Option<Profile<'static>>,
    /// `None` for a disabled connector: C never starts an engine for it.
    engine: Option<Engine<O>>,
    events: Arc<Mutex<EventSink>>,
    transaction_counter: AtomicU64,
}

impl<O: RuntimeOps> Runtime<O> {
    /// `msconnector_runtime_create`: load the configuration and, for an
    /// enabled connector, start the engine built by `make_ops`, create its
    /// rule set, load the configured rules and open the event file.
    ///
    /// `make_ops` is called only for an enabled connector and gets the
    /// loaded configuration (C's native callbacks read the runtime).
    ///
    /// # Errors
    /// The C message of the first failure: the configuration
    /// ([`RuntimeConfig::load`]), the engine start or rule-set creation
    /// (the callback's message, "unknown error" without one), the rule
    /// loader, or "cannot open event_path {path}: {reason}".
    pub fn create<F>(connector_name: &str, config_path: &str, make_ops: F) -> Result<Self, String>
    where
        F: FnOnce(&RuntimeConfig) -> O,
    {
        let configuration = RuntimeConfig::load(connector_name, config_path)?;
        Self::from_configuration(configuration, make_ops)
    }

    /// Start a runtime from an already validated, owned native-host config.
    ///
    /// # Errors
    /// Engine initialization, rule loading or event-file setup failed, as for
    /// [`Self::create`]. The configuration is revalidated before startup.
    pub fn from_configuration<F>(configuration: RuntimeConfig, make_ops: F) -> Result<Self, String>
    where
        F: FnOnce(&RuntimeConfig) -> O,
    {
        let mut runtime =
            Self::start_with_rules(configuration, make_ops, |ops, rules_set, configuration| {
                RuleLoader::new(EngineRules { ops, rules_set })
                    .load_config(Some(&configuration.config()))
                    .map_err(|error| error_text(&error))
            })?;
        // Preserve the ordinary startup order: do not touch the event path
        // until engine initialization and configured rule loading succeeded.
        if runtime.configuration.settings.enable == BoolOption::On {
            runtime.events = PreparedEvents::open(&runtime.configuration)?.sink;
        }
        Ok(runtime)
    }

    /// Start a native scope using caller-prepared rules and an already opened
    /// event destination. The loader populates a newly owned ruleset; it does
    /// not borrow request data or transfer native handles between threads.
    /// Disabled configurations invoke neither the factory nor the loader and
    /// do not attach the event descriptor.
    ///
    /// # Errors
    /// Invalid configuration, destination mismatch/missing file, engine/ruleset
    /// initialization, or the supplied loader failed. No event path is reopened.
    pub fn from_prepared_rules<F, L>(
        configuration: RuntimeConfig,
        make_ops: F,
        load_rules: L,
        events: &PreparedEvents,
    ) -> Result<Self, String>
    where
        F: FnOnce(&RuntimeConfig) -> O,
        L: FnOnce(&O, &mut O::RulesSet, &RuntimeConfig) -> Result<(), String>,
    {
        configuration.validate()?;
        events.validate_for(&configuration)?;
        let mut runtime = Self::start_with_rules(configuration, make_ops, load_rules)?;
        if runtime.configuration.settings.enable == BoolOption::On {
            runtime.events = Arc::clone(&events.sink);
        }
        Ok(runtime)
    }

    fn start_with_rules<F, L>(
        configuration: RuntimeConfig,
        make_ops: F,
        load_rules: L,
    ) -> Result<Self, String>
    where
        F: FnOnce(&RuntimeConfig) -> O,
        L: FnOnce(&O, &mut O::RulesSet, &RuntimeConfig) -> Result<(), String>,
    {
        configuration.validate()?;
        let mut runtime = Self {
            configuration,
            integration_mode: String::new(),
            profile: None,
            engine: None,
            events: Arc::new(Mutex::new(EventSink::default())),
            transaction_counter: AtomicU64::new(0),
        };
        if runtime.configuration.settings.enable != BoolOption::On {
            return Ok(runtime);
        }
        // From here on a failure drops `runtime`, which cleans up whatever
        // was started, as C's `msconnector_runtime_destroy` does.
        let ops = make_ops(&runtime.configuration);
        let engine = runtime.engine.insert(Engine::new(ops));
        let mut error = Error::new(ErrorCode::None);
        if !engine.start(Some(&mut error)) || !engine.create_rules(Some(&mut error)) {
            return Err(error_text(&error));
        }
        let (ops, Some(rules_set)) = engine.ops_and_rules_set_mut() else {
            return Err("engine rules are not initialized".to_owned());
        };
        load_rules(ops, rules_set, &runtime.configuration)?;
        Ok(runtime)
    }

    /// `msconnector_runtime_config_check`: whether [`Runtime::create`]
    /// succeeds; the runtime is destroyed again at once.
    ///
    /// # Errors
    /// The error of [`Runtime::create`].
    pub fn config_check<F>(
        connector_name: &str,
        config_path: &str,
        make_ops: F,
    ) -> Result<(), String>
    where
        F: FnOnce(&RuntimeConfig) -> O,
    {
        Self::create(connector_name, config_path, make_ops).map(drop)
    }

    /// `msconnector_runtime_set_event_integration_mode`: set the
    /// integration mode written into events. Refused once a transaction has
    /// begun, and for an empty mode, a mode of
    /// [`RUNTIME_INTEGRATION_MODE_SIZE`] bytes or more, or one with a NUL
    /// byte.
    pub fn set_event_integration_mode(&mut self, integration_mode: &str) -> bool {
        if self.transaction_counter.load(Ordering::Relaxed) != 0
            || integration_mode.is_empty()
            || integration_mode.len() >= RUNTIME_INTEGRATION_MODE_SIZE
            || integration_mode.contains('\0')
        {
            return false;
        }
        integration_mode.clone_into(&mut self.integration_mode);
        true
    }

    /// `msconnector_runtime_set_transaction_profile`: set the adapter route
    /// profile of later transactions. Refused once a transaction has begun,
    /// for profile id `0`, without connector or host-adapter id, without
    /// direct phases, and in strict phase-4 mode without a strict
    /// post-commit action.
    pub fn set_transaction_profile(&mut self, profile: Profile<'static>) -> bool {
        if self.transaction_counter.load(Ordering::Relaxed) != 0
            || profile.profile_id == 0
            || profile.connector_id.is_none()
            || profile.host_adapter_id.is_none()
            || profile.direct_phase_mask == 0
            || (self.configuration.settings.phase4_mode == Phase4Mode::Strict
                && profile.strict_post_commit_action == 0)
        {
            return false;
        }
        self.profile = Some(profile);
        true
    }

    /// The loaded configuration and its getters.
    #[must_use]
    pub const fn configuration(&self) -> &RuntimeConfig {
        &self.configuration
    }

    /// The event integration mode; empty until set.
    #[must_use]
    pub fn integration_mode(&self) -> &str {
        &self.integration_mode
    }

    /// The transaction profile, if one was set.
    #[must_use]
    pub const fn profile(&self) -> Option<&Profile<'static>> {
        self.profile.as_ref()
    }

    /// The started engine; `None` for a disabled connector.
    #[must_use]
    pub const fn engine(&self) -> Option<&Engine<O>> {
        self.engine.as_ref()
    }

    /// Whether an event file is open (`event_path` was set and the
    /// connector is enabled).
    #[must_use]
    pub fn has_event_file(&self) -> bool {
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .file
            .is_some()
    }

    /// Retain this runtime's validated event destination and integrity chain
    /// for another native scope without reopening its private file.
    #[must_use]
    pub fn prepared_events(&self) -> PreparedEvents {
        PreparedEvents {
            connector: self.configuration.connector_name.clone(),
            path: self.configuration.owned.event_path.clone(),
            sink: Arc::clone(&self.events),
        }
    }
}

impl<O: RuntimeOps> Drop for Runtime<O> {
    fn drop(&mut self) {
        if let Some(engine) = self.engine.as_mut() {
            engine.cleanup();
        }
        // The last runtime/prepared handle closes its event destination.
    }
}

/// C `set_text_error(…, common_error.message)`.
fn error_text(error: &Error) -> String {
    error
        .message
        .clone()
        .unwrap_or_else(|| "unknown error".to_owned())
}

/// The mapper requirement of a body mode: unsupported for `none`.
const fn body_requirement(mode: BodyMode) -> MapperRequirement {
    match mode {
        BodyMode::None => MapperRequirement::Unsupported,
        BodyMode::Buffered | BodyMode::Streaming => MapperRequirement::Optional,
    }
}

/// `copy_config_value`: an owned copy of `value` if it fits a C buffer of
/// `size` bytes.
fn bounded_value(value: &str, size: usize, key: &str) -> Result<String, String> {
    if value.len() >= size {
        return Err(format!("configuration value too long: {key}"));
    }
    Ok(value.to_owned())
}

/// `parse_body_mode`.
fn parse_body_mode(value: &str) -> Option<BodyMode> {
    match value {
        "none" => Some(BodyMode::None),
        "buffered" => Some(BodyMode::Buffered),
        "streaming" => Some(BodyMode::Streaming),
        _ => None,
    }
}

/// C `isspace` in the C locale: space, `\t`, `\n`, `\v`, `\f`, `\r`.
const fn is_c_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// `trim_left` and `trim_right` together.
fn trim_c_space(bytes: &[u8]) -> &[u8] {
    let start = bytes
        .iter()
        .position(|&b| !is_c_space(b))
        .unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|&b| !is_c_space(b))
        .map_or(start, |end| end + 1);
    &bytes[start..end]
}

/// One `fgets(line, RUNTIME_CONFIG_LINE_SIZE, file)`: up to and including
/// the next newline, at most `RUNTIME_CONFIG_LINE_SIZE - 1` bytes. Returns
/// C's `feof`: whether the end of the file was reached while reading. An
/// empty `line` means `fgets` returned `NULL`.
fn read_config_chunk(reader: &mut impl BufRead, line: &mut Vec<u8>) -> io::Result<bool> {
    let capacity = RUNTIME_CONFIG_LINE_SIZE - 1;
    line.clear();
    while line.len() < capacity {
        let available = match reader.fill_buf() {
            Ok(available) => available,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        if available.is_empty() {
            return Ok(true);
        }
        let room = &available[..available.len().min(capacity - line.len())];
        if let Some(newline) = room.iter().position(|&b| b == b'\n') {
            line.extend_from_slice(&room[..=newline]);
            reader.consume(newline + 1);
            return Ok(false);
        }
        let taken = room.len();
        line.extend_from_slice(room);
        reader.consume(taken);
    }
    Ok(false)
}

/// `strerror(errno)` for an I/O error: the text without Rust's
/// "(os error N)" suffix. The errors [`event_jsonl`] creates itself carry
/// no `errno`; they get the glibc text of the `errno` C sets for them
/// (`EINVAL`, `EACCES`, `ENOTSUP`).
fn strerror(error: &io::Error) -> String {
    if error.raw_os_error().is_none() {
        let text = match error.kind() {
            io::ErrorKind::InvalidInput => Some("Invalid argument"),
            io::ErrorKind::PermissionDenied => Some("Permission denied"),
            io::ErrorKind::Unsupported => Some("Operation not supported"),
            _ => None,
        };
        if let Some(text) = text {
            return text.to_owned();
        }
    }
    let text = error.to_string();
    match text.rsplit_once(" (os error ") {
        Some((message, _)) => message.to_owned(),
        None => text,
    }
}

/// `validate_runtime_event_path`: a set path is shorter than
/// [`RUNTIME_PATH_SIZE`], has no trailing `/`, control character,
/// backslash or empty segment, and no `.` or `..` segment.
fn validate_event_path(path: Option<&str>) -> Result<(), String> {
    let Some(path) = path.filter(|path| !path.is_empty()) else {
        return Ok(());
    };
    let bytes = path.as_bytes();
    if bytes.len() >= RUNTIME_PATH_SIZE || bytes.ends_with(b"/") {
        return Err("event_path must be a normalized path".to_owned());
    }
    let unsafe_byte = bytes.iter().enumerate().any(|(index, &byte)| {
        byte.is_ascii_control()
            || byte == b'\\'
            || (byte == b'/' && bytes.get(index + 1).is_none_or(|&next| next == b'/'))
    });
    if unsafe_byte {
        return Err("event_path contains an unsafe path character".to_owned());
    }
    if path_policy::has_parent_reference(Some(path))
        || path.contains("/./")
        || path.starts_with("./")
        || path.ends_with("/.")
        || path == "."
        || path == ".."
    {
        return Err("event_path must not contain a parent or dot segment".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_paths_are_unsafe() {
        let long = format!("/{}", "a".repeat(RUNTIME_PATH_SIZE));
        for path in ["", "relative", "./x", "/\0", long.as_str()] {
            assert!(!private_directory_ancestors_are_safe(path), "{path:?}");
        }
    }

    mod config_file {
        use super::*;
        use std::io::Write;
        use std::path::PathBuf;
        use std::sync::atomic::{AtomicUsize, Ordering};

        /// A configuration file in the temporary directory, removed on drop.
        struct ConfigFile(PathBuf);

        impl ConfigFile {
            fn new(content: &[u8]) -> Self {
                static NEXT: AtomicUsize = AtomicUsize::new(0);
                let path = std::env::temp_dir().join(format!(
                    "msc-runtime-config-{}-{}.conf",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                let mut file = File::create(&path).expect("create config");
                file.write_all(content).expect("write config");
                Self(path)
            }

            fn path(&self) -> &str {
                self.0.to_str().expect("UTF-8 path")
            }
        }

        impl Drop for ConfigFile {
            fn drop(&mut self) {
                if let Err(error) = fs::remove_file(&self.0) {
                    eprintln!("cannot remove {}: {error}", self.0.display());
                }
            }
        }

        fn load(content: &[u8]) -> Result<RuntimeConfig, String> {
            let file = ConfigFile::new(content);
            RuntimeConfig::load("test", file.path())
        }

        #[test]
        fn native_owned_values_match_the_file_parser_and_outlive_inputs() {
            let pairs = vec![
                ("enabled".to_owned(), "on".to_owned()),
                ("rules_inline".to_owned(), "SecRuleEngine On".to_owned()),
                ("request_body_mode".to_owned(), "streaming".to_owned()),
                ("response_body_mode".to_owned(), "streaming".to_owned()),
                ("phase4_mode".to_owned(), "safe".to_owned()),
                ("transaction_id".to_owned(), "native-host-id".to_owned()),
            ];
            let native = RuntimeConfig::from_pairs(
                "test",
                &pairs
                    .iter()
                    .map(|(key, value)| (key.as_str(), value.as_str()))
                    .collect::<Vec<_>>(),
            )
            .unwrap();
            let text = pairs
                .iter()
                .map(|(key, value)| format!("{key}={value}\n"))
                .collect::<String>();
            drop(pairs);
            assert_eq!(native, load(text.as_bytes()).unwrap());
            assert_eq!(native.config().transaction_id, Some("native-host-id"));
        }

        #[test]
        fn native_values_cannot_skip_file_parser_guards() {
            for entries in [
                vec![("enabled", "on")],
                vec![("rules_remote_url", "https://example.invalid/rules")],
                vec![("unknown", "on")],
                vec![("enabled", "")],
                vec![("enabled", "on\0off")],
                vec![("enabled\0", "off")],
            ] {
                assert!(RuntimeConfig::from_pairs("test", &entries).is_err());
            }
            assert!(RuntimeConfig::from_pairs("", &[]).is_err());
            assert!(RuntimeConfig::from_pairs("test\0other", &[]).is_err());
        }

        fn error(content: &[u8]) -> String {
            load(content).expect_err("configuration must be rejected")
        }

        #[test]
        fn an_empty_file_yields_the_defaults() {
            let runtime = load(b"").expect("defaults");
            let snapshot = runtime.snapshot();
            assert_eq!(snapshot.schema_version, 1);
            assert!(!snapshot.enabled);
            assert!(snapshot.use_error_log);
            assert_eq!(snapshot.request_body_mode, BodyMode::Buffered);
            assert_eq!(snapshot.response_body_mode, BodyMode::None);
            assert_eq!(snapshot.phase4_mode, Phase4Mode::Off);
            assert_eq!(snapshot.default_block_status, 403);
            assert_eq!(snapshot.default_error_status, 500);
            assert_eq!(snapshot.late_intervention_timeout_ms, 0);
            assert_eq!(runtime.limits(), ResourceLimits::new());
            assert_eq!(snapshot.response_companion_pending_limit, 64);
            assert_eq!(snapshot.response_companion_total_limit, 128);
            assert_eq!(snapshot.response_companion_ttl_ms, 30_000);
            assert_eq!(runtime.transaction_id_header(), "x-request-id");
            assert_eq!(runtime.connector_name(), "test");
            assert_eq!(runtime.config().unsupported_status, 501);
        }

        #[test]
        fn every_key_is_applied() {
            let runtime = load(
                b"# comment\n\
                  \t enabled = on \r\n\
                  use_error_log=off\n\
                  rules_inline=SecRuleEngine On\n\
                  rules_file=/etc/rules.conf\n\
                  transaction_id=tx-1\n\
                  transaction_id_header=x-trace\n\
                  phase4_event_log=/var/log/a.jsonl\n\
                  event_path=/var/log/events.jsonl\n\
                  request_body_mode=streaming\n\
                  response_body_mode=buffered\n\
                  max_header_count=10\n\
                  max_header_name_size=20\n\
                  max_header_value_size=30\n\
                  max_total_header_bytes=40\n\
                  max_event_json_bytes=50\n\
                  phase4_mode=strict\n\
                  late_intervention_timeout=0\n\
                  default_block_status=429\n\
                  default_error_status=503\n\
                  response_companion_pending_limit=7\n\
                  response_companion_total_limit=9\n\
                  response_companion_ttl=1000",
            )
            .expect("valid configuration");
            let config = runtime.config();
            assert_eq!(config.enable, BoolOption::On);
            assert!(!runtime.error_log_enabled());
            assert_eq!(config.rules_inline, Some("SecRuleEngine On"));
            assert_eq!(config.rules_file, Some("/etc/rules.conf"));
            assert_eq!(config.transaction_id, Some("tx-1"));
            assert_eq!(runtime.transaction_id_header(), "x-trace");
            // The later of the two aliases wins.
            assert_eq!(config.phase4_log_path, Some("/var/log/events.jsonl"));
            assert_eq!(runtime.request_body_mode(), BodyMode::Streaming);
            assert_eq!(runtime.response_body_mode(), BodyMode::Buffered);
            assert_eq!(runtime.header_count_limit(), 10);
            assert_eq!(runtime.limits().max_header_name_size, 20);
            assert_eq!(runtime.limits().max_header_value_size, 30);
            assert_eq!(runtime.total_header_limit(), 40);
            assert_eq!(runtime.limits().max_event_json_bytes, 50);
            assert_eq!(runtime.phase4_mode(), Phase4Mode::Strict);
            assert_eq!(runtime.late_intervention_timeout_ms(), 0);
            assert_eq!(config.default_block_status, 429);
            assert_eq!(config.default_error_status, 503);
            assert_eq!(runtime.response_companion_pending_limit(), 7);
            assert_eq!(runtime.response_companion_total_limit(), 9);
            assert_eq!(runtime.response_companion_ttl_ms(), 1000);

            let request = runtime.request_contract();
            assert_eq!(request.max_header_count, 10);
            assert_eq!(request.request_body, MapperRequirement::Optional);
            let response = runtime.response_contract();
            assert_eq!(response.max_header_count, 10);
            assert_eq!(response.response_body, MapperRequirement::Optional);
        }

        #[test]
        fn body_mode_none_makes_the_body_unsupported() {
            let runtime = load(b"request_body_mode=none\n").expect("valid");
            assert_eq!(
                runtime.request_contract().request_body,
                MapperRequirement::Unsupported
            );
            assert_eq!(
                runtime.response_contract().response_body,
                MapperRequirement::Unsupported
            );
        }

        #[test]
        fn invalid_lines_report_their_number() {
            assert_eq!(error(b"\n\nno separator\n"), "invalid configuration line 3");
            assert_eq!(error(b"=value\n"), "invalid configuration line 1");
            assert_eq!(error(b"enabled=\n"), "invalid configuration line 1");
            assert_eq!(error(b"enabled=  \t\n"), "invalid configuration line 1");
            assert_eq!(error(b"rules_file=\xff\n"), "invalid configuration line 1");
            // Comments may hold any bytes.
            assert!(load(b"# \xff\xfe\n").is_ok());
        }

        #[test]
        fn values_are_checked_with_the_c_messages() {
            let cases: [(&[u8], &str); 16] = [
                (b"enabled=maybe", "invalid enabled value"),
                (b"use_error_log=2", "invalid use_error_log value"),
                (
                    b"request_body_mode=full",
                    "request_body_mode must be none, buffered or streaming",
                ),
                (
                    b"response_body_mode=x",
                    "response_body_mode must be none, buffered or streaming",
                ),
                (b"max_header_count=0", "invalid max_header_count value"),
                (
                    b"max_event_json_bytes=-1",
                    "invalid max_event_json_bytes value",
                ),
                (b"phase4_mode=loud", "invalid phase4_mode value"),
                (
                    b"late_intervention_timeout=-1",
                    "late_intervention_timeout must be a nonnegative millisecond value",
                ),
                (
                    b"default_block_status=99",
                    "invalid default_block_status value",
                ),
                (
                    b"default_error_status=600",
                    "invalid default_error_status value",
                ),
                (
                    b"response_companion_pending_limit=1025",
                    "response_companion_pending_limit must be between 1 and 1024",
                ),
                (
                    b"response_companion_total_limit=0",
                    "response_companion_total_limit must be between 1 and 1024",
                ),
                (
                    b"response_companion_ttl=999",
                    "response_companion_ttl must be between 1000 and 600000 milliseconds",
                ),
                (
                    b"response_companion_ttl=600001",
                    "response_companion_ttl must be between 1000 and 600000 milliseconds",
                ),
                (b"color=blue", "unknown configuration key: color"),
                (b"max_header_count=100000000", "invalid resource limits"),
            ];
            for (content, message) in cases {
                assert_eq!(
                    error(content),
                    message,
                    "{}",
                    String::from_utf8_lossy(content)
                );
            }
            assert!(error(b"request_body_limit=10").starts_with(
                "unknown configuration key: request_body_limit was removed; configure native "
            ));
        }

        #[test]
        fn validation_failures_use_the_c_messages() {
            assert_eq!(
                error(b"response_companion_pending_limit=9\nresponse_companion_total_limit=8"),
                "response_companion_pending_limit must not exceed response_companion_total_limit"
            );
            assert_eq!(
                error(b"enabled=on"),
                "enabled connector requires inline or file rules"
            );
            assert_eq!(error(b"rules_remote_key=k"), "incomplete remote rules pair");
            assert_eq!(
                error(b"rules_remote_key=k\nrules_remote_url=https://x"),
                "remote rule loading is disabled by security policy"
            );
            assert_eq!(
                error(b"default_block_status=200"),
                "invalid default block status"
            );
        }

        #[test]
        fn string_values_respect_the_c_buffer_sizes() {
            let fits = format!("rules_file=/{}", "a".repeat(RUNTIME_PATH_SIZE - 2));
            assert!(load(fits.as_bytes()).is_ok());
            let long = format!("rules_file=/{}", "a".repeat(RUNTIME_PATH_SIZE - 1));
            assert_eq!(
                error(long.as_bytes()),
                "configuration value too long: rules_file"
            );
            let header = format!(
                "transaction_id_header={}",
                "h".repeat(RUNTIME_HEADER_NAME_SIZE)
            );
            assert_eq!(
                error(header.as_bytes()),
                "configuration value too long: transaction_id_header"
            );
            let file = ConfigFile::new(b"");
            let name = "n".repeat(RUNTIME_NAME_SIZE);
            assert_eq!(
                RuntimeConfig::load(&name, file.path()).expect_err("long name"),
                "configuration value too long: connector_name"
            );
            assert!(RuntimeConfig::load(&name[1..], file.path()).is_ok());
        }

        #[test]
        fn line_length_follows_fgets() {
            let longest = RUNTIME_CONFIG_LINE_SIZE - 2;
            let line = |content: usize| format!("#{}", "x".repeat(content - 1));
            // Content plus newline must fit the buffer, also on the last line.
            assert!(load(format!("{}\n", line(longest)).as_bytes()).is_ok());
            assert!(load(line(longest).as_bytes()).is_ok());
            assert_eq!(
                error(format!("{}\n", line(longest + 1)).as_bytes()),
                "configuration line is too long"
            );
            assert_eq!(
                error(line(longest + 1).as_bytes()),
                "configuration line is too long"
            );
        }

        #[test]
        fn a_nul_byte_fails_like_an_overlong_line() {
            assert_eq!(
                error(b"enabled=off\0x\nuse_error_log=on\n"),
                "configuration line is too long"
            );
            assert_eq!(error(b"enabled=off\0x"), "configuration line is too long");
        }

        #[test]
        fn event_paths_must_be_normalized() {
            for path in ["/var/log/x/", "rel/dir/"] {
                assert_eq!(
                    error(format!("event_path={path}").as_bytes()),
                    "event_path must be a normalized path",
                    "{path}"
                );
            }
            for path in ["/var//log", "/a\\b", "/a\x7fb", "/a\x01b"] {
                assert_eq!(
                    error(format!("event_path={path}").as_bytes()),
                    "event_path contains an unsafe path character",
                    "{path}"
                );
            }
            for path in [
                "/var/../log",
                "/var/./log",
                "./log",
                "/var/log/.",
                ".",
                "..",
                "a/..",
            ] {
                assert_eq!(
                    error(format!("event_path={path}").as_bytes()),
                    "event_path must not contain a parent or dot segment",
                    "{path}"
                );
            }
            for path in [
                "/var/log/events.jsonl",
                "relative/events",
                "a..b",
                ".hidden",
            ] {
                assert!(
                    load(format!("event_path={path}").as_bytes()).is_ok(),
                    "{path}"
                );
            }
        }

        #[test]
        fn missing_inputs_and_unreadable_files() {
            let file = ConfigFile::new(b"");
            for (name, path) in [("", file.path()), ("test", ""), ("a\0b", file.path())] {
                assert_eq!(
                    RuntimeConfig::load(name, path).expect_err("missing input"),
                    "connector name and config path are required"
                );
            }
            let missing = format!("{}.missing", file.path());
            assert_eq!(
                RuntimeConfig::load("test", &missing).expect_err("missing file"),
                format!("cannot open config {missing}: No such file or directory")
            );
            let directory = std::env::temp_dir();
            assert_eq!(
                RuntimeConfig::load("test", directory.to_str().expect("UTF-8"))
                    .expect_err("directory"),
                "failed while reading connector configuration"
            );
        }

        #[test]
        fn error_statuses_follow_the_runtime_policy() {
            let runtime = load(b"default_error_status=503").expect("valid");
            assert_eq!(error_http_status(Some(&runtime), ErrorCode::Io), 503);
            assert_eq!(
                error_http_status(None, ErrorCode::Io),
                error::http_status(ErrorCode::Io)
            );
            assert_eq!(error_http_status(Some(&runtime), ErrorCode::Timeout), 504);
        }

        #[test]
        fn c_whitespace_includes_vertical_tab() {
            let runtime = load(b"\x0benabled\x0c=\x0boff\x0b\n").expect("valid");
            assert_eq!(runtime.config().enable, BoolOption::Off);
        }
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn unavailable_off_linux() {
        assert!(!private_directory_ancestors_are_safe("/"));
    }

    #[cfg(target_os = "linux")]
    mod linux {
        use super::*;
        use std::fs::{DirBuilder, Permissions};
        use std::os::unix::fs::{symlink, DirBuilderExt, PermissionsExt};
        use std::path::PathBuf;
        use std::sync::atomic::{AtomicUsize, Ordering};

        /// A canonical scratch directory with mode 0700, removed on drop.
        struct Scratch(PathBuf);

        impl Scratch {
            fn new(name: &str) -> Self {
                static NEXT: AtomicUsize = AtomicUsize::new(0);
                let path = std::env::temp_dir().join(format!(
                    "msc-runtime-{name}-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                make_dir(&path, 0o700);
                Self(fs::canonicalize(&path).expect("canonical scratch"))
            }

            fn dir(&self, name: &str, mode: u32) -> String {
                let path = self.0.join(name);
                make_dir(&path, mode);
                text(&path)
            }

            fn root(&self) -> String {
                text(&self.0)
            }
        }

        impl Drop for Scratch {
            fn drop(&mut self) {
                if let Err(error) = fs::remove_dir_all(&self.0) {
                    eprintln!("cannot remove {}: {error}", self.0.display());
                }
            }
        }

        fn make_dir(path: &Path, mode: u32) {
            DirBuilder::new()
                .mode(mode)
                .create(path)
                .expect("create directory");
            // The umask may have removed bits; the mode must be exact.
            fs::set_permissions(path, Permissions::from_mode(mode)).expect("set mode");
        }

        fn text(path: &Path) -> String {
            path.to_str().expect("UTF-8 scratch path").to_owned()
        }

        #[test]
        fn the_root_directory_is_safe() {
            assert!(private_directory_ancestors_are_safe("/"));
        }

        #[test]
        fn root_owned_ancestors_are_trusted() {
            // `/usr` below `/` needs the trusted-UID-0 exception for any
            // other effective UID (as in CI). Skipped where the host does not
            // have the usual root-owned, non-shared layout.
            let usual = |path: &str| {
                fs::symlink_metadata(path).is_ok_and(|status| {
                    status.is_dir() && status.uid() == 0 && status.mode() & 0o022 == 0
                })
            };
            if usual("/") && usual("/usr") {
                assert!(private_directory_ancestors_are_safe("/usr"));
            }
        }

        #[test]
        fn a_private_child_is_as_safe_as_its_private_parent() {
            // The temporary directory's own ancestors depend on the host, so
            // the child is compared with its parent instead of a constant.
            let scratch = Scratch::new("child");
            let child = scratch.dir("private", 0o700);
            assert_eq!(
                private_directory_ancestors_are_safe(&child),
                private_directory_ancestors_are_safe(&scratch.root())
            );
        }

        #[test]
        fn a_sticky_shared_parent_protects_an_own_child() {
            let scratch = Scratch::new("sticky");
            scratch.dir("shared", 0o1777);
            let child = scratch.dir("shared/own", 0o700);
            assert_eq!(
                private_directory_ancestors_are_safe(&child),
                private_directory_ancestors_are_safe(&scratch.root())
            );
        }

        #[test]
        fn a_writable_parent_without_sticky_bit_is_unsafe() {
            let scratch = Scratch::new("writable");
            for mode in [0o770, 0o702, 0o777] {
                let name = format!("shared-{mode:o}");
                scratch.dir(&name, mode);
                let child = scratch.dir(&format!("{name}/child"), 0o700);
                assert!(!private_directory_ancestors_are_safe(&child), "{mode:o}");
            }
        }

        #[test]
        fn a_writable_directory_itself_needs_no_sticky_bit() {
            // Only ancestors are checked; the directory's own mode is the
            // caller's concern.
            let scratch = Scratch::new("self");
            let child = scratch.dir("open", 0o777);
            assert_eq!(
                private_directory_ancestors_are_safe(&child),
                private_directory_ancestors_are_safe(&scratch.root())
            );
        }

        #[test]
        fn non_canonical_or_missing_paths_are_unsafe() {
            let scratch = Scratch::new("canonical");
            let child = scratch.dir("dir", 0o700);
            let link = scratch.0.join("link");
            symlink(&child, &link).expect("symlink");
            let root = scratch.root();
            for path in [
                format!("{child}/"),
                format!("{root}//dir"),
                format!("{root}/./dir"),
                format!("{root}/dir/../dir"),
                text(&link),
                format!("{root}/missing"),
            ] {
                assert!(!private_directory_ancestors_are_safe(&path), "{path}");
            }
        }

        #[test]
        fn a_file_is_unsafe() {
            let scratch = Scratch::new("file");
            let file = scratch.0.join("file");
            fs::write(&file, b"x").expect("write file");
            assert!(!private_directory_ancestors_are_safe(&text(&file)));
        }

        #[test]
        fn foreign_owners_are_unsafe() {
            // Changing an owner needs root; elsewhere the case is covered by
            // the differential comparison against C.
            if os::effective_uid() != 0 {
                return;
            }
            let scratch = Scratch::new("owner");
            let foreign = scratch.dir("foreign", 0o755);
            let child = scratch.dir("foreign/child", 0o700);
            std::os::unix::fs::chown(&foreign, Some(65_534), None).expect("chown");
            assert!(!private_directory_ancestors_are_safe(&child));

            // A sticky shared directory protects only a child of the
            // effective UID.
            scratch.dir("shared", 0o1777);
            let theirs = scratch.dir("shared/theirs", 0o700);
            std::os::unix::fs::chown(&theirs, Some(65_534), None).expect("chown");
            assert!(!private_directory_ancestors_are_safe(&theirs));
        }
    }

    #[cfg(target_os = "linux")]
    mod lifecycle {
        use super::*;
        use crate::modsecurity_engine::Callback;
        use std::cell::RefCell;
        use std::fs::{DirBuilder, Permissions};
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        use std::path::PathBuf;
        use std::rc::Rc;
        use std::sync::atomic::AtomicUsize;

        /// A private (0700) scratch directory, removed on drop.
        struct Scratch(PathBuf);

        impl Scratch {
            fn new() -> Self {
                static NEXT: AtomicUsize = AtomicUsize::new(0);
                let path = std::env::temp_dir().join(format!(
                    "msc-runtime-lifecycle-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                DirBuilder::new()
                    .mode(0o700)
                    .create(&path)
                    .expect("create scratch");
                Self(path)
            }

            fn path(&self, name: &str) -> String {
                self.0.join(name).to_str().expect("UTF-8 path").to_owned()
            }

            fn config(&self, content: &str) -> String {
                let path = self.path("runtime.conf");
                fs::write(&path, content).expect("write config");
                path
            }
        }

        impl Drop for Scratch {
            fn drop(&mut self) {
                if let Err(error) = fs::remove_dir_all(&self.0) {
                    eprintln!("cannot remove {}: {error}", self.0.display());
                }
            }
        }

        /// The calls a [`TestOps`] saw, shared with the test after the
        /// runtime is gone.
        type Calls = Rc<RefCell<Vec<String>>>;

        /// A native engine that records its calls and fails at `fail`
        /// ("init", "init-silent", "rules", "inline" or "file").
        struct TestOps {
            calls: Calls,
            fail: &'static str,
        }

        impl TestOps {
            fn record(&self, call: String) {
                self.calls.borrow_mut().push(call);
            }
        }

        impl Ops for TestOps {
            type RulesSet = Vec<String>;
            type Transaction<'r>
                = ()
            where
                Self: 'r;

            fn provides(&self, callback: Callback) -> bool {
                matches!(
                    callback,
                    Callback::Init
                        | Callback::Cleanup
                        | Callback::CreateRulesSet
                        | Callback::DestroyRulesSet
                )
            }

            fn init(&mut self, error: &mut Error) -> i32 {
                self.record("init".to_owned());
                match self.fail {
                    "init" => {
                        *error = Error::with(
                            ErrorCode::RuntimeUnavailable,
                            "msc_init failed",
                            "libmodsecurity",
                        );
                        0
                    }
                    "init-silent" => 0,
                    _ => 1,
                }
            }

            fn cleanup(&mut self) {
                self.record("cleanup".to_owned());
            }

            fn create_rules_set(&mut self, error: &mut Error) -> Option<Vec<String>> {
                self.record("create".to_owned());
                if self.fail == "rules" {
                    *error = Error::with(
                        ErrorCode::RuleLoadFailed,
                        "msc_create_rules_set failed",
                        "libmodsecurity",
                    );
                    return None;
                }
                Some(Vec::new())
            }

            fn destroy_rules_set(&mut self, rules_set: Vec<String>) {
                self.record(format!("destroy {}", rules_set.join(" + ")));
            }
        }

        impl RuntimeOps for TestOps {
            fn rules_add_inline(&self, rules_set: &mut Vec<String>, rules: &str) -> bool {
                self.record(format!("inline {rules}"));
                rules_set.push(rules.to_owned());
                self.fail != "inline"
            }

            fn rules_add_file(&self, rules_set: &mut Vec<String>, path: &str) -> bool {
                self.record(format!("file {path}"));
                rules_set.push(path.to_owned());
                self.fail != "file"
            }

            fn request_body_length(&self, (): &()) -> usize {
                0
            }

            fn request_partial_observed(&self, (): &()) -> bool {
                false
            }
        }

        /// Create a runtime from `content`; the engine fails at `fail`.
        fn create(
            scratch: &Scratch,
            content: &str,
            fail: &'static str,
        ) -> (Result<Runtime<TestOps>, String>, Calls) {
            let calls = Calls::default();
            let shared = Rc::clone(&calls);
            let runtime = Runtime::create("nginx", &scratch.config(content), |configuration| {
                assert_eq!(configuration.connector_name(), "nginx");
                TestOps {
                    calls: shared,
                    fail,
                }
            });
            (runtime, calls)
        }

        fn taken(calls: &Calls) -> Vec<String> {
            calls.borrow_mut().drain(..).collect()
        }

        #[test]
        fn a_disabled_connector_starts_no_engine_and_opens_no_event_file() {
            let scratch = Scratch::new();
            let event_path = scratch.path("events.jsonl");
            let config = scratch.config(&format!("event_path={event_path}\n"));
            let runtime = Runtime::<TestOps>::create("nginx", &config, |_| {
                panic!("a disabled connector must not build an engine")
            })
            .expect("disabled runtime");
            assert!(runtime.engine().is_none());
            assert!(!runtime.has_event_file());
            assert!(!runtime.configuration().snapshot().enabled);
            drop(runtime);
            assert!(fs::symlink_metadata(&event_path).is_err());
        }

        #[test]
        fn an_enabled_connector_loads_inline_then_file_rules() {
            let scratch = Scratch::new();
            let rules = scratch.path("rules.conf");
            let (runtime, calls) = create(
                &scratch,
                &format!("enabled=on\nrules_file={rules}\nrules_inline=SecRuleEngine On\n"),
                "",
            );
            let runtime = runtime.expect("runtime");
            let engine = runtime.engine().expect("engine");
            assert!(engine.is_initialized());
            assert_eq!(
                engine.rules_set(),
                Some(&vec!["SecRuleEngine On".to_owned(), rules.clone()])
            );
            assert!(!runtime.has_event_file());
            assert_eq!(
                taken(&calls),
                [
                    "init",
                    "create",
                    "inline SecRuleEngine On",
                    &format!("file {rules}")
                ]
            );
            drop(runtime);
            assert_eq!(
                taken(&calls),
                [
                    format!("destroy SecRuleEngine On + {rules}"),
                    "cleanup".to_owned()
                ]
            );
        }

        #[test]
        fn engine_failures_report_the_callback_message_and_clean_up() {
            let scratch = Scratch::new();
            let enabled = "enabled=on\nrules_inline=SecRuleEngine On\n";

            let (result, calls) = create(&scratch, enabled, "init");
            assert_eq!(result.err().as_deref(), Some("msc_init failed"));
            // Not initialized: neither rules to destroy nor a cleanup.
            assert_eq!(taken(&calls), ["init"]);

            let (result, calls) = create(&scratch, enabled, "init-silent");
            assert_eq!(result.err().as_deref(), Some("unknown error"));
            assert_eq!(taken(&calls), ["init"]);

            let (result, calls) = create(&scratch, enabled, "rules");
            assert_eq!(result.err().as_deref(), Some("msc_create_rules_set failed"));
            assert_eq!(taken(&calls), ["init", "create", "cleanup"]);

            let (result, calls) = create(&scratch, enabled, "inline");
            assert_eq!(
                result.err().as_deref(),
                Some("libmodsecurity rejected inline rules")
            );
            assert_eq!(
                taken(&calls),
                [
                    "init",
                    "create",
                    "inline SecRuleEngine On",
                    "destroy SecRuleEngine On",
                    "cleanup"
                ]
            );

            let (result, calls) = create(
                &scratch,
                "enabled=on\nrules_file=/etc/missing.conf\n",
                "file",
            );
            assert_eq!(
                result.err().as_deref(),
                Some("libmodsecurity rejected rules file")
            );
            assert_eq!(taken(&calls).len(), 5);
        }

        #[test]
        fn the_rule_loader_refuses_before_the_engine_is_asked() {
            let scratch = Scratch::new();
            let (result, calls) =
                create(&scratch, "enabled=on\nrules_file=/etc/../rules.conf\n", "");
            assert!(result.is_err());
            assert_eq!(taken(&calls), ["init", "create", "destroy ", "cleanup"]);
        }

        #[test]
        fn the_event_file_is_opened_privately() {
            let scratch = Scratch::new();
            let event_path = scratch.path("events.jsonl");
            let (runtime, _calls) = create(
                &scratch,
                &format!("enabled=on\nrules_inline=SecRuleEngine On\nevent_path={event_path}\n"),
                "",
            );
            let runtime = runtime.expect("runtime");
            assert!(runtime.has_event_file());
            let status = fs::symlink_metadata(&event_path).expect("event file");
            assert!(status.is_file());
            assert_eq!(status.mode() & 0o777, 0o600);
            drop(runtime);
            assert!(fs::symlink_metadata(&event_path).is_ok());
        }

        #[test]
        fn prepared_events_reject_a_different_destination_before_startup() {
            let scratch = Scratch::new();
            let path = scratch.path("prepared.jsonl");
            let configuration = RuntimeConfig::from_pairs(
                "apache",
                &[
                    ("enabled", "on"),
                    ("rules_inline", "SecRuleEngine On"),
                    ("event_path", &path),
                ],
            )
            .unwrap();
            let events = PreparedEvents::open(&configuration).unwrap();
            for (connector, destination) in [
                ("nginx", path.clone()),
                ("apache", scratch.path("different.jsonl")),
            ] {
                let other = RuntimeConfig::from_pairs(
                    connector,
                    &[
                        ("enabled", "on"),
                        ("rules_inline", "SecRuleEngine On"),
                        ("event_path", &destination),
                    ],
                )
                .unwrap();
                let result = Runtime::<TestOps>::from_prepared_rules(
                    other,
                    |_| panic!("a mismatched destination must not start an engine"),
                    |_, _, _| panic!("a mismatched destination must not load rules"),
                    &events,
                );
                assert_eq!(
                    result.err().as_deref(),
                    Some("prepared events do not match the runtime destination")
                );
                if destination != path {
                    assert!(!Path::new(&destination).exists());
                }
            }
        }

        #[test]
        fn disabled_prepared_runtime_does_not_attach_an_open_descriptor() {
            let scratch = Scratch::new();
            let path = scratch.path("prepared.jsonl");
            let configuration = |enabled| {
                RuntimeConfig::from_pairs(
                    "apache",
                    &[
                        ("enabled", enabled),
                        ("rules_inline", "SecRuleEngine On"),
                        ("event_path", &path),
                    ],
                )
                .unwrap()
            };
            let events = PreparedEvents::open(&configuration("on")).unwrap();
            let runtime = Runtime::<TestOps>::from_prepared_rules(
                configuration("off"),
                |_| panic!("a disabled runtime must not start an engine"),
                |_, _, _| panic!("a disabled runtime must not load rules"),
                &events,
            )
            .unwrap();
            assert!(runtime.engine().is_none());
            assert!(!runtime.has_event_file());

            let unopened = PreparedEvents::open(&configuration("off")).unwrap();
            let result = Runtime::<TestOps>::from_prepared_rules(
                configuration("on"),
                |_| panic!("an unopened destination must not start an engine"),
                |_, _, _| panic!("an unopened destination must not load rules"),
                &unopened,
            );
            assert_eq!(
                result.err().as_deref(),
                Some("enabled runtime requires an opened prepared event file")
            );
        }

        #[test]
        fn failed_rule_startup_does_not_create_the_event_destination() {
            let scratch = Scratch::new();
            let path = scratch.path("never-opened.jsonl");
            let (runtime, calls) = create(
                &scratch,
                &format!("enabled=on\nrules_inline=invalid\nevent_path={path}\n"),
                "inline",
            );
            assert!(runtime.is_err());
            assert_eq!(taken(&calls).last().map(String::as_str), Some("cleanup"));
            assert!(!Path::new(&path).exists());
        }

        #[test]
        fn event_file_failures_use_the_c_message() {
            let scratch = Scratch::new();
            let shared = scratch.path("shared");
            DirBuilder::new()
                .mode(0o777)
                .create(&shared)
                .expect("shared directory");
            fs::set_permissions(&shared, Permissions::from_mode(0o777)).expect("mode");
            let cases = [
                (
                    format!("{shared}/events.jsonl"),
                    "Permission denied".to_owned(),
                ),
                (
                    scratch.path("missing/events.jsonl"),
                    "No such file or directory".to_owned(),
                ),
            ];
            for (event_path, reason) in cases {
                let (result, calls) = create(
                    &scratch,
                    &format!(
                        "enabled=on\nrules_inline=SecRuleEngine On\nevent_path={event_path}\n"
                    ),
                    "",
                );
                assert_eq!(
                    result.err(),
                    Some(format!("cannot open event_path {event_path}: {reason}"))
                );
                assert_eq!(taken(&calls).last().map(String::as_str), Some("cleanup"));
            }
        }

        #[test]
        fn config_check_creates_and_destroys() {
            let scratch = Scratch::new();
            let calls = Calls::default();
            let config = scratch.config("enabled=on\nrules_inline=SecRuleEngine On\n");
            let shared = Rc::clone(&calls);
            Runtime::config_check("nginx", &config, |_| TestOps {
                calls: shared,
                fail: "",
            })
            .expect("valid configuration");
            assert_eq!(taken(&calls).last().map(String::as_str), Some("cleanup"));

            let config = scratch.config("enabled=on\n");
            assert_eq!(
                Runtime::<TestOps>::config_check("nginx", &config, |_| {
                    panic!("an invalid configuration must not build an engine")
                }),
                Err("enabled connector requires inline or file rules".to_owned())
            );
        }

        #[test]
        fn the_integration_mode_is_bounded_and_fixed_once_transactions_began() {
            let scratch = Scratch::new();
            let (runtime, _calls) = create(&scratch, "", "");
            let mut runtime = runtime.expect("runtime");
            assert_eq!(runtime.integration_mode(), "");
            let longest = "m".repeat(RUNTIME_INTEGRATION_MODE_SIZE - 1);
            assert!(runtime.set_event_integration_mode(&longest));
            assert_eq!(runtime.integration_mode(), longest);
            assert!(runtime.set_event_integration_mode("embedded"));
            for refused in [
                String::new(),
                "m".repeat(RUNTIME_INTEGRATION_MODE_SIZE),
                "a\0b".to_owned(),
            ] {
                assert!(!runtime.set_event_integration_mode(&refused), "{refused:?}");
            }
            assert_eq!(runtime.integration_mode(), "embedded");
            runtime.transaction_counter.store(1, Ordering::Relaxed);
            assert!(!runtime.set_event_integration_mode("other"));
            assert_eq!(runtime.integration_mode(), "embedded");
        }

        #[test]
        fn a_transaction_profile_needs_its_identity_and_direct_phases() {
            const VALID: Profile<'static> = Profile {
                profile_id: 7,
                profile_name: None,
                connector_id: Some("nginx"),
                host_adapter_id: Some(""),
                direct_phase_mask: 3,
                companion_phase_mask: 12,
                strict_post_commit_action: 0,
                private_default_binding: 0,
            };
            let scratch = Scratch::new();
            let (runtime, _calls) = create(&scratch, "", "");
            let mut runtime = runtime.expect("runtime");
            assert!(runtime.profile().is_none());
            for refused in [
                Profile {
                    profile_id: 0,
                    ..VALID
                },
                Profile {
                    connector_id: None,
                    ..VALID
                },
                Profile {
                    host_adapter_id: None,
                    ..VALID
                },
                Profile {
                    direct_phase_mask: 0,
                    ..VALID
                },
            ] {
                assert!(!runtime.set_transaction_profile(refused), "{refused:?}");
            }
            assert!(runtime.set_transaction_profile(VALID));
            assert_eq!(runtime.profile(), Some(&VALID));
            runtime.transaction_counter.store(1, Ordering::Relaxed);
            assert!(!runtime.set_transaction_profile(VALID));

            // Strict phase 4 needs a strict post-commit action.
            let (runtime, _calls) = create(&scratch, "phase4_mode=strict\n", "");
            let mut runtime = runtime.expect("strict runtime");
            assert!(!runtime.set_transaction_profile(VALID));
            assert!(runtime.set_transaction_profile(Profile {
                strict_post_commit_action: 1,
                ..VALID
            }));
        }

        #[test]
        fn strerror_covers_the_event_file_errors_without_errno() {
            for (kind, text) in [
                (io::ErrorKind::InvalidInput, "Invalid argument"),
                (io::ErrorKind::PermissionDenied, "Permission denied"),
                (io::ErrorKind::Unsupported, "Operation not supported"),
            ] {
                assert_eq!(strerror(&kind.into()), text);
            }
            assert_eq!(
                strerror(&io::Error::from_raw_os_error(2)),
                "No such file or directory"
            );
        }

        #[test]
        fn wiping_leaves_an_empty_string() {
            let mut value = String::with_capacity(32);
            value.push_str("secret-free test value");
            wipe(&mut value);
            assert!(value.is_empty());
        }
    }
}

#[cfg(test)]
mod event_partition_tests {
    use super::{RuntimeConfig, RUNTIME_PATH_SIZE};

    #[test]
    fn partitions_are_separate_validated_destinations_without_enabling_events() {
        let config = RuntimeConfig::from_pairs(
            "envoy",
            &[("enabled", "off"), ("event_path", "/var/log/events.jsonl")],
        )
        .unwrap();
        let other = config.clone().with_event_partition("1-123").unwrap();
        assert_eq!(
            config.config().phase4_log_path,
            Some("/var/log/events.jsonl")
        );
        assert_eq!(
            other.config().phase4_log_path,
            Some("/var/log/events.jsonl.worker-1-123")
        );
        for partition in ["", "../other", "x/y", "x.y", "x\\ny", &"x".repeat(33)] {
            assert!(config.clone().with_event_partition(partition).is_err());
        }
        let absent = RuntimeConfig::from_pairs("envoy", &[("enabled", "off")]).unwrap();
        assert_eq!(
            absent
                .with_event_partition("0-1")
                .unwrap()
                .config()
                .phase4_log_path,
            None
        );
        assert!(
            RuntimeConfig::from_pairs("envoy", &[("enabled", "off"), ("event_path", "")]).is_err()
        );
        let long = "x".repeat(RUNTIME_PATH_SIZE - 1);
        let config =
            RuntimeConfig::from_pairs("envoy", &[("enabled", "off"), ("event_path", &long)])
                .unwrap();
        assert!(config.with_event_partition("0-1").is_err());
    }
}
