// SPDX-License-Identifier: Apache-2.0
//! Bounded private HTTP authorization on the canonical native owner.
#![forbid(unsafe_code)]

use std::{
    fs::{self, Permissions},
    io,
    net::IpAddr,
    os::{
        fd::AsFd,
        unix::{
            fs::{FileTypeExt, MetadataExt, PermissionsExt},
            net::{UnixListener as StdListener, UnixStream as StdStream},
        },
    },
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use envoy_types::pb::envoy::{
    config::core::v3::{address, socket_address, Address, HeaderMap, HeaderValue, SocketAddress},
    service::auth::v3::{
        attribute_context::{HttpRequest, Peer, Request as AuthRequest},
        check_response, AttributeContext, CheckRequest,
    },
};
use modsecurity_core::{
    headers,
    limits::{MAX_HEADER_COUNT, MAX_TOTAL_HEADER_BYTES},
    os,
    runtime::{
        connector_runtime::private_directory_ancestors_are_safe,
        http_authorization_service::request_head::{self, Limits, RequestHead},
    },
};
use tokio::{
    io::{AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{UnixListener, UnixStream},
    sync::{watch, Semaphore},
    task::JoinSet,
    time::{timeout_at, Instant},
};
use zeroize::Zeroizing;

use crate::{
    authz::{CompositeAuthorization, PreparedAuthorization, MAX_BODY_BYTES},
    header_value_bytes,
    server::{StreamLimits, MAX_ACTIVE_STREAMS},
};

pub(crate) const CONTEXT_HEADERS: [&str; 8] = [
    "x-msconnector-envoy-context",
    "x-msconnector-envoy-source-address",
    "x-msconnector-envoy-source-port",
    "x-msconnector-envoy-destination-address",
    "x-msconnector-envoy-destination-port",
    "x-msconnector-envoy-protocol",
    "x-msconnector-envoy-tls",
    "x-msconnector-envoy-original-length",
];
const RESERVED_LEASE: &str = "x-msconnector-composite-lease";
const RESPONSE_LIMIT: usize = 64 * 1024;

struct SocketFile {
    path: PathBuf,
    device: u64,
    inode: u64,
    owner: u32,
}

impl SocketFile {
    fn identity(&self) -> io::Result<fs::Metadata> {
        let meta = fs::symlink_metadata(&self.path)?;
        if !meta.file_type().is_socket()
            || meta.dev() != self.device
            || meta.ino() != self.inode
            || meta.uid() != self.owner
        {
            return Err(invalid("HTTP authorization socket identity changed"));
        }
        Ok(meta)
    }

    fn validate(&self) -> io::Result<()> {
        if self.identity()?.mode() & 0o777 != 0o600 {
            return Err(invalid("HTTP authorization socket permissions changed"));
        }
        Ok(())
    }
}

impl Drop for SocketFile {
    fn drop(&mut self) {
        if self.identity().is_ok() {
            let _ = fs::remove_file(&self.path);
        }
    }
}

pub(crate) struct Listener {
    socket: UnixListener,
    file: SocketFile,
    expected: (u32, u32),
}

impl Listener {
    pub(crate) fn bind(path: &Path) -> io::Result<Self> {
        let text = path
            .to_str()
            .ok_or_else(|| invalid("HTTP authorization socket requires UTF-8"))?;
        let parent = path
            .parent()
            .and_then(Path::to_str)
            .ok_or_else(|| invalid("HTTP authorization socket requires a private parent"))?;
        if !os::SUPPORTED
            || !path.is_absolute()
            || path.file_name().is_none()
            || text.len() >= 108
            || text.contains(['\0', '\r', '\n'])
            || !private_directory_ancestors_are_safe(parent)
        {
            return Err(invalid(
                "HTTP authorization socket path is unsafe or unsupported",
            ));
        }
        let expected = (os::effective_uid(), os::effective_gid());
        let meta = fs::symlink_metadata(parent)?;
        if !meta.is_dir() || meta.uid() != expected.0 || meta.mode() & 0o777 != 0o700 {
            return Err(invalid(
                "HTTP authorization parent must be owned and mode 0700",
            ));
        }
        match fs::symlink_metadata(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            _ => return Err(invalid("HTTP authorization socket path must be unused")),
        }
        let socket = StdListener::bind(path)?;
        let meta = fs::symlink_metadata(path)?;
        if !meta.file_type().is_socket() || meta.uid() != expected.0 {
            return Err(invalid(
                "HTTP authorization bound socket identity is invalid",
            ));
        }
        let file = SocketFile {
            path: path.to_owned(),
            device: meta.dev(),
            inode: meta.ino(),
            owner: meta.uid(),
        };
        fs::set_permissions(path, Permissions::from_mode(0o600))?;
        file.validate()?;
        os::set_listen_backlog(socket.as_fd(), 32)?;
        // Check the actual kernel primitive before declaring readiness.
        let probe = StdStream::connect(path)?;
        let (accepted, _) = socket.accept()?;
        for endpoint in [&probe, &accepted] {
            let peer = os::peer_credentials(endpoint.as_fd())?;
            if peer.pid <= 0 || (peer.uid, peer.gid) != expected {
                return Err(invalid("HTTP authorization kernel identity probe failed"));
            }
        }
        drop((probe, accepted));
        socket.set_nonblocking(true)?;
        Ok(Self {
            socket: UnixListener::from_std(socket)?,
            file,
            expected,
        })
    }

    pub(crate) async fn serve(
        self,
        authorization: CompositeAuthorization,
        limits: StreamLimits,
        mut shutdown: watch::Receiver<bool>,
    ) -> io::Result<()> {
        let maximum = limits.max_active_streams.min(MAX_ACTIVE_STREAMS).get();
        let admission = Arc::new(Semaphore::new(maximum));
        let mut tasks = JoinSet::new();
        loop {
            tokio::select! {
                biased;
                changed = shutdown.changed() => {
                    if changed.is_err() || *shutdown.borrow() { break; }
                }
                Some(result) = tasks.join_next(), if !tasks.is_empty() => {
                    if !matches!(result, Ok(Ok(()))) {
                        log::warn!("Envoy HTTP authorization connection ended with an error");
                    }
                }
                incoming = self.socket.accept() => {
                    let (stream, _) = incoming?;
                    self.file.validate()?;
                    let peer = os::peer_credentials(stream.as_fd())?;
                    if peer.pid <= 0 || (peer.uid, peer.gid) != self.expected { continue; }
                    let Ok(permit) = Arc::clone(&admission).try_acquire_owned() else { continue; };
                    let authorization = authorization.clone();
                    tasks.spawn(async move {
                        let _permit = permit;
                        serve_connection(stream, authorization, limits).await
                    });
                }
            }
        }
        let deadline =
            Instant::now() + Duration::from_millis(u64::from(limits.idle_timeout_ms.get()));
        while !tasks.is_empty() {
            if timeout_at(deadline, tasks.join_next()).await.is_err() {
                tasks.abort_all();
                while tasks.join_next().await.is_some() {}
                break;
            }
        }
        self.file.validate()?;
        Ok(())
    }
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn one<'a>(head: &'a RequestHead<'_>, name: &str) -> Result<&'a [u8], u16> {
    let mut found = head
        .headers()
        .iter()
        .filter(|header| headers::name_equals(header, name));
    let value = found.next().and_then(|header| header.value).ok_or(400u16)?;
    if found.next().is_some() {
        return Err(400);
    }
    Ok(value)
}

fn text(value: &[u8]) -> Result<&str, u16> {
    std::str::from_utf8(value).map_err(|_| 400)
}

fn prefixed<'a>(head: &'a RequestHead<'_>, name: &str, prefix: &str) -> Result<&'a str, u16> {
    text(one(head, name)?)?.strip_prefix(prefix).ok_or(400)
}

fn port(value: &str) -> Result<u16, u16> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(400);
    }
    value.parse().map_err(|_| 400)
}

fn peer(address: &str, port: u16) -> Result<Peer, u16> {
    address.parse::<IpAddr>().map_err(|_| 400u16)?;
    let mut socket = SocketAddress::default();
    socket.address = address.to_owned();
    socket.port_specifier = Some(socket_address::PortSpecifier::PortValue(u32::from(port)));
    let mut endpoint = Address::default();
    endpoint.address = Some(address::Address::SocketAddress(socket));
    let mut peer = Peer::default();
    peer.address = Some(endpoint);
    Ok(peer)
}

fn header(name: &[u8], value: &[u8]) -> Result<HeaderValue, u16> {
    let mut header = HeaderValue::default();
    header.key = text(name)?.to_owned();
    header.raw_value = value.to_vec();
    Ok(header)
}

fn map_head(head: &RequestHead<'_>) -> Result<CheckRequest, u16> {
    if one(head, CONTEXT_HEADERS[0])? != b"1" {
        return Err(400);
    }
    let source = peer(
        prefixed(head, CONTEXT_HEADERS[1], "a=")?,
        port(prefixed(head, CONTEXT_HEADERS[2], "p=")?)?,
    )?;
    let destination = peer(
        prefixed(head, CONTEXT_HEADERS[3], "a=")?,
        port(prefixed(head, CONTEXT_HEADERS[4], "p=")?)?,
    )?;
    let protocol = prefixed(head, CONTEXT_HEADERS[5], "protocol=")?;
    if !matches!(protocol, "HTTP/1.0" | "HTTP/1.1" | "HTTP/2" | "HTTP/3") {
        return Err(400);
    }
    let scheme = match prefixed(head, CONTEXT_HEADERS[6], "tls=")? {
        "" => "http",
        "TLSv1.2" | "TLSv1.3" => "https",
        _ => return Err(400),
    };
    let original_length = prefixed(head, CONTEXT_HEADERS[7], "cl=")?;
    if !original_length.is_empty()
        && (!original_length.bytes().all(|b| b.is_ascii_digit())
            || original_length.parse::<usize>().ok() != Some(head.content_length()))
    {
        return Err(400);
    }
    let metadata = head.metadata(&[]).map_err(|_| 400u16)?;
    let mut map = HeaderMap::default();
    for field in head.headers() {
        if CONTEXT_HEADERS
            .iter()
            .any(|name| headers::name_equals(field, name))
        {
            continue;
        }
        if headers::name_equals(field, "content-length") {
            if !original_length.is_empty() {
                map.headers
                    .push(header(field.name, original_length.as_bytes())?);
            }
            continue;
        }
        map.headers
            .push(header(field.name, field.value.ok_or(400u16)?)?);
    }
    let mut http = HttpRequest::default();
    http.method = text(metadata.method)?.to_owned();
    http.path = text(metadata.uri)?.to_owned();
    http.host = text(metadata.hostname)?.to_owned();
    http.scheme = scheme.to_owned();
    http.protocol = protocol.to_owned();
    http.header_map = Some(map);
    http.raw_body = head.body_prefix().to_vec();
    let mut request = AuthRequest::default();
    request.http = Some(http);
    let mut attributes = AttributeContext::default();
    attributes.source = Some(source);
    attributes.destination = Some(destination);
    attributes.request = Some(request);
    let mut check = CheckRequest::default();
    check.attributes = Some(attributes);
    Ok(check)
}

async fn read_request(stream: &mut UnixStream, deadline: Instant) -> Result<CheckRequest, u16> {
    let limits = Limits::new(MAX_TOTAL_HEADER_BYTES, MAX_HEADER_COUNT).map_err(|_| 503u16)?;
    let mut buffer = Zeroizing::new(Vec::new());
    let mut scratch = Zeroizing::new([0u8; 4096]);
    let (mut request, length) = loop {
        if let Some(head) = request_head::parse(&buffer, limits).map_err(|_| 400u16)? {
            if head.content_length() > MAX_BODY_BYTES {
                return Err(413);
            }
            break (map_head(&head)?, head.content_length());
        }
        let count = scratch
            .len()
            .min(limits.capacity().saturating_sub(buffer.len()));
        if count == 0 {
            return Err(400);
        }
        let n = timeout_at(deadline, stream.read(&mut scratch[..count]))
            .await
            .map_err(|_| 408u16)?
            .map_err(|_| 400u16)?;
        if n == 0 {
            return Err(400);
        }
        buffer.extend_from_slice(&scratch[..n]);
    };
    let http = request
        .attributes
        .as_mut()
        .and_then(|a| a.request.as_mut())
        .and_then(|r| r.http.as_mut())
        .ok_or(503u16)?;
    while http.raw_body.len() < length {
        let count = scratch.len().min(length - http.raw_body.len());
        let n = timeout_at(deadline, stream.read(&mut scratch[..count]))
            .await
            .map_err(|_| 408u16)?
            .map_err(|_| 400u16)?;
        if n == 0 {
            return Err(400);
        }
        http.raw_body.extend_from_slice(&scratch[..n]);
    }
    Ok(request)
}

fn valid_header(name: &str, value: &[u8]) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
        && value.iter().all(|b| *b == b'\t' || (*b >= 32 && *b != 127))
}

fn encode(prepared: &PreparedAuthorization, is_head: bool) -> io::Result<Zeroizing<Vec<u8>>> {
    let mut out = Zeroizing::new(Vec::new());
    match prepared.response.http_response.as_ref() {
        Some(check_response::HttpResponse::OkResponse(_)) => {
            if prepared.response.status.as_ref().map(|status| status.code) != Some(0) {
                return Err(invalid("ambiguous native HTTP authorization status"));
            }
            let transfer = prepared
                .transfer
                .as_ref()
                .ok_or_else(|| invalid("missing native HTTP transfer"))?;
            out.extend_from_slice(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\nconnection: close\r\nversion: 1\r\nlease: ");
            out.extend_from_slice(transfer.handle().as_bytes());
            out.extend_from_slice(b"\r\nx-envoy-auth-headers-to-remove: ");
            for name in CONTEXT_HEADERS
                .iter()
                .chain(std::iter::once(&RESERVED_LEASE))
            {
                out.extend_from_slice(name.as_bytes());
                out.push(b',');
            }
            out.pop();
            out.extend_from_slice(b"\r\n\r\n");
        }
        Some(check_response::HttpResponse::DeniedResponse(denied)) => {
            if prepared.transfer.is_some() {
                return Err(invalid("ambiguous native HTTP authorization"));
            }
            let status = denied
                .status
                .as_ref()
                .and_then(|s| u16::try_from(s.code).ok())
                .filter(|s| (300..=599).contains(s))
                .ok_or_else(|| {
                    invalid("native terminal status cannot be represented by HTTP authorization")
                })?;
            if denied.body.len() > RESPONSE_LIMIT {
                return Err(invalid("native HTTP reply exceeds its bound"));
            }
            // Envoy's HTTP client treats a 5xx authorization reply as a
            // service error. Carry a denied 403 and an operator-private
            // terminal marker instead; the mandatory response observer
            // restores only the validated native status before headers leave.
            let wire_status = if status >= 500 { 403 } else { status };
            let terminal = if status >= 500 {
                if !modsecurity_core::block_statuses::is_allowed(i32::from(status)) {
                    return Err(invalid("unsupported native terminal status"));
                }
                format!("request_block/{status}")
            } else {
                "request_block".to_owned()
            };
            out.extend_from_slice(format!("HTTP/1.1 {wire_status} Denied\r\ncontent-length: {}\r\nconnection: close\r\nversion: 1\r\nterminal: {terminal}\r\n", denied.body.len()).as_bytes());
            for option in &denied.headers {
                let field = option
                    .header
                    .as_ref()
                    .ok_or_else(|| invalid("missing native terminal header"))?;
                let value = header_value_bytes(field);
                if !valid_header(&field.key, value)
                    || [
                        "content-length",
                        "connection",
                        "lease",
                        "version",
                        "terminal",
                        "x-envoy-auth-headers-to-remove",
                    ]
                    .iter()
                    .any(|key| field.key.eq_ignore_ascii_case(key))
                {
                    return Err(invalid("invalid native terminal header"));
                }
                out.extend_from_slice(field.key.as_bytes());
                out.extend_from_slice(b": ");
                out.extend_from_slice(value);
                out.extend_from_slice(b"\r\n");
            }
            out.extend_from_slice(b"\r\n");
            if !is_head {
                out.extend_from_slice(denied.body.as_bytes());
            }
        }
        _ => return Err(invalid("missing native HTTP authorization result")),
    }
    if out.len() > RESPONSE_LIMIT {
        return Err(invalid("native HTTP reply exceeds its bound"));
    }
    Ok(out)
}

pub(crate) async fn write_prepared<W: AsyncWrite + Unpin>(
    stream: &mut W,
    prepared: PreparedAuthorization,
    deadline: Instant,
    is_head: bool,
) -> io::Result<()> {
    let bytes = encode(&prepared, is_head)?;
    let deadline = prepared
        .transfer
        .as_ref()
        .map_or(deadline, |guard| guard.expires().min(deadline));
    timeout_at(deadline, stream.write_all(&bytes))
        .await
        .map_err(|_| {
            io::Error::new(io::ErrorKind::TimedOut, "HTTP authorization write deadline")
        })??;
    if let Some(transfer) = prepared.transfer {
        transfer.confirm_written();
    }
    // This confirms the local complete write, never physical Envoy/client delivery.
    Ok(())
}

async fn write_error(stream: &mut UnixStream, status: u16, deadline: Instant) {
    let reply =
        format!("HTTP/1.1 {status} Error\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
    let _ = timeout_at(deadline, stream.write_all(reply.as_bytes())).await;
}

async fn serve_connection(
    mut stream: UnixStream,
    authorization: CompositeAuthorization,
    limits: StreamLimits,
) -> io::Result<()> {
    let lifetime = Duration::from_millis(u64::from(limits.max_lifetime_ms.get()));
    let deadline = Instant::now()
        + Duration::from_millis(u64::from(limits.idle_timeout_ms.get())).min(lifetime);
    let request = match read_request(&mut stream, deadline).await {
        Ok(request) => request,
        Err(status) => {
            // These are connector protocol/mapping failures before native
            // admission, never an Engine denial. A 503 makes the pinned
            // Envoy HTTP client use status_on_error and its authenticated
            // ext_authz_error host attributes; no fabricated lease is needed.
            log::warn!("Envoy HTTP authorization rejected input (protocol status {status})");
            write_error(&mut stream, 503, deadline).await;
            return Ok(());
        }
    };
    let is_head = request
        .attributes
        .as_ref()
        .and_then(|a| a.request.as_ref())
        .and_then(|r| r.http.as_ref())
        .is_some_and(|r| r.method == "HEAD");
    let prepared = match timeout_at(deadline, authorization.prepare_http(request)).await {
        Ok(Ok(prepared)) => prepared,
        _ => {
            write_error(&mut stream, 503, deadline).await;
            return Ok(());
        }
    };
    write_prepared(&mut stream, prepared, deadline, is_head).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::CompositeEngine;
    use envoy_types::pb::envoy::service::ext_proc::v3::{
        processing_request, HttpHeaders, ProcessingRequest,
    };
    use std::{
        fs::DirBuilder,
        num::NonZeroUsize,
        os::unix::fs::DirBuilderExt,
        pin::Pin,
        task::{Context, Poll},
        time::{SystemTime, UNIX_EPOCH},
    };

    #[tokio::test]
    async fn parser_keeps_typed_causes_before_the_service_error_envelope() {
        let incomplete = b"POST / HTTP/1.1\r\nhost: example.test\r\ncontent-length: 2\r\nx-msconnector-envoy-context: 1\r\nx-msconnector-envoy-source-address: a=127.0.0.1\r\nx-msconnector-envoy-source-port: p=32101\r\nx-msconnector-envoy-destination-address: a=127.0.0.1\r\nx-msconnector-envoy-destination-port: p=54321\r\nx-msconnector-envoy-protocol: protocol=HTTP/1.1\r\nx-msconnector-envoy-tls: tls=TLSv1.3\r\nx-msconnector-envoy-original-length: cl=2\r\n\r\nx";
        let cases: Vec<(&[u8], bool, u16)> = vec![
            (
                b"GET / HTTP/1.1\r\nhost: example.test\r\ncontent-length: 0\r\n\r\n",
                true,
                400,
            ),
            (
                b"POST / HTTP/1.1\r\nhost: example.test\r\ncontent-length: 1048577\r\n\r\n",
                true,
                413,
            ),
            (incomplete, true, 400),
            (incomplete, false, 408),
        ];
        for (wire, half_close, expected) in cases {
            let (mut client, mut service) = UnixStream::pair().unwrap();
            client.write_all(wire).await.unwrap();
            if half_close {
                client.shutdown().await.unwrap();
            }
            assert_eq!(
                read_request(&mut service, Instant::now() + Duration::from_millis(100))
                    .await
                    .unwrap_err(),
                expected
            );
        }
    }

    #[test]
    fn native_server_errors_use_a_denied_envelope_and_keep_original_body_bytes() {
        use envoy_types::pb::envoy::r#type::v3::HttpStatus;
        use envoy_types::pb::envoy::service::auth::v3::{CheckResponse, DeniedHttpResponse};
        for status in [500, 501, 502, 503, 504] {
            let mut denied = DeniedHttpResponse::default();
            let mut native_status = HttpStatus::default();
            native_status.code = status;
            denied.status = Some(native_status);
            denied.body = "native terminal bytes\r\n".to_owned();
            let mut response = CheckResponse::default();
            response.http_response = Some(check_response::HttpResponse::DeniedResponse(denied));
            let prepared = PreparedAuthorization {
                response,
                transfer: None,
            };
            let bytes = encode(&prepared, false).unwrap();
            assert!(bytes.starts_with(b"HTTP/1.1 403 Denied\r\n"));
            assert!(bytes
                .windows(format!("terminal: request_block/{status}\r\n").len())
                .any(|value| value == format!("terminal: request_block/{status}\r\n").as_bytes()));
            assert!(bytes.ends_with(b"\r\n\r\nnative terminal bytes\r\n"));
            let head = encode(&prepared, true).unwrap();
            assert!(head.ends_with(b"\r\n\r\n"));
            assert!(!head.ends_with(b"native terminal bytes\r\n"));
        }
    }

    struct Fixture(PathBuf);

    // Production has one native owner and one operator evidence identity per
    // process. Keep these SDK controls in that same boundary without changing
    // process-global environment or creating competing evidence writers.
    async fn isolated_native_owner(case: &str) -> bool {
        const CHILD: &str = "MSCONNECTOR_TEST_HTTP_OWNER_CASE";
        if std::env::var(CHILD).as_deref() == Ok(case) {
            assert_eq!(
                std::env::var("MSCONNECTOR_ENVOY_NATIVE_RUN_ID").unwrap(),
                "operator-native-http-unit"
            );
            return false;
        }
        let output = tokio::time::timeout(
            Duration::from_secs(15),
            tokio::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", case, "--nocapture"])
                .env(CHILD, case)
                .env(
                    "MSCONNECTOR_ENVOY_NATIVE_RUN_ID",
                    "operator-native-http-unit",
                )
                .kill_on_drop(true)
                .output(),
        )
        .await
        .expect("isolated native HTTP control deadline")
        .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success() && stdout.contains("test result: ok. 1 passed;"),
            "isolated native control failed: {}\n{}",
            stdout.chars().take(8192).collect::<String>(),
            stderr.chars().take(8192).collect::<String>()
        );
        true
    }
    impl Fixture {
        fn new() -> Self {
            let nonce = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!("eh{}-{nonce:x}", std::process::id()));
            DirBuilder::new().mode(0o700).create(&path).unwrap();
            Self(path)
        }

        fn engine(&self) -> (CompositeEngine, std::thread::JoinHandle<()>, StreamLimits) {
            let rules = self.0.join("rules.conf");
            let config = self.0.join("runtime.conf");
            fs::write(&rules, "SecRuleEngine On\n").unwrap();
            fs::write(&config, format!(
                "enabled=on\nrules_file={}\ntransaction_id_header=x-request-id\nrequest_body_mode=streaming\nresponse_body_mode=streaming\nphase4_mode=off\nevent_path={}\nresponse_companion_ttl=30000\nresponse_companion_pending_limit=1\nresponse_companion_total_limit=1\n",
                rules.display(), self.0.join("events.jsonl").display(),
            )).unwrap();
            let limits = StreamLimits {
                max_active_streams: NonZeroUsize::new(1).unwrap(),
                ..StreamLimits::default()
            };
            let (engine, worker) = CompositeEngine::start_with_configuration(
                config.to_str().unwrap().to_owned(),
                limits,
            )
            .unwrap();
            (engine, worker, limits)
        }

        fn rows(&self) -> Vec<serde_json::Value> {
            fs::read_to_string(self.0.join("events.jsonl"))
                .unwrap()
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect()
        }

        async fn cleanup(&self, id: &str) {
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if self.rows().iter().any(|row| {
                        row["event"] == "transaction_cleanup" && row["transaction_id"] == id
                    }) {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            })
            .await
            .expect("native HTTP cleanup deadline");
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn wire(id: &str) -> Vec<u8> {
        format!(
            "GET /ordinary%2Fpath?value=1 HTTP/1.1\r\nHost: example.test\r\nContent-Length: 0\r\nX-Request-ID: {id}\r\nx-msconnector-envoy-context: 1\r\nx-msconnector-envoy-source-address: a=192.0.2.10\r\nx-msconnector-envoy-source-port: p=41000\r\nx-msconnector-envoy-destination-address: a=192.0.2.20\r\nx-msconnector-envoy-destination-port: p=8080\r\nx-msconnector-envoy-protocol: protocol=HTTP/1.1\r\nx-msconnector-envoy-tls: tls=\r\nx-msconnector-envoy-original-length: cl=\r\n\r\n"
        ).into_bytes()
    }

    fn request(id: &str) -> CheckRequest {
        let bytes = wire(id);
        let head = request_head::parse(
            &bytes,
            Limits::new(MAX_TOTAL_HEADER_BYTES, MAX_HEADER_COUNT).unwrap(),
        )
        .unwrap()
        .unwrap();
        map_head(&head).unwrap()
    }

    #[test]
    fn host_framing_length_is_not_invented_as_an_original_client_header() {
        let request = request("mapped");
        let attributes = request.attributes.unwrap();
        let http = attributes.request.unwrap().http.unwrap();
        assert_eq!(http.path, "/ordinary%2Fpath?value=1");
        let headers = http.header_map.unwrap().headers;
        assert!(!headers
            .iter()
            .any(|header| header.key.eq_ignore_ascii_case("content-length")));
        assert!(!headers.iter().any(|header| CONTEXT_HEADERS
            .iter()
            .any(|key| header.key.eq_ignore_ascii_case(key))));
        assert!(headers
            .iter()
            .any(|header| header.key.eq_ignore_ascii_case("x-request-id")
                && header.raw_value == b"mapped"));
    }

    #[test]
    fn duplicate_or_invalid_authoritative_context_never_falls_back_to_request_data() {
        let base = String::from_utf8(wire("context")).unwrap();
        let duplicate = base.replace(
            "x-msconnector-envoy-context: 1\r\n",
            "x-msconnector-envoy-context: 1\r\nX-MSCONNECTOR-ENVOY-CONTEXT: 1\r\n",
        );
        for bytes in [
            duplicate,
            base.replace("a=192.0.2.10", "a=invalid"),
            base.replace("cl=\r\n", "cl=1\r\n"),
            base.replace("tls=\r\n", "tls=unknown\r\n"),
        ] {
            let head = request_head::parse(
                bytes.as_bytes(),
                Limits::new(MAX_TOTAL_HEADER_BYTES, MAX_HEADER_COUNT).unwrap(),
            )
            .unwrap()
            .unwrap();
            assert!(matches!(map_head(&head), Err(400)));
        }
    }

    #[tokio::test]
    async fn private_listener_preserves_existing_paths_and_cleans_only_its_socket() {
        let fixture = Fixture::new();
        let socket = fixture.0.join("auth.sock");
        fs::write(&socket, b"owned-existing-file").unwrap();
        assert!(Listener::bind(&socket).is_err());
        assert_eq!(fs::read(&socket).unwrap(), b"owned-existing-file");
        fs::remove_file(&socket).unwrap();
        fs::set_permissions(&fixture.0, Permissions::from_mode(0o755)).unwrap();
        assert!(Listener::bind(&socket).is_err());
        assert!(!socket.exists());
        fs::set_permissions(&fixture.0, Permissions::from_mode(0o700)).unwrap();
        let listener = Listener::bind(&socket).unwrap();
        assert_eq!(fs::symlink_metadata(&socket).unwrap().mode() & 0o777, 0o600);
        drop(listener);
        assert!(!socket.exists());
    }

    struct PartialFailure {
        written: usize,
    }
    impl AsyncWrite for PartialFailure {
        fn poll_write(
            mut self: Pin<&mut Self>,
            _: &mut Context<'_>,
            bytes: &[u8],
        ) -> Poll<io::Result<usize>> {
            if self.written == 17 {
                return Poll::Ready(Err(io::Error::from(io::ErrorKind::BrokenPipe)));
            }
            let count = bytes.len().min(17 - self.written);
            self.written += count;
            Poll::Ready(Ok(count))
        }
        fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }
        fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }

    struct PendingWrite;
    impl AsyncWrite for PendingWrite {
        fn poll_write(
            self: Pin<&mut Self>,
            _: &mut Context<'_>,
            _: &[u8],
        ) -> Poll<io::Result<usize>> {
            Poll::Pending
        }
        fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }
        fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }

    #[tokio::test]
    async fn partial_http_write_revokes_original_native_state_with_cause_and_recovers_capacity() {
        if isolated_native_owner("http_authz::tests::partial_http_write_revokes_original_native_state_with_cause_and_recovers_capacity").await { return; }
        let fixture = Fixture::new();
        let (engine, worker, limits) = fixture.engine();
        let authorization = CompositeAuthorization::new_http(engine.clone(), limits);
        let prepared = authorization
            .prepare_http(request("partial-write"))
            .await
            .unwrap();
        // HTTP serializes the guarded handle directly into a zeroizing wire
        // buffer; its otherwise-unused protobuf must not duplicate the lease.
        assert!(prepared.response.dynamic_metadata.is_none());
        let lease = prepared.transfer.as_ref().unwrap().handle().to_owned();
        let mut writer = PartialFailure { written: 0 };
        assert_eq!(
            write_prepared(
                &mut writer,
                prepared,
                Instant::now() + Duration::from_secs(2),
                false
            )
            .await
            .unwrap_err()
            .kind(),
            io::ErrorKind::BrokenPipe
        );
        assert_eq!(writer.written, 17);
        fixture.cleanup("partial-write").await;
        assert!(engine
            .claim(lease, Instant::now() + Duration::from_secs(1))
            .await
            .is_err());
        drop(
            authorization
                .prepare_http(request("recovery"))
                .await
                .unwrap(),
        );
        fixture.cleanup("recovery").await;
        drop((authorization, engine));
        worker.join().unwrap();
        let rows = fixture.rows();
        let first: Vec<_> = rows
            .iter()
            .filter(|row| row["transaction_id"] == "partial-write")
            .collect();
        assert!(first.iter().any(|row| row["event"] == "connector_error"));
        assert!(!first.iter().any(|row| row["event"] == "engine_timeout"));
        assert_eq!(
            first
                .iter()
                .filter(|row| row["event"] == "transaction_cleanup")
                .count(),
            1
        );
        assert_eq!(first.last().unwrap()["cleanup_reason"], "transaction_error");
    }

    #[tokio::test]
    async fn cancelled_http_write_keeps_the_original_native_cleanup_guard() {
        if isolated_native_owner(
            "http_authz::tests::cancelled_http_write_keeps_the_original_native_cleanup_guard",
        )
        .await
        {
            return;
        }
        let fixture = Fixture::new();
        let (engine, worker, limits) = fixture.engine();
        let authorization = CompositeAuthorization::new_http(engine.clone(), limits);
        let prepared = authorization
            .prepare_http(request("cancelled-write"))
            .await
            .unwrap();
        let mut writer = PendingWrite;
        assert!(tokio::time::timeout(
            Duration::from_millis(20),
            write_prepared(
                &mut writer,
                prepared,
                Instant::now() + Duration::from_secs(2),
                false
            )
        )
        .await
        .is_err());
        fixture.cleanup("cancelled-write").await;
        drop((authorization, engine));
        worker.join().unwrap();
        let rows = fixture.rows();
        assert!(rows.iter().any(|row| row["event"] == "connector_error"));
        assert_eq!(
            rows.iter()
                .filter(|row| row["event"] == "transaction_cleanup")
                .count(),
            1
        );
    }

    #[tokio::test]
    async fn write_guard_cancellation_cannot_revoke_a_fast_valid_observer_claim() {
        if isolated_native_owner(
            "http_authz::tests::write_guard_cancellation_cannot_revoke_a_fast_valid_observer_claim",
        )
        .await
        {
            return;
        }
        let fixture = Fixture::new();
        let (engine, worker, limits) = fixture.engine();
        let authorization = CompositeAuthorization::new_http(engine.clone(), limits);
        let prepared = authorization
            .prepare_http(request("claimed-write"))
            .await
            .unwrap();
        let lease = prepared.transfer.as_ref().unwrap().handle().to_owned();
        let session = engine
            .claim(lease, Instant::now() + Duration::from_secs(1))
            .await
            .unwrap();
        drop(prepared);
        tokio::time::sleep(Duration::from_millis(20)).await;
        let mut map = HeaderMap::default();
        map.headers.push(header(b":status", b"200").unwrap());
        let mut headers = HttpHeaders::default();
        headers.headers = Some(map);
        headers.end_of_stream = true;
        let mut message = ProcessingRequest::default();
        message.request = Some(processing_request::Request::ResponseHeaders(headers));
        assert!(session.inspect(Some(message)).await.unwrap().is_some());
        drop(session);
        fixture.cleanup("claimed-write").await;
        drop((authorization, engine));
        worker.join().unwrap();
        let rows = fixture.rows();
        assert!(!rows.iter().any(|row| row["event"] == "connector_error"));
        assert_eq!(
            rows.iter()
                .filter(|row| row["event"] == "transaction_cleanup")
                .count(),
            1
        );
        assert_eq!(rows.last().unwrap()["cleanup_reason"], "normal");
    }
}
