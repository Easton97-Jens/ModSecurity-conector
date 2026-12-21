// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/directive_adapter.c` and
//! `common/include/msconnector/directive_adapter.h`.
//!
//! Connector-neutral directive adapter catalog. Host adapters translate
//! these entries into their own directive registration types.
//!
//! Intended improvement over C: `msconnector_directive_adapter_at` copies the
//! entry into a function-static `resolved` variable and returns its address,
//! so each call overwrites the previous result and concurrent calls race.
//! Here [`at`] and [`find`] return the entry by value from a constant table;
//! the observable fields are identical, and there is no global mutable
//! state.
//!
//! C can hold out-of-range scope and argument-policy values, which
//! [`validate_entry`] rejects ("invalid scope", "invalid argument_policy");
//! the Rust enums cannot express them, so those checks always pass here.

use crate::directive_spec::{self, DirectiveSpec};
use crate::directives;

/// `msconnector_directive_scope`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Scope {
    /// `MSCONNECTOR_DIRECTIVE_SCOPE_GLOBAL`
    Global = 0,
    /// `MSCONNECTOR_DIRECTIVE_SCOPE_SERVER`
    Server = 1,
    /// `MSCONNECTOR_DIRECTIVE_SCOPE_LOCATION`
    Location = 2,
    /// `MSCONNECTOR_DIRECTIVE_SCOPE_DIRECTORY`
    Directory = 3,
}

/// `msconnector_directive_argument_policy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ArgumentPolicy {
    /// `MSCONNECTOR_DIRECTIVE_ARG_NONE`
    None = 0,
    /// `MSCONNECTOR_DIRECTIVE_ARG_ONE`
    One = 1,
    /// `MSCONNECTOR_DIRECTIVE_ARG_ONE_OR_MORE`
    OneOrMore = 2,
    /// `MSCONNECTOR_DIRECTIVE_ARG_RAW`
    Raw = 3,
}

/// `msconnector_directive_adapter_entry`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// The directive spec with the same name (resolved by [`at`]/[`find`]).
    pub spec: Option<&'static DirectiveSpec>,
    /// Connector-neutral directive name.
    pub canonical_name: &'static str,
    /// Name the host registers.
    pub host_name: &'static str,
    /// Configuration scope.
    pub scope: Scope,
    /// Argument policy.
    pub argument_policy: ArgumentPolicy,
    /// Host-specific flags (all 0 in the catalog).
    pub flags: u32,
}

const fn entry(name: &'static str, scope: Scope, argument_policy: ArgumentPolicy) -> Entry {
    Entry {
        spec: None,
        canonical_name: name,
        host_name: name,
        scope,
        argument_policy,
        flags: 0,
    }
}

const ENTRIES: [Entry; 10] = [
    entry(
        directives::DIRECTIVE_MODSECURITY,
        Scope::Server,
        ArgumentPolicy::One,
    ),
    entry(
        directives::DIRECTIVE_RULES,
        Scope::Server,
        ArgumentPolicy::Raw,
    ),
    entry(
        directives::DIRECTIVE_RULES_FILE,
        Scope::Server,
        ArgumentPolicy::One,
    ),
    entry(
        directives::DIRECTIVE_RULES_REMOTE,
        Scope::Server,
        ArgumentPolicy::One,
    ),
    entry(
        directives::DIRECTIVE_TRANSACTION_ID,
        Scope::Location,
        ArgumentPolicy::One,
    ),
    entry(
        directives::DIRECTIVE_TRANSACTION_ID_EXPR,
        Scope::Location,
        ArgumentPolicy::One,
    ),
    entry(
        directives::DIRECTIVE_PHASE4_MODE,
        Scope::Server,
        ArgumentPolicy::One,
    ),
    entry(
        directives::DIRECTIVE_PHASE4_LOG,
        Scope::Server,
        ArgumentPolicy::One,
    ),
    entry(
        directives::DIRECTIVE_LATE_INTERVENTION_TIMEOUT,
        Scope::Server,
        ArgumentPolicy::One,
    ),
    entry(
        directives::DIRECTIVE_USE_ERROR_LOG,
        Scope::Server,
        ArgumentPolicy::One,
    ),
];

/// `msconnector_directive_adapter_count`.
#[must_use]
pub const fn count() -> usize {
    ENTRIES.len()
}

/// `msconnector_directive_adapter_at`: the entry at `index` with its spec
/// resolved, or `None` past the end.
#[must_use]
pub fn at(index: usize) -> Option<Entry> {
    let mut resolved = *ENTRIES.get(index)?;
    resolved.spec = directive_spec::find(resolved.canonical_name);
    Some(resolved)
}

/// `msconnector_directive_adapter_find`: the entry with this canonical name
/// (exact comparison). A name with an interior NUL never matches (crate NUL
/// policy).
#[must_use]
pub fn find(canonical_name: &str) -> Option<Entry> {
    let index = ENTRIES
        .iter()
        .position(|entry| entry.canonical_name == canonical_name)?;
    at(index)
}

/// `msconnector_directive_adapter_validate_entry`, in the C order.
///
/// # Errors
/// `missing entry`, `missing spec`, `empty canonical_name`,
/// `empty host_name` or `spec name mismatch`.
pub fn validate_entry(entry: Option<&Entry>) -> Result<(), &'static str> {
    let entry = entry.ok_or("missing entry")?;
    let spec = entry.spec.ok_or("missing spec")?;
    if entry.canonical_name.is_empty() {
        return Err("empty canonical_name");
    }
    if entry.host_name.is_empty() {
        return Err("empty host_name");
    }
    if spec.name != entry.canonical_name {
        return Err("spec name mismatch");
    }
    Ok(())
}

/// `msconnector_directive_adapter_validate_all`: every spec has an adapter
/// entry, every entry validates, and no canonical name repeats.
///
/// # Errors
/// `missing directive adapter`, a [`validate_entry`] message, or
/// `duplicate canonical_name`.
pub fn validate_all() -> Result<(), &'static str> {
    for spec in directive_spec::specs() {
        if find(spec.name).is_none() {
            return Err("missing directive adapter");
        }
    }
    for index in 0..count() {
        let entry = at(index);
        validate_entry(entry.as_ref())?;
        let name = ENTRIES[index].canonical_name;
        if ENTRIES[index + 1..]
            .iter()
            .any(|other| other.canonical_name == name)
        {
            return Err("duplicate canonical_name");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_matches_c() {
        assert_eq!(count(), 10);
        let rules = at(1).expect("entry 1");
        assert_eq!(rules.canonical_name, "modsecurity_rules");
        assert_eq!(rules.host_name, "modsecurity_rules");
        assert_eq!(rules.argument_policy, ArgumentPolicy::Raw);
        assert_eq!(rules.scope, Scope::Server);
        assert_eq!(rules.spec.map(|s| s.name), Some("modsecurity_rules"));
        let id = find("modsecurity_transaction_id").expect("transaction id entry");
        assert_eq!(id.scope, Scope::Location);
        let expr = find("modsecurity_transaction_id_expr").expect("expr entry");
        assert_eq!(expr.scope, Scope::Location);
        assert!(at(10).is_none());
        assert!(find("unknown").is_none());
        assert!(find("modsecurity\0").is_none());
    }

    #[test]
    fn repeated_lookups_are_independent() {
        // C returns the same static buffer for every call.
        let first = at(0).expect("entry 0");
        let second = at(9).expect("entry 9");
        assert_eq!(first.canonical_name, "modsecurity");
        assert_eq!(second.canonical_name, "modsecurity_use_error_log");
    }

    #[test]
    fn validation_matches_c() {
        assert_eq!(validate_all(), Ok(()));
        assert_eq!(validate_entry(None), Err("missing entry"));
        let mut entry = at(0).expect("entry 0");
        entry.host_name = "";
        assert_eq!(validate_entry(Some(&entry)), Err("empty host_name"));
        entry.host_name = "x";
        entry.canonical_name = "";
        assert_eq!(validate_entry(Some(&entry)), Err("empty canonical_name"));
        entry.canonical_name = "other";
        assert_eq!(validate_entry(Some(&entry)), Err("spec name mismatch"));
        entry.spec = None;
        assert_eq!(validate_entry(Some(&entry)), Err("missing spec"));
    }
}
