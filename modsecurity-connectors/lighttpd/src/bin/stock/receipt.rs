// SPDX-License-Identifier: Apache-2.0
//! Payload-free reference receipts from the finalized live Runtime snapshot.

use super::{
    spool::{pinned_directory, random_name},
    transport::Outcome,
};
use modsecurity_core::{
    decision_action::{self, DecisionAction},
    phase::Phase,
    transaction_contract::{self, ContractStatus, DecisionKind, ErrorClass, Mode, PHASE_MASK_ALL},
};
use rustix::{
    fs::{self, AtFlags, FileType, Mode as FileMode, OFlags},
    process::geteuid,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::File,
    io::{self, Write},
    os::fd::OwnedFd,
    path::Path,
};
use zeroize::{Zeroize, Zeroizing};

pub(super) struct Publisher {
    path: Option<Zeroizing<String>>,
    binding: Option<Zeroizing<String>>,
    invalid: bool,
}

impl Publisher {
    pub(super) fn load() -> Self {
        let path = env::var("STOCK_SIDECAR_RECEIPT_PATH");
        let binding = env::var("STOCK_SIDECAR_RECEIPT_BINDING");
        let invalid = matches!(&path, Err(env::VarError::NotUnicode(_)))
            || (path.as_ref().is_ok_and(|value| !value.is_empty())
                && matches!(&binding, Err(env::VarError::NotUnicode(_))));
        Self {
            path: path
                .ok()
                .filter(|value| !value.is_empty())
                .map(Zeroizing::new),
            binding: binding.ok().map(Zeroizing::new),
            invalid,
        }
    }

    /// Optional per-process one-shot output. An invalid opt-in never produces
    /// a receipt, and an existing destination is never replaced.
    pub(super) fn publish(&self, outcome: &Outcome) -> io::Result<()> {
        if self.invalid {
            return Err(invalid());
        }
        let Some(path) = self.path.as_deref() else {
            return Ok(());
        };
        let binding = self.binding.as_deref().ok_or_else(invalid)?;
        if binding.len() != 64
            || !binding
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(invalid());
        }
        let encoded = encode(outcome, binding)?;
        publish(path, &encoded)
    }
}

fn encode(outcome: &Outcome, binding: &str) -> io::Result<Zeroizing<Vec<u8>>> {
    let snapshot = outcome.snapshot.as_ref().ok_or_else(invalid)?;
    let contract = &snapshot.contract;
    if contract.status != ContractStatus::Cleaned
        || !contract.cleanup_started
        || !contract.cleanup_complete
        || !snapshot.finished
        || !(0..=599).contains(&snapshot.response_original_status)
    {
        return Err(invalid());
    }
    let transaction_digest = digest(&contract.transaction_id)?;
    let binding_digest = digest(binding)?;
    let allow = contract.engine_decision == DecisionKind::Allow
        && contract.action == DecisionAction::Allow
        && contract.error_class == ErrorClass::None;
    let mut record = json!({
        "schema_version": if allow { 1 } else { 2 },
        "connector":"lighttpd", "connector_profile":"lighttpd-stock-sidecar",
        "integration_mode":"traffic-owning-sidecar", "transport_version":"HTTP/1.1",
        "phase_observation":"runtime_snapshot_after_cleanup",
        "transaction_id_sha256":transaction_digest, "receipt_binding_sha256":binding_digest,
        "request_body_bytes":snapshot.request_body.bytes_seen,
        "response_body_bytes":snapshot.response_body.bytes_seen,
        "original_http_status":snapshot.response_original_status,
        "response_committed":contract.response_committed,
        "cleanup_status":"complete", "cleanup_complete":true,
        "payloads_persisted":false, "opaque_handles_persisted":false,
    });
    let phases = phase_sequence(contract.completed_phase_mask)?;
    record["observed_phase_sequence"] = json!(phases);
    if allow {
        if !outcome.message_complete
            || contract.completed_phase_mask != PHASE_MASK_ALL
            || !snapshot.response_headers_processed
            || !snapshot.response_headers_sent
            || !snapshot.response_body.finished
            || !contract.response_committed
            || !(100..=599).contains(&outcome.visible_status)
        {
            return Err(invalid());
        }
        record["engine_decision"] = json!("allow");
        record["actual_host_action"] = json!("allow");
        record["visible_http_status"] = json!(outcome.visible_status);
    } else {
        record["receipt_kind"] = json!("non_allow");
        record["last_completed_phase"] = json!(last_phase(contract.last_completed_phase)?);
        record["request_body_truncated"] = json!(snapshot.request_body.truncated);
        record["response_body_truncated"] = json!(snapshot.response_body.truncated);
        record["engine_decision"] = json!(transaction_contract::decision_kind_name(
            contract.engine_decision
        ));
        record["contract_action"] = json!(decision_action::name(contract.action));
        record["error_class"] = json!(transaction_contract::error_class_name(contract.error_class));
        record["mode"] = json!(match contract.mode {
            Mode::Safe => "safe",
            Mode::Strict => "strict",
        });
        record["response_headers_processed"] = json!(snapshot.response_headers_processed);
        record["response_headers_sent"] = json!(snapshot.response_headers_sent);
        record["response_body_finished"] = json!(snapshot.response_body.finished);
        record["created_at_ms"] = json!(contract.created_at_ms);
        record["completed_at_ms"] = json!(contract.completed_at_ms);
        record["cleanup_at_ms"] = json!(contract.cleanup_at_ms);
    }
    encode_bounded(&record)
}

fn encode_bounded(record: &Value) -> io::Result<Zeroizing<Vec<u8>>> {
    let mut encoded = Zeroizing::new(serde_json::to_vec(record).map_err(|_| invalid())?);
    encoded.push(b'\n');
    if encoded.len() >= 4096 {
        return Err(invalid());
    }
    Ok(encoded)
}

fn phase_sequence(mask: u32) -> io::Result<Vec<&'static str>> {
    let mut phases = Vec::new();
    let mut expected = 0;
    for (flag, phase) in [(1, "P1"), (2, "P2"), (4, "P3"), (8, "P4")] {
        if mask & flag == 0 {
            break;
        }
        expected |= flag;
        phases.push(phase);
    }
    if expected != mask {
        return Err(invalid());
    }
    Ok(phases)
}

fn last_phase(phase: Option<Phase>) -> io::Result<&'static str> {
    match phase {
        None => Ok("none"),
        Some(Phase::RequestHeaders) => Ok("P1"),
        Some(Phase::RequestBody) => Ok("P2"),
        Some(Phase::ResponseHeaders) => Ok("P3"),
        Some(Phase::ResponseBody) => Ok("P4"),
        _ => Err(invalid()),
    }
}

/// Ordinary SHA-256 interoperability uses the established RustCrypto API.
fn digest(value: &str) -> io::Result<String> {
    if value.is_empty() {
        return Err(invalid());
    }
    let mut bytes = Sha256::digest(value.as_bytes());
    let mut encoded = String::with_capacity(64);
    for byte in bytes.iter() {
        use std::fmt::Write as _;
        write!(&mut encoded, "{byte:02x}").map_err(|_| invalid())?;
    }
    let data: &mut [u8] = bytes.as_mut();
    data.zeroize();
    Ok(encoded)
}

fn publish(path: &str, data: &[u8]) -> io::Result<()> {
    if !path.starts_with('/') || path.len() >= 1012 || data.is_empty() || data.len() >= 4096 {
        return Err(invalid());
    }
    let path = Path::new(path);
    let parent = path.parent().and_then(Path::to_str).ok_or_else(invalid)?;
    let name = path.file_name().ok_or_else(invalid)?;
    let directory = pinned_directory(parent)?;
    let temporary = random_name("receipt-")?;
    let descriptor = fs::openat(
        &directory,
        temporary.as_str(),
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        FileMode::RUSR | FileMode::WUSR,
    )?;
    let mut pending = Pending {
        directory,
        name: temporary,
        file: File::from(descriptor),
    };
    let info = fs::fstat(&pending.file)?;
    if FileType::from_raw_mode(info.st_mode) != FileType::RegularFile
        || info.st_uid != geteuid().as_raw()
        || info.st_mode & 0o777 != 0o600
        || info.st_nlink != 1
    {
        return Err(invalid());
    }
    pending.file.write_all(data)?;
    pending.file.sync_all()?;
    fs::linkat(
        &pending.directory,
        pending.name.as_str(),
        &pending.directory,
        name,
        AtFlags::empty(),
    )?;
    Ok(())
}

struct Pending {
    directory: OwnedFd,
    name: Zeroizing<String>,
    file: File,
}
impl Drop for Pending {
    fn drop(&mut self) {
        let _ = fs::unlinkat(&self.directory, self.name.as_str(), AtFlags::empty());
    }
}
fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "stock-lighttpd receipt cannot be published",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs as stdfs,
        os::unix::fs::{DirBuilderExt, PermissionsExt},
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = env::temp_dir().join(format!(
                "sr-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            stdfs::DirBuilder::new().mode(0o700).create(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = stdfs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn publication_is_private_atomic_and_never_replaces_existing_output() {
        let fixture = Fixture::new();
        let path = fixture.0.join("result.json");
        publish(path.to_str().unwrap(), b"{\"fixture\":true}\n").unwrap();
        assert_eq!(
            stdfs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert!(publish(path.to_str().unwrap(), b"replacement").is_err());
        assert_eq!(stdfs::read(&path).unwrap(), b"{\"fixture\":true}\n");
        assert_eq!(stdfs::read_dir(&fixture.0).unwrap().count(), 1);
        stdfs::set_permissions(&fixture.0, stdfs::Permissions::from_mode(0o750)).unwrap();
        assert!(publish(fixture.0.join("other").to_str().unwrap(), b"x").is_err());
    }

    #[test]
    fn an_unobserved_or_absent_snapshot_cannot_be_an_allow_receipt() {
        let outcome = Outcome {
            snapshot: None,
            message_complete: true,
            visible_status: 200,
        };
        assert!(encode(&outcome, &"a".repeat(64)).is_err());
        assert!(encode_bounded(&json!({"oversized":"x".repeat(4096)})).is_err());
        assert!(phase_sequence(5).is_err());
        assert_eq!(
            phase_sequence(PHASE_MASK_ALL).unwrap(),
            vec!["P1", "P2", "P3", "P4"]
        );
    }
}
