// SPDX-License-Identifier: Apache-2.0
//! Owned representation of the libmodsecurity intervention.
//!
//! The C API reports an intervention through a caller-provided
//! `ModSecurityIntervention_t` whose `url` and `log` strings are caller-owned
//! until `msc_intervention_cleanup` releases them. [`Intervention`] copies
//! both strings into owned Rust data and always runs the cleanup, so no
//! C-managed memory escapes the call.

/// Intervention reported by the engine for a transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Intervention {
    /// Raw return of `msc_intervention`, forwarded as `!= 0`. The engine
    /// default (status 200, not disruptive) is carried by the remaining
    /// fields regardless of this flag.
    pub reported: bool,
    /// Disposition status; the engine default is `200`.
    pub status: i32,
    /// The engine asked the host to pause the request.
    pub pause: bool,
    /// The engine asked for a disruptive action (block/redirect).
    pub disruptive: bool,
    /// Redirect target, when the engine requested one, as the exact bytes
    /// the engine produced (it may contain non-UTF-8 request data).
    pub url: Option<Vec<u8>>,
    /// Log data associated with the intervention, as the exact bytes the
    /// engine produced.
    pub log: Option<Vec<u8>>,
}

impl Intervention {
    /// The redirect target as text, with invalid UTF-8 replaced. Use
    /// [`Intervention::url`] when the exact bytes matter (a `Location`
    /// header).
    #[must_use]
    pub fn url_lossy(&self) -> Option<String> {
        self.url
            .as_deref()
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
    }

    /// The log text, with invalid UTF-8 replaced.
    #[must_use]
    pub fn log_lossy(&self) -> Option<String> {
        self.log
            .as_deref()
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
    }
}

impl Default for Intervention {
    fn default() -> Self {
        Self {
            reported: false,
            status: 200,
            pause: false,
            disruptive: false,
            url: None,
            log: None,
        }
    }
}
