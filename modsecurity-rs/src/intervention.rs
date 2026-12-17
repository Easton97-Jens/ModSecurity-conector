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
    /// Redirect target, when the engine requested one.
    pub url: Option<String>,
    /// Log data associated with the intervention.
    pub log: Option<String>,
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
