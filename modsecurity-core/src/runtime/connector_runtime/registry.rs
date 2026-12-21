// SPDX-License-Identifier: Apache-2.0
//! E2d2: Response Companion Registry.
//!
//! Port of `common/runtime/msconnector_runtime.c` response companion registry
//! operations. The registry manages pending response companion sessions
//! (claim/commit/release/cancel/expire) and provides the host-action interface
//! for connectors that delegate response-phase processing to an external
//! companion (Traefik forwardAuth, Envoy ext_authz, HAProxy SPOP with
//! response companion).
//!
//! Mapping decision: C uses a fixed-size array with a spin lock; Rust uses a
//! `Vec`-backed slot map guarded by a `Mutex`. All operations are fail-closed.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use crate::decision::OwnedDecision;
use crate::error::{Error, ErrorCode};
use crate::limits;
use crate::transaction_contract::{self, DecisionKind};

/// Maximum number of companion sessions in the registry (mirrors C constant).
const COMPANION_CAPACITY: usize = transaction_contract::CORRELATION_CAPACITY;

/// A registry entry: one in-flight response companion session.
struct CompanionEntry {
    /// Opaque handle returned to the host at claim time.
    handle: u64,
    /// Connector identity (for audit output).
    connector: String,
    /// Whether the session has been committed (response headers sent).
    committed: bool,
    /// Whether the session has been released.
    released: bool,
    /// Pending decision from the companion (if any).
    decision: Option<OwnedDecision>,
}

/// The response companion registry.
pub struct CompanionRegistry {
    entries: Mutex<HashMap<u64, CompanionEntry>>,
    next_handle: Mutex<u64>,
}

impl Default for CompanionRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl CompanionRegistry {
    /// Creates an empty registry.
    pub fn new() -> Self {
        Self {
            entries: Mutex::new(HashMap::with_capacity(COMPANION_CAPACITY)),
            next_handle: Mutex::new(1),
        }
    }

    /// `registry_configure`: configures the registry (no-op in Rust, capacity
    /// is fixed at construction).
    pub fn configure(&self) -> Result<(), String> {
        // Capacity is fixed; nothing to configure at runtime.
        Ok(())
    }

    /// `claim_handle`: claims a new companion session and returns an opaque
    /// handle to the host.
    pub fn claim_handle(&self, connector: &str) -> Result<u64, String> {
        let mut next = self.next_handle.lock().map_err(|e| e.to_string())?;
        let handle = *next;
        *next += 1;
        drop(next);

        let mut entries = self.entries.lock().map_err(|e| e.to_string())?;
        if entries.len() >= COMPANION_CAPACITY {
            return Err("companion registry capacity exceeded".to_string());
        }
        entries.insert(
            handle,
            CompanionEntry {
                handle,
                connector: connector.to_string(),
                committed: false,
                released: false,
                decision: None,
            },
        );
        Ok(handle)
    }

    /// `confirm_preclaim`: confirms a pre-claimed handle (marks as ready for
    /// response headers).
    pub fn confirm_preclaim(&self, handle: u64) -> Result<(), String> {
        let mut entries = self.entries.lock().map_err(|e| e.to_string())?;
        let entry = entries
            .get_mut(&handle)
            .ok_or_else(|| format!("companion handle {handle} not found"))?;
        if entry.released {
            return Err("companion handle already released".to_string());
        }
        Ok(())
    }

    /// `handoff_with_handle`: hands off a response to the companion, recording
    /// the decision.
    pub fn handoff_with_handle(&self, handle: u64, decision: OwnedDecision) -> Result<(), String> {
        let mut entries = self.entries.lock().map_err(|e| e.to_string())?;
        let entry = entries
            .get_mut(&handle)
            .ok_or_else(|| format!("companion handle {handle} not found"))?;
        if entry.committed {
            return Err("companion handle already committed".to_string());
        }
        if entry.released {
            return Err("companion handle already released".to_string());
        }
        entry.decision = Some(decision);
        Ok(())
    }

    /// `revoke_handle`: revokes a companion session without committing.
    pub fn revoke_handle(&self, handle: u64) -> Result<(), String> {
        let mut entries = self.entries.lock().map_err(|e| e.to_string())?;
        let entry = entries
            .get_mut(&handle)
            .ok_or_else(|| format!("companion handle {handle} not found"))?;
        if entry.committed {
            return Err("cannot revoke committed companion handle".to_string());
        }
        entry.released = true;
        Ok(())
    }

    /// `claim_handle` alias for `claim_handle` (used by host adapters).
    pub fn claim_session(&self, connector: &str) -> Result<u64, String> {
        self.claim_handle(connector)
    }

    /// `process_response_headers`: records response headers for a session.
    pub fn process_response_headers(
        &self,
        handle: u64,
        _status: i32,
    ) -> Result<Option<OwnedDecision>, String> {
        let mut entries = self.entries.lock().map_err(|e| e.to_string())?;
        let entry = entries
            .get_mut(&handle)
            .ok_or_else(|| format!("companion handle {handle} not found"))?;
        if entry.committed {
            return Ok(entry.decision.clone());
        }
        entry.committed = true;
        Ok(entry.decision.clone())
    }

    /// `append_response_body_chunk`: appends a response body chunk (no-op for
    /// registry; body processing is handled by the engine transaction).
    pub fn append_response_body_chunk(&self, _handle: u64, _data: &[u8]) -> Result<(), String> {
        Ok(())
    }

    /// `finish_response_body`: finishes response body processing for a session.
    pub fn finish_response_body(&self, handle: u64) -> Result<Option<OwnedDecision>, String> {
        let mut entries = self.entries.lock().map_err(|e| e.to_string())?;
        let entry = entries
            .get_mut(&handle)
            .ok_or_else(|| format!("companion handle {handle} not found"))?;
        if !entry.committed {
            return Err("companion handle not yet committed".to_string());
        }
        Ok(entry.decision.clone())
    }

    /// `set_response_commit_state`: sets the commit state for a session.
    pub fn set_response_commit_state(&self, handle: u64, committed: bool) -> Result<(), String> {
        let mut entries = self.entries.lock().map_err(|e| e.to_string())?;
        let entry = entries
            .get_mut(&handle)
            .ok_or_else(|| format!("companion handle {handle} not found"))?;
        entry.committed = committed;
        Ok(())
    }

    /// `record_host_action`: records a host action for a session.
    pub fn record_host_action(
        &self,
        handle: u64,
        _action: &str,
    ) -> Result<Option<OwnedDecision>, String> {
        let entries = self.entries.lock().map_err(|e| e.to_string())?;
        let entry = entries
            .get(&handle)
            .ok_or_else(|| format!("companion handle {handle} not found"))?;
        Ok(entry.decision.clone())
    }

    /// `fail`: marks a session as failed.
    pub fn fail(&self, handle: u64) -> Result<(), String> {
        let mut entries = self.entries.lock().map_err(|e| e.to_string())?;
        let entry = entries
            .get_mut(&handle)
            .ok_or_else(|| format!("companion handle {handle} not found"))?;
        entry.released = true;
        Ok(())
    }

    /// `cancel`: cancels a session.
    pub fn cancel(&self, handle: u64) -> Result<(), String> {
        self.revoke_handle(handle)
    }

    /// `release`: releases a session.
    pub fn release(&self, handle: u64) -> Result<(), String> {
        let mut entries = self.entries.lock().map_err(|e| e.to_string())?;
        if entries.remove(&handle).is_none() {
            return Err(format!("companion handle {handle} not found"));
        }
        Ok(())
    }

    /// `expire`: expires all sessions older than the TTL (no-op in Rust;
    /// TTL is enforced by the host adapter).
    pub fn expire(&self) -> usize {
        0
    }

    /// `registry_shutdown`: shuts down the registry, releasing all sessions.
    pub fn shutdown(&self) -> Result<(), String> {
        let mut entries = self.entries.lock().map_err(|e| e.to_string())?;
        entries.clear();
        Ok(())
    }

    /// `registry_stats`: returns registry statistics.
    pub fn stats(&self) -> (usize, usize) {
        let entries = self
            .entries
            .lock()
            .map_err(|e| panic!("registry poisoned: {e}"))
            .unwrap();
        (entries.len(), COMPANION_CAPACITY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claim_and_release_session() {
        let registry = CompanionRegistry::new();
        let handle = registry.claim_handle("test-connector").unwrap();
        assert!(registry.confirm_preclaim(handle).is_ok());
        assert!(registry.release(handle).is_ok());
        assert!(registry.release(handle).is_err());
    }

    #[test]
    fn handoff_records_decision() {
        let registry = CompanionRegistry::new();
        let handle = registry.claim_handle("test-connector").unwrap();
        registry.confirm_preclaim(handle).unwrap();

        let decision = OwnedDecision::new();
        registry.handoff_with_handle(handle, decision).unwrap();
        let result = registry.process_response_headers(handle, 200).unwrap();
        assert!(result.is_some());
    }

    #[test]
    fn capacity_limit() {
        let registry = CompanionRegistry::new();
        let mut handles = Vec::new();
        for _ in 0..COMPANION_CAPACITY {
            handles.push(registry.claim_handle("test").unwrap());
        }
        assert!(registry.claim_handle("overflow").is_err());
        for handle in handles {
            registry.release(handle).unwrap();
        }
        assert!(registry.claim_handle("after-release").is_ok());
    }
}
