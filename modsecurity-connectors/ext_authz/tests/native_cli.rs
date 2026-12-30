// SPDX-License-Identifier: Apache-2.0
//! Canonical standalone role, omitted-input compatibility and startup refusal.
#![cfg(unix)]
#![forbid(unsafe_code)]

use std::ffi::OsString;
use std::fs::{DirBuilder, OpenOptions};
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::process::Stdio;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use envoy_types::pb::envoy::service::auth::v3::{
    authorization_client::AuthorizationClient, CheckRequest,
};
use tokio::process::Command;

fn command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_envoy-ext-authz"));
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("ENGVOYEXT_PROC_")
            || name == "MSCONNECTOR_ENVOY_NATIVE_RUN_ID"
        {
            command.env_remove(name);
        }
    }
    command
        .env("ENGVOYEXT_PROC_LISTEN", "127.0.0.1:0")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    command
}

async fn refused(mut command: Command, cause: &str) {
    let output = tokio::time::timeout(Duration::from_secs(10), command.output())
        .await
        .expect("invalid standalone configuration did not terminate")
        .unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{error}");
    assert!(error.contains(cause), "{error}");
    assert!(!error.contains("serving ext_proc on "), "{error}");
}

#[tokio::test]
async fn standalone_cannot_select_the_direct_profile() {
    let mut child = command();
    child.env("ENGVOYEXT_PROC_COMPOSITE", "0");
    refused(child, "requires canonical composite mode").await;
}

#[tokio::test]
async fn standalone_rejects_non_loopback_before_readiness() {
    let mut child = command();
    child.env("ENGVOYEXT_PROC_LISTEN", "0.0.0.0:0");
    refused(child, "requires a loopback listener").await;
}

#[tokio::test]
async fn explicit_empty_rules_do_not_use_the_demo_fallback() {
    let mut child = command();
    child.env("ENGVOYEXT_PROC_RULES_FILE", "");
    refused(child, "select exactly one nonempty").await;
}

#[tokio::test]
async fn explicit_empty_runtime_does_not_use_the_demo_fallback() {
    let mut child = command();
    child.env("ENGVOYEXT_PROC_RUNTIME_CONFIG", "");
    refused(child, "select exactly one nonempty").await;
}

#[tokio::test]
async fn ambiguous_operator_rule_inputs_are_rejected() {
    let mut child = command();
    child
        .env("ENGVOYEXT_PROC_RULES_FILE", "/fixture/rules")
        .env("ENGVOYEXT_PROC_RUNTIME_CONFIG", "/fixture/runtime");
    refused(child, "select exactly one nonempty").await;
}

#[tokio::test]
async fn zero_message_limit_is_rejected() {
    let mut child = command();
    child.env("ENGVOYEXT_PROC_MAX_MESSAGE_BYTES", "0");
    refused(child, "invalid ENGVOYEXT_PROC_MAX_MESSAGE_BYTES").await;
}

#[tokio::test]
async fn invalid_unicode_never_selects_a_default_listener() {
    let mut child = command();
    child.env("ENGVOYEXT_PROC_LISTEN", OsString::from_vec(vec![0xff]));
    refused(child, "ENGVOYEXT_PROC_LISTEN is not valid UTF-8").await;
}

struct Fixture(std::path::PathBuf);

impl Fixture {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "rust-standalone-authz-{}-{nonce}",
            std::process::id()
        ));
        DirBuilder::new().mode(0o700).create(&path).unwrap();
        Self(path)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[tokio::test]
async fn omitted_rules_start_canonical_authz_and_stop_gracefully() {
    let fixture = Fixture::new();
    let log_path = fixture.0.join("service.log");
    let log = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&log_path)
        .unwrap();
    let mut child = command().stderr(Stdio::from(log)).spawn().unwrap();
    let endpoint = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let text = std::fs::read_to_string(&log_path).unwrap();
            assert!(text.len() <= 64 * 1024);
            assert!(child.try_wait().unwrap().is_none(), "{text}");
            if let Some(address) = text
                .lines()
                .find_map(|line| line.split("serving ext_proc on ").nth(1))
                .and_then(|tail| tail.split_whitespace().next())
            {
                assert!(text.contains("loaded ModSecurity v"), "{text}");
                break address.to_owned();
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("canonical standalone readiness deadline");
    let mut client = AuthorizationClient::connect(format!("http://{endpoint}"))
        .await
        .unwrap();
    let invalid = client.check(CheckRequest::default()).await.unwrap_err();
    assert_eq!(invalid.code(), tonic::Code::InvalidArgument);
    drop(client);
    let status = Command::new("/bin/kill")
        .arg("-TERM")
        .arg(child.id().unwrap().to_string())
        .status()
        .await
        .unwrap();
    assert!(status.success());
    assert!(tokio::time::timeout(Duration::from_secs(8), child.wait())
        .await
        .expect("standalone graceful shutdown deadline")
        .unwrap()
        .success());
}
