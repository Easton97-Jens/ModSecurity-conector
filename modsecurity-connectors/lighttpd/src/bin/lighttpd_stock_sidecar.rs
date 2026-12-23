// SPDX-License-Identifier: Apache-2.0
//! A bounded HTTP/1.1 sidecar for the stock lighttpd profile.

#![forbid(unsafe_code)]

use std::{convert::Infallible, env, net::SocketAddr, rc::Rc, time::Duration};

use http_body_util::{BodyExt, Full};
use hyper::{
    body::{Bytes, Incoming},
    client::conn::http1,
    header::{self, HeaderName, HeaderValue},
    service::service_fn,
    HeaderMap, Method, Request, Response, StatusCode, Version,
};
use hyper_util::rt::{TokioIo, TokioTimer};
use modsecurity_connector_lighttpd::stock::{response_disposition, ResponseDisposition};
use modsecurity_core::{
    block_statuses,
    decision::{self, DecisionKind, OwnedDecision},
    headers::Header,
    request::{Endpoint, Request as RuleRequest},
    response::Response as RuleResponse,
    transaction_contract::ErrorClass,
};
use tokio::{
    net::{TcpListener, TcpStream},
    task::{JoinHandle, JoinSet, LocalSet},
    time::{timeout, Instant},
};

const BODY_LIMIT: usize = 1024 * 1024;
const HEADER_LIMIT: usize = 128;
const HEADER_BUFFER: usize = 128 * 1024;
const ACTIVE_LIMIT: usize = 16;
const EXCHANGE_TIMEOUT: Duration = Duration::from_secs(10);

type HttpResponse = Response<Full<Bytes>>;
#[path = "stock/runtime.rs"]
mod runtime;
use runtime::{Backend, Selection, Session};

struct Settings {
    listen: SocketAddr,
    upstream: SocketAddr,
    selection: Selection,
}

impl Settings {
    fn from_env() -> Result<Self, Box<dyn std::error::Error>> {
        let listen = match env::var("LIGHTTPD_STOCK_LISTEN") {
            Ok(value) => value.parse::<SocketAddr>()?,
            Err(env::VarError::NotPresent) => "127.0.0.1:8081".parse()?,
            Err(error) => return Err(error.into()),
        };
        let upstream = env::var("LIGHTTPD_STOCK_UPSTREAM")?.parse::<SocketAddr>()?;
        if !listen.ip().is_loopback() || !upstream.ip().is_loopback() || upstream.port() == 0 {
            return Err("the sidecar requires loopback listen and upstream addresses".into());
        }
        let configuration = env_text("LIGHTTPD_STOCK_RUNTIME_CONFIG")?;
        let rules = env_text("LIGHTTPD_STOCK_RULES_FILE")?;
        let selection = match (configuration, rules) {
            (Some(path), None) if !path.is_empty() => Selection::Configuration(path),
            (None, Some(path)) if !path.is_empty() => Selection::Rules(path),
            _ => return Err("select exactly one nonempty LIGHTTPD_STOCK_RUNTIME_CONFIG or LIGHTTPD_STOCK_RULES_FILE".into()),
        };
        Ok(Self {
            listen,
            upstream,
            selection,
        })
    }
}

fn env_text(name: &str) -> Result<Option<String>, Box<dyn std::error::Error>> {
    match env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(env::VarError::NotPresent) => Ok(None),
        Err(_) => Err("stock-lighttpd configuration selector is not valid Unicode".into()),
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    if let Err(error) = LocalSet::new().run_until(run()).await {
        eprintln!("lighttpd_stock_sidecar: {error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let settings = Settings::from_env()?;
    let engine = Rc::new(Backend::load(settings.selection)?);
    let listener = TcpListener::bind(settings.listen).await?;
    let local_address = listener.local_addr()?;
    if local_address == settings.upstream {
        return Err("the sidecar and upstream cannot use the same address".into());
    }
    eprintln!("lighttpd_stock_sidecar listening on {local_address}");
    let mut connections = JoinSet::new();
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let interrupt = tokio::signal::ctrl_c();
    tokio::pin!(interrupt);
    loop {
        tokio::select! {
            _ = terminate.recv() => break,
            result = &mut interrupt => {
                result?;
                break;
            }
            _ = connections.join_next(), if !connections.is_empty() => {}
            connection = listener.accept(), if connections.len() < ACTIVE_LIMIT => {
                let (stream, peer) = connection?;
                let engine = Rc::clone(&engine);
                let upstream = settings.upstream;
                connections.spawn_local(serve(stream, engine, peer, local_address, upstream));
            }
        }
    }
    connections.shutdown().await;
    Ok(())
}

async fn serve(
    stream: TcpStream,
    engine: Rc<Backend>,
    peer: SocketAddr,
    local: SocketAddr,
    upstream: SocketAddr,
) {
    let service = service_fn(|request| async {
        let deadline = Instant::now() + EXCHANGE_TIMEOUT;
        let response = match timeout(
            EXCHANGE_TIMEOUT,
            inspect(request, &engine, peer, local, upstream, deadline),
        )
        .await
        {
            Ok(Ok(response)) => response,
            Ok(Err(status)) => status_response(status),
            Err(_) => status_response(StatusCode::GATEWAY_TIMEOUT),
        };
        Ok::<_, Infallible>(response)
    });
    let connection = hyper::server::conn::http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(EXCHANGE_TIMEOUT)
        .max_headers(HEADER_LIMIT)
        .max_buf_size(HEADER_BUFFER)
        .keep_alive(false)
        .serve_connection(TokioIo::new(stream), service);
    let _ = timeout(EXCHANGE_TIMEOUT * 2, connection).await;
}

async fn inspect(
    request: Request<Incoming>,
    engine: &Backend,
    peer: SocketAddr,
    local: SocketAddr,
    upstream: SocketAddr,
    deadline: Instant,
) -> Result<HttpResponse, StatusCode> {
    let (mut parts, incoming_body) = request.into_parts();
    if parts.method == Method::CONNECT
        || parts.uri.scheme().is_some()
        || parts.uri.authority().is_some()
        || !parts.uri.path().starts_with('/')
        || parts.headers.contains_key(header::UPGRADE)
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let hostname = request_host(&parts.headers)?;
    let request_headers = native_headers(&parts.headers);
    let request_protocol = protocol(parts.version).ok_or(StatusCode::HTTP_VERSION_NOT_SUPPORTED)?;
    let client_ip = peer.ip().to_string();
    let server_ip = local.ip().to_string();
    let view = RuleRequest {
        method: Some(parts.method.as_str()),
        uri: parts
            .uri
            .path_and_query()
            .map(|value| value.as_str().as_bytes()),
        http_version: Some(request_protocol.as_bytes()),
        hostname: Some(hostname.as_bytes()),
        client: Endpoint {
            address: Some(&client_ip),
            port: peer.port().into(),
        },
        server: Endpoint {
            address: Some(&server_ip),
            port: local.port().into(),
        },
        headers: &request_headers,
        body: Default::default(),
    };
    let mut decision = OwnedDecision::new();
    let mut tx = engine
        .begin(&view, &mut decision, deadline)
        .map_err(|error| runtime::failure_status(&error))?;
    if let Some(response) = intervention(&mut tx, &decision) {
        return Ok(response);
    }
    let body = match read_body(incoming_body).await {
        Ok(body) => body,
        Err(error) => {
            tx.fail(error.cause());
            let _ = tx.transaction().finish_host_rejected_request_body();
            return Err(error.request_status());
        }
    };
    tx.transaction()
        .append_request_body_chunk(&body)
        .map_err(|error| runtime::failure_status(&error))?;
    tx.transaction()
        .finish_request_body(&mut decision)
        .map_err(|error| runtime::failure_status(&error))?;
    if let Some(response) = intervention(&mut tx, &decision) {
        return Ok(response);
    }

    let head_request = parts.method == Method::HEAD;
    let method = parts.method.clone();
    parts.version = Version::HTTP_11;
    clear_connection_headers(&mut parts.headers, false).map_err(|()| {
        tx.fail(ErrorClass::Protocol);
        StatusCode::BAD_REQUEST
    })?;
    parts.headers.remove(header::EXPECT);
    let outgoing = Request::from_parts(parts, Full::new(body));
    let stream = TcpStream::connect(upstream)
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    let (mut client, connection) = http1::Builder::new()
        .max_headers(HEADER_LIMIT)
        .max_buf_size(HEADER_BUFFER)
        .handshake(TokioIo::new(stream))
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    let _connection = UpstreamConnection(tokio::task::spawn_local(connection));
    let incoming = client
        .send_request(outgoing)
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    let (mut parts, incoming_body) = incoming.into_parts();
    let disposition = response_disposition(
        method.as_str(),
        parts.status.as_u16(),
        parts.headers.contains_key(header::UPGRADE),
    );
    let Some(ResponseDisposition::Final { body_allowed }) = disposition else {
        tx.fail(ErrorClass::Protocol);
        return Err(StatusCode::BAD_GATEWAY);
    };
    let headers = native_headers(&parts.headers);
    let view = RuleResponse {
        status: parts.status.as_u16().into(),
        http_version: protocol(parts.version).map(str::as_bytes),
        headers: &headers,
        body: Default::default(),
    };
    tx.transaction()
        .process_response_headers(&view, &mut decision)
        .map_err(|error| runtime::failure_status(&error))?;
    if let Some(response) = intervention(&mut tx, &decision) {
        return Ok(response);
    }
    let body = if body_allowed {
        match read_body(incoming_body).await {
            Ok(body) => body,
            Err(error) => {
                tx.fail(error.cause());
                return Err(StatusCode::BAD_GATEWAY);
            }
        }
    } else {
        Bytes::new()
    };
    tx.transaction()
        .append_response_body_chunk(&body)
        .map_err(|error| runtime::failure_status(&error))?;
    tx.transaction()
        .finish_response_body(&mut decision)
        .map_err(|error| runtime::failure_status(&error))?;
    if let Some(response) = intervention(&mut tx, &decision) {
        return Ok(response);
    }
    let preserve_length = (head_request && parts.status != StatusCode::NO_CONTENT)
        || parts.status == StatusCode::NOT_MODIFIED;
    clear_connection_headers(&mut parts.headers, preserve_length).map_err(|()| {
        tx.fail(ErrorClass::Protocol);
        StatusCode::BAD_GATEWAY
    })?;
    tx.finish()
        .map_err(|error| runtime::failure_status(&error))?;
    Ok(Response::from_parts(parts, Full::new(body)))
}

struct UpstreamConnection(JoinHandle<Result<(), hyper::Error>>);

impl Drop for UpstreamConnection {
    fn drop(&mut self) {
        self.0.abort();
    }
}

fn intervention(tx: &mut Session<'_>, decision: &OwnedDecision) -> Option<HttpResponse> {
    let view = decision.view();
    if !decision::is_disruptive(Some(&view)) {
        return None;
    }
    // Preserve an enforceable native intervention even if logging fails.
    // Core consumes the transaction and attempts native/contract cleanup once.
    if let Err(error) = tx.finish() {
        let _ = runtime::failure_status(&error);
    }
    if view.kind == DecisionKind::Redirect {
        let target = view.redirect_url.and_then(|uri| {
            if uri.is_empty()
                || uri.len() > 2048
                || uri.chars().any(|c| c.is_control() || c.is_whitespace())
            {
                return None;
            }
            HeaderValue::from_str(uri).ok()
        });
        if let (Some(target), Ok(status)) = (target, StatusCode::from_u16(view.http_status as u16))
        {
            if status.is_redirection() {
                let mut response = Response::new(Full::new(Bytes::new()));
                *response.status_mut() = status;
                response.headers_mut().insert(header::LOCATION, target);
                return Some(response);
            }
        }
        return Some(status_response(StatusCode::FORBIDDEN));
    }
    let status = StatusCode::from_u16(block_statuses::normalize(view.http_status) as u16)
        .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    Some(status_response(status))
}

fn request_host(headers: &HeaderMap) -> Result<&str, StatusCode> {
    let values = headers.get_all(header::HOST);
    let mut values = values.iter();
    let host = values
        .next()
        .and_then(|header| header.to_str().ok())
        .ok_or(StatusCode::BAD_REQUEST)?;
    if values.next().is_some()
        || host.contains('@')
        || host.parse::<hyper::http::uri::Authority>().is_err()
    {
        Err(StatusCode::BAD_REQUEST)
    } else {
        Ok(host)
    }
}

fn native_headers(headers: &HeaderMap) -> Vec<Header<'_>> {
    headers
        .iter()
        .map(|(name, value)| Header {
            name: name.as_str().as_bytes(),
            value: Some(value.as_bytes()),
        })
        .collect()
}

fn protocol(version: Version) -> Option<&'static str> {
    match version {
        Version::HTTP_10 => Some("HTTP/1.0"),
        Version::HTTP_11 => Some("HTTP/1.1"),
        _ => None,
    }
}

fn clear_connection_headers(headers: &mut HeaderMap, preserve_length: bool) -> Result<(), ()> {
    let nominated = headers
        .get_all(header::CONNECTION)
        .iter()
        .flat_map(|value| value.as_bytes().split(|byte| *byte == b','))
        .map(|name| {
            let name = std::str::from_utf8(name).map_err(|_| ())?;
            HeaderName::from_bytes(name.trim().as_bytes()).map_err(|_| ())
        })
        .collect::<Result<Vec<_>, _>>()?;
    for name in nominated {
        if name == header::HOST {
            return Err(());
        }
        headers.remove(name);
    }
    for name in [
        "connection",
        "keep-alive",
        "proxy-authenticate",
        "proxy-authorization",
        "proxy-connection",
        "te",
        "trailer",
        "transfer-encoding",
        "upgrade",
    ] {
        headers.remove(name);
    }
    if !preserve_length {
        headers.remove(header::CONTENT_LENGTH);
    }
    Ok(())
}

enum BodyError {
    Framing,
    Limit,
}

impl BodyError {
    fn cause(&self) -> ErrorClass {
        match self {
            Self::Framing => ErrorClass::Protocol,
            Self::Limit => ErrorClass::BodyLimit,
        }
    }

    fn request_status(self) -> StatusCode {
        match self {
            Self::Framing => StatusCode::BAD_REQUEST,
            Self::Limit => StatusCode::PAYLOAD_TOO_LARGE,
        }
    }
}

async fn read_body(mut body: Incoming) -> Result<Bytes, BodyError> {
    let mut bytes = Vec::new();
    while let Some(frame) = body.frame().await {
        let frame = frame.map_err(|_| BodyError::Framing)?;
        let data = frame.into_data().map_err(|_| BodyError::Framing)?;
        if data.len() > BODY_LIMIT - bytes.len() {
            return Err(BodyError::Limit);
        }
        bytes.extend_from_slice(&data);
    }
    Ok(Bytes::from(bytes))
}

fn status_response(status: StatusCode) -> HttpResponse {
    let mut response = Response::new(Full::new(Bytes::from_static(
        status.canonical_reason().unwrap_or("Error").as_bytes(),
    )));
    *response.status_mut() = status;
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain"));
    response
}
