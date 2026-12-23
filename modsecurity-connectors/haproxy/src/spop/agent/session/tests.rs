// SPDX-License-Identifier: Apache-2.0
//! Deterministic partial ACK writes/cancellation through the production delivery
//! future and actual SDK. These are I/O ownership tests, not HTTP host evidence.

use super::*;
use crate::spop::diagnostic::DiagnosticHeader;
use std::{
    fs::{self, DirBuilder},
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
    pin::Pin,
    task::{Context, Poll},
};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
struct PartialWriter {
    written: usize,
    fail: bool,
}
impl AsyncWrite for PartialWriter {
    fn poll_write(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
        input: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        if self.written == 0 {
            let count = input.len().min(17);
            self.written += count;
            Poll::Ready(Ok(count))
        } else if self.fail {
            Poll::Ready(Err(std::io::Error::from(ErrorKind::BrokenPipe)))
        } else {
            Poll::Pending
        }
    }
    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Poll::Ready(Ok(()))
    }
    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

#[tokio::test(flavor = "current_thread")]
async fn partial_ack_error_deadline_and_cancel_keep_native_ownership_until_one_typed_cleanup() {
    let _owner = crate::NATIVE_SDK_TEST_OWNER.lock().await;
    let path = std::env::temp_dir().join(format!("hs-ack-owner-{}", std::process::id()));
    DirBuilder::new().mode(0o700).create(&path).unwrap();
    let scratch = Scratch(path);
    let rules = scratch.0.join("rules.conf");
    fs::write(&rules, "SecRuleEngine On\nSecRule REQUEST_HEADERS:X-Unit \"@streq deny\" \"id:885001,phase:1,deny,status:403\"\n").unwrap();
    let config = scratch.0.join("runtime.conf");
    fs::write(&config, format!("enabled=on\nrules_file={}\nevent_path={}\nrequest_body_mode=streaming\nresponse_body_mode=streaming\nphase4_mode=safe\n", rules.display(), scratch.0.join("events.jsonl").display())).unwrap();
    let backend = Backend::load(
        config.to_str().unwrap(),
        Some("ack-native-owner".to_owned()),
    )
    .unwrap();
    let registry = CompanionRegistry::new();
    for (id, fail, cancel, deny, expected) in [
        ("partial-error", true, false, false, "connector_error"),
        ("partial-deadline", false, false, false, "engine_timeout"),
        ("partial-cancel", false, true, false, "connector_error"),
        ("deny-partial-error", true, false, true, "connector_error"),
    ] {
        let sample = DiagnosticRequest {
            method: "GET",
            uri: "/",
            http_version: "1.1",
            body: b"",
            host: Some("owner.test"),
            request_id: Some(id),
            client: "192.0.2.10:54321".parse().unwrap(),
            server: "192.0.2.20:8080".parse().unwrap(),
            headers: vec![DiagnosticHeader {
                name: "X-Unit",
                value: if deny {
                    b"deny".as_slice()
                } else {
                    b"allow".as_slice()
                },
            }],
        };
        let prepared = prepare(&backend, &registry, sample, end(5000)).unwrap();
        assert_eq!(prepared.handle.is_some(), !deny);
        assert_eq!(registry.stats().unwrap().occupied, usize::from(!deny));
        let mut writer = PartialWriter { written: 0, fail };
        let mut delivery = Box::pin(deliver(
            &mut writer,
            prepared,
            1,
            1,
            65536,
            end(if cancel { 5000 } else { 20 }),
        ));
        if cancel {
            assert!(
                tokio::time::timeout(Duration::from_millis(5), delivery.as_mut())
                    .await
                    .is_err()
            );
            assert_eq!(registry.stats().unwrap().occupied, 1);
            let current = fs::read_to_string(scratch.0.join("events.jsonl")).unwrap();
            assert!(!current.lines().any(|line| {
                let row: serde_json::Value = serde_json::from_str(line).unwrap();
                row["transaction_id"] == id && row["event"] == "transaction_cleanup"
            }));
        } else {
            let code = delivery.as_mut().await.unwrap_err().code;
            assert_eq!(
                code,
                if fail {
                    ErrorCode::Io
                } else {
                    ErrorCode::Timeout
                }
            );
        }
        drop(delivery);
        assert_eq!(writer.written, 17);
        assert_eq!(registry.stats().unwrap().occupied, 0);
        let current = fs::read_to_string(scratch.0.join("events.jsonl")).unwrap();
        let rows: Vec<serde_json::Value> = current
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .filter(|row: &serde_json::Value| row["transaction_id"] == id)
            .collect();
        assert!(rows.iter().any(|row| row["event"] == expected));
        assert_eq!(
            rows.iter()
                .filter(|row| row["event"] == "transaction_cleanup")
                .count(),
            1
        );
        assert_eq!(rows.last().unwrap()["cleanup_reason"], "transaction_error");
        assert!(rows.iter().all(
            |row| row["client_disconnected"] == false && row["upstream_disconnected"] == false
        ));
        assert!(rows
            .iter()
            .all(|row| row["actual_action"].as_str().unwrap_or_default().is_empty()));
        if deny {
            assert!(rows.iter().any(|row| row["rule_id"] == "885001"));
        }
    }
    registry.shutdown_with_error(ErrorClass::Connector).unwrap();
    drop(registry);
    drop(backend);
}
