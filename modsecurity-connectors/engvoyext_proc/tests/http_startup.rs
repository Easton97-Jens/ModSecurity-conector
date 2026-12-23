// SPDX-License-Identifier: Apache-2.0
//! Explicit HTTP mode must never silently select the direct request owner.
#![cfg(all(unix, feature = "native-engine"))]
#![forbid(unsafe_code)]

use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

#[tokio::test]
async fn http_transport_requires_the_composite_owner_before_native_startup() {
    let mut command = Command::new(env!("CARGO_BIN_EXE_engvoyext_proc"));
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("ENGVOYEXT_PROC_") {
            command.env_remove(name);
        }
    }
    let output = tokio::time::timeout(
        Duration::from_secs(10),
        command
            .env("ENGVOYEXT_PROC_RULES_FILE", "/fixture/explicit-rules")
            .env("ENGVOYEXT_PROC_LISTEN", "127.0.0.1:0")
            .env("ENGVOYEXT_PROC_COMPOSITE", "0")
            .env("ENGVOYEXT_PROC_AUTHZ_TRANSPORT", "http")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .output(),
    )
    .await
    .expect("invalid HTTP/direct configuration deadline")
    .unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{error}");
    assert!(
        error.contains("HTTP authorization requires canonical composite mode"),
        "{error}"
    );
    assert!(!error.contains("serving ext_proc on "), "{error}");
    assert!(!error.contains("loaded ModSecurity v"), "{error}");
}
