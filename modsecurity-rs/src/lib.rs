// SPDX-License-Identifier: Apache-2.0
//! # modsecurity-rs
//!
//! Native Rust FFI wrapper around the libModSecurity v3 C API.
//!
//! API minimum: **libModSecurity v3.0.18**. The pinned validation SDK is
//! **v3.0.19**. The declarations originate from the v3.0.18 headers
//! (`modsecurity.h`, `rules_set.h`, `transaction.h`, `intervention.h`), and
//! the build adapter refuses libraries older than that API. The wrapper
//! owns every `unsafe` call and exposes
//! RAII types: [`Engine`], [`RuleSet`] and [`Transaction`].
//!
//! ## Backend selection
//!
//! - `engine` (default): links libModSecurity >= 3.0.18. The build adapter
//!   honors the Framework contract variables `MODSECURITY_INCLUDE_DIR` and
//!   `MODSECURITY_LIB_DIR`, then `pkg-config`, then the system directories.
//! - `mock`: pure-Rust test double with the same call surface, for
//!   environments without the native SDK. It is a test fixture, not a
//!   security-relevant implementation.
//!
//! The two features are mutually exclusive.
//!
//! ## Return-value conventions (pinned by the engine tests)
//!
//! - Transaction calls: only `1` is success (the Common contract
//!   `msconnector_native_phase_succeeded`); v3.0.18 returns nothing else.
//! - Body appends: 1 accepted, 0 body limit reached with `ProcessPartial`
//!   ([`BodyAppend`]); with `Reject` the engine returns 1 and sets a 403
//!   intervention.
//! - Rules calls: only a negative return is an error; zero or more is the
//!   number of rules loaded.
//!
//! ## Threading
//!
//! [`Engine`], [`RuleSet`] and [`Transaction`] are `!Send` and `!Sync`.
//! libModSecurity keeps process-wide state (rule parser, shared log files,
//! GeoIP/libxml2/curl teardown in `msc_cleanup`); the wrappers order access
//! to it with one process-wide reader-writer lock (see [`wrappers`]). Create
//! one [`Engine`] per process and keep it for the process lifetime: dropping
//! an engine tears down process-wide state for every other engine.

#![deny(clippy::all)]
#![warn(missing_docs)]

#[cfg(feature = "mock")]
#[path = "mock.rs"]
pub mod ffi;
#[cfg(all(feature = "engine", not(feature = "mock")))]
pub mod ffi;
#[cfg(all(feature = "engine", feature = "mock"))]
compile_error!("backend features `engine` and `mock` are mutually exclusive");
#[cfg(not(any(feature = "engine", feature = "mock")))]
compile_error!("select a backend feature: `engine` or `mock`");

pub mod intervention;
pub mod wrappers;

pub use intervention::Intervention;
pub use wrappers::{BodyAppend, Engine, RuleSet, Transaction};

/// Error type for the libmodsecurity wrapper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `msc_init` returned a null engine handle.
    EngineInit,
    /// Rule-set creation or rule loading failed; carries the raw C return
    /// code and, when the library reported one, its error message.
    RulesSet {
        /// Raw C return code of the failing rules call.
        code: i32,
        /// Library-provided error message, empty when none was reported.
        message: String,
    },
    /// A transaction call failed; carries the call name and the raw C return
    /// code.
    Transaction {
        /// Name of the failing transaction call.
        phase: &'static str,
        /// Raw C return code.
        code: i32,
    },
    /// Input could not be converted for the C boundary (for example an
    /// interior NUL byte). Messages never echo the rejected input.
    InvalidInput(&'static str),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::EngineInit => write!(f, "engine initialisation failed"),
            Error::RulesSet { code, message } => {
                write!(f, "rules set error (code {code}): {message}")
            }
            Error::Transaction { phase, code } => {
                write!(f, "transaction call {phase} failed (code {code})")
            }
            Error::InvalidInput(what) => write!(f, "invalid input: {what}"),
        }
    }
}

impl std::error::Error for Error {}
