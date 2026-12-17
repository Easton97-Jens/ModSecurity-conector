//! # modsecurity-rs
//!
//! Native Rust FFI wrapper around the libmodsecurity v3 C API.
//!
//! The declarations are transcribed from the installed libmodsecurity 3.0.14
//! headers (`modsecurity.h`, `rules_set.h`, `transaction.h`,
//! `intervention.h`). The wrapper owns every `unsafe` call and exposes
//! RAII types: [`Engine`], [`RuleSet`] and [`Transaction`].
//!
//! ## Backend selection
//!
//! - `engine` (default): links the installed libmodsecurity. The build adapter
//!   honors the Framework contract variables `MODSECURITY_INCLUDE_DIR` and
//!   `MODSECURITY_LIB_DIR`.
//! - `mock`: pure-Rust test double with the same call surface, for
//!   environments without the native SDK. It is a test fixture, not a
//!   security-relevant implementation.
//!
//! The two features are mutually exclusive.
//!
//! ## Return-value convention
//!
//! The C API reports phase processing results through `int` return codes.
//! This wrapper treats a positive code as success and zero/negative as a
//! failure carrying the raw code. The engine lifecycle tests pin this
//! convention against the real library.
//!
//! ## Threading
//!
//! [`Engine`], [`RuleSet`] and [`Transaction`] are deliberately `!Send` and
//! `!Sync`: the thread-safety semantics of the underlying C objects are not
//! established by this wrapper. Create one engine per thread.

#![deny(clippy::all)]
#![warn(missing_docs)]

#[cfg(all(feature = "engine", not(feature = "mock")))]
pub mod ffi;
#[cfg(all(feature = "mock", not(feature = "engine")))]
#[path = "mock.rs"]
pub mod ffi;
#[cfg(all(feature = "engine", feature = "mock"))]
compile_error!("features `engine` and `mock` are mutually exclusive; pick one backend");
#[cfg(not(any(feature = "engine", feature = "mock")))]
compile_error!("select a backend feature: `engine` or `mock`");

pub mod intervention;
pub mod wrappers;

pub use intervention::Intervention;
pub use wrappers::{Engine, RuleSet, Transaction};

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
