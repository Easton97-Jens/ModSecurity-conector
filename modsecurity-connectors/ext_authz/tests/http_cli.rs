// SPDX-License-Identifier: Apache-2.0
//! Actual HTTP service selection, malformed-input and graceful-drain controls.
#![cfg(unix)]
#![forbid(unsafe_code)]

use std::ffi::OsString;
use std::fs::{DirBuilder, OpenOptions};
use std::io::Write;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use envoy_types::pb::envoy::service::auth::v3::{
    authorization_client::AuthorizationClient, CheckRequest,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;
use tokio::process::{Child, Command};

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
        .env("ENGVOYEXT_PROC_AUTHZ_TRANSPORT", "http")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    command
}

async fn refused(mut command: Command, cause: &str) {
    let output = tokio::time::timeout(Duration::from_secs(10), command.output())
        .await
        .expect("invalid HTTP configuration did not terminate")
        .unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{error}");
    assert!(error.contains(cause), "{error}");
    assert!(!error.contains("serving ext_proc on "), "{error}");
}

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("hca{}-{nonce:x}", std::process::id()));
        DirBuilder::new().mode(0o700).create(&path).unwrap();
        Self(path)
    }

    fn socket(&self) -> PathBuf {
        self.0.join("a.sock")
    }

    fn write(&self, name: &str, data: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
            .unwrap()
            .write_all(data)
            .unwrap();
        path
    }

    fn assert_no_transaction(&self) {
        match std::fs::read(self.0.join("events.jsonl")) {
            Ok(bytes) => assert!(
                bytes.is_empty(),
                "malformed input reached a native transaction"
            ),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => panic!("cannot inspect native evidence: {error}"),
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn start(fixture: &Fixture) -> (Child, String) {
    let rules = fixture.write("rules.conf", b"SecRuleEngine On\n");
    let config = fixture.write(
        "runtime.conf",
        format!(
            "enabled=on\nrules_file={}\ntransaction_id_header=x-request-id\nrequest_body_mode=buffered\nresponse_body_mode=streaming\nphase4_mode=off\nevent_path={}\n",
            rules.display(), fixture.0.join("events.jsonl").display()
        ).as_bytes(),
    );
    let log_path = fixture.0.join("service.log");
    let log = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&log_path)
        .unwrap();
    let mut child = command()
        .env("ENGVOYEXT_PROC_AUTHZ_HTTP_SOCKET", fixture.socket())
        .env("ENGVOYEXT_PROC_RUNTIME_CONFIG", config)
        .env("ENGVOYEXT_PROC_MAX_ACTIVE_STREAMS", "2")
        .env("ENGVOYEXT_PROC_STREAM_IDLE_TIMEOUT_MS", "250")
        .env("ENGVOYEXT_PROC_STREAM_MAX_LIFETIME_MS", "2000")
        .env("MSCONNECTOR_ENVOY_NATIVE_RUN_ID", "operator-http-cli")
        .stderr(Stdio::from(log))
        .spawn()
        .unwrap();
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
    .expect("HTTP native readiness deadline");
    assert_eq!(
        std::fs::metadata(fixture.socket())
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    (child, endpoint)
}

async fn stop(child: &mut Child, fixture: &Fixture) {
    let status = Command::new("/bin/kill")
        .arg("-TERM")
        .arg(child.id().unwrap().to_string())
        .status()
        .await
        .unwrap();
    assert!(status.success());
    assert!(tokio::time::timeout(Duration::from_secs(3), child.wait())
        .await
        .expect("HTTP graceful shutdown deadline")
        .unwrap()
        .success());
    assert!(
        !fixture.socket().exists(),
        "HTTP socket survived graceful shutdown"
    );
}

async fn exchange(path: &Path, wire: &[u8], half_close: bool) -> Vec<u8> {
    let mut stream = UnixStream::connect(path).await.unwrap();
    stream.write_all(wire).await.unwrap();
    if half_close {
        stream.shutdown().await.unwrap();
    }
    let mut reply = Vec::new();
    tokio::time::timeout(
        Duration::from_secs(2),
        stream.take(8193).read_to_end(&mut reply),
    )
    .await
    .expect("bounded HTTP error reply deadline")
    .unwrap();
    assert!(reply.len() <= 8192);
    reply
}

fn incomplete_body() -> Vec<u8> {
    b"POST /incomplete HTTP/1.1\r\nhost: example.test\r\ncontent-length: 2\r\nx-msconnector-envoy-context: 1\r\nx-msconnector-envoy-source-address: a=127.0.0.1\r\nx-msconnector-envoy-source-port: p=32101\r\nx-msconnector-envoy-destination-address: a=127.0.0.1\r\nx-msconnector-envoy-destination-port: p=54321\r\nx-msconnector-envoy-protocol: protocol=HTTP/1.1\r\nx-msconnector-envoy-tls: tls=TLSv1.3\r\nx-msconnector-envoy-original-length: cl=2\r\n\r\nx".to_vec()
}

#[tokio::test]
async fn http_requires_an_explicit_socket() {
    refused(command(), "requires ENGVOYEXT_PROC_AUTHZ_HTTP_SOCKET").await;
}

#[tokio::test]
async fn unknown_authorization_transport_is_not_a_default() {
    let mut child = command();
    child.env("ENGVOYEXT_PROC_AUTHZ_TRANSPORT", "unknown");
    refused(child, "must be grpc or http").await;
}

#[tokio::test]
async fn non_unicode_http_configuration_cannot_select_a_fallback() {
    for name in [
        "ENGVOYEXT_PROC_AUTHZ_TRANSPORT",
        "ENGVOYEXT_PROC_AUTHZ_HTTP_SOCKET",
    ] {
        let mut child = command();
        child.env(name, OsString::from_vec(vec![0xff]));
        refused(child, &format!("{name} is not valid UTF-8")).await;
    }
}

#[tokio::test]
async fn grpc_mode_refuses_a_http_socket_setting() {
    let mut child = command();
    child
        .env("ENGVOYEXT_PROC_AUTHZ_TRANSPORT", "grpc")
        .env("ENGVOYEXT_PROC_AUTHZ_HTTP_SOCKET", "/fixture/a.sock");
    refused(child, "requires HTTP authorization").await;
}

#[tokio::test]
async fn relative_http_socket_is_refused_before_readiness() {
    let mut child = command();
    child.env("ENGVOYEXT_PROC_AUTHZ_HTTP_SOCKET", "relative.sock");
    refused(child, "socket path is unsafe or unsupported").await;
}

#[tokio::test]
async fn startup_never_deletes_an_existing_socket_path() {
    let fixture = Fixture::new();
    let path = fixture.write("a.sock", b"owned-existing-fixture");
    let mut child = command();
    child.env("ENGVOYEXT_PROC_AUTHZ_HTTP_SOCKET", path);
    refused(child, "socket path must be unused").await;
    assert_eq!(
        std::fs::read(fixture.socket()).unwrap(),
        b"owned-existing-fixture"
    );
}

#[tokio::test]
async fn startup_refuses_a_public_socket_directory() {
    let fixture = Fixture::new();
    std::fs::set_permissions(&fixture.0, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut child = command();
    child.env("ENGVOYEXT_PROC_AUTHZ_HTTP_SOCKET", fixture.socket());
    refused(child, "parent must be owned and mode 0700").await;
    assert!(!fixture.socket().exists());
}

#[tokio::test]
async fn actual_http_parser_rejects_bad_or_incomplete_input_before_native_admission() {
    let fixture = Fixture::new();
    let (mut child, endpoint) = start(&fixture).await;
    let mut grpc = AuthorizationClient::connect(format!("http://{endpoint}"))
        .await
        .unwrap();
    assert_eq!(
        grpc.check(CheckRequest::default())
            .await
            .unwrap_err()
            .code(),
        tonic::Code::Unimplemented
    );
    drop(grpc);
    let cases: Vec<(&[u8], &[u8])> = vec![
        (b"GET / HTTP/1.1\r\nhost: example.test\r\ncontent-length: 0\r\n\r\n", b"HTTP/1.1 503 "),
        (b"POST / HTTP/1.1\r\nhost: example.test\r\ncontent-length: 1\r\ncontent-length: 2\r\n\r\nx", b"HTTP/1.1 503 "),
        (b"POST / HTTP/1.1\r\nhost: example.test\r\ncontent-length: 1048577\r\n\r\n", b"HTTP/1.1 503 "),
        (b"GET / HTTP/1.1\r\nhost:", b"HTTP/1.1 503 "),
    ];
    for (wire, expected) in cases {
        let reply = exchange(&fixture.socket(), wire, true).await;
        assert!(reply.starts_with(expected), "{reply:?}");
        fixture.assert_no_transaction();
    }
    let reply = exchange(&fixture.socket(), &incomplete_body(), true).await;
    assert!(reply.starts_with(b"HTTP/1.1 503 "), "{reply:?}");
    let timed_out = exchange(&fixture.socket(), &incomplete_body(), false).await;
    assert!(timed_out.starts_with(b"HTTP/1.1 503 "), "{timed_out:?}");
    fixture.assert_no_transaction();
    stop(&mut child, &fixture).await;
    fixture.assert_no_transaction();
}

#[tokio::test]
async fn actual_shutdown_drains_a_partial_http_connection_and_removes_the_socket() {
    let fixture = Fixture::new();
    let (mut child, _) = start(&fixture).await;
    let mut partial = UnixStream::connect(fixture.socket()).await.unwrap();
    partial.write_all(&incomplete_body()).await.unwrap();
    stop(&mut child, &fixture).await;
    let mut bytes = Vec::new();
    tokio::time::timeout(Duration::from_secs(1), partial.read_to_end(&mut bytes))
        .await
        .expect("HTTP peer survived service shutdown")
        .unwrap();
    fixture.assert_no_transaction();
}
