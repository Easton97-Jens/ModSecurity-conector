// SPDX-License-Identifier: Apache-2.0
//! Envoy Authorization.Check and one-use response correlation.

use std::{
    collections::HashMap,
    fmt::Write as _,
    fs::File,
    io::Read,
    net::IpAddr,
    sync::{Arc, Mutex},
    time::Duration,
};

use envoy_types::pb::{
    envoy::{
        config::core::v3::{address, socket_address, HeaderMap, HeaderValue, SocketAddress},
        service::{
            auth::v3::{
                attribute_context::Peer, authorization_server::Authorization, check_response,
                CheckRequest, CheckResponse, DeniedHttpResponse, OkHttpResponse,
            },
            ext_proc::v3::{
                processing_request, processing_response, HttpBody, HttpHeaders, ImmediateResponse,
                ProcessingRequest,
            },
        },
    },
    google::{
        protobuf::{value::Kind, Struct, Value},
        rpc::Status as RpcStatus,
    },
};
use tokio::{
    sync::Semaphore,
    time::{self, Instant},
};
use tonic::{Code, Request, Response, Status};

use crate::{
    header_value_bytes,
    native::{Engine, Session},
    server::{StreamLimits, MAX_ACTIVE_STREAMS},
    Reply,
};

/// Default namespace emitted by Envoy's HTTP ext_authz filter.
pub const METADATA_NAMESPACE: &str = "envoy.filters.http.ext_authz";

const LEASE_FIELD: &str = "lease";
const VERSION_FIELD: &str = "version";
const TERMINAL_FIELD: &str = "terminal";
const LEASE_BYTES: usize = 32;
const MAX_BODY_BYTES: usize = 1024 * 1024;
const RESERVED_HEADER: &str = "x-msconnector-composite-lease";
const TRANSPORT_NAMESPACE: &str = "envoy.filters.http.ext_proc";

type Leases = Mutex<HashMap<String, Pending>>;

struct Pending {
    session: Session,
    claim_deadline: Instant,
    stream_deadline: Instant,
}

/// Starts native request inspection and transfers an authorized transaction
/// to the response processor through Envoy's untyped dynamic metadata.
#[derive(Clone)]
pub struct CompositeAuthorization {
    engine: Engine,
    admission: Arc<Semaphore>,
    leases: Arc<Leases>,
    capacity: usize,
    claim_timeout: Duration,
    max_lifetime: Duration,
}

impl CompositeAuthorization {
    /// Constructs the service on its Tokio runtime and starts lease expiry.
    #[must_use]
    pub fn new(engine: Engine, limits: StreamLimits) -> Self {
        let capacity = limits.max_active_streams.min(MAX_ACTIVE_STREAMS).get();
        let leases = Arc::new(Leases::default());
        let expiry_leases = Arc::downgrade(&leases);
        tokio::spawn(async move {
            loop {
                time::sleep(Duration::from_secs(1)).await;
                let Some(leases) = expiry_leases.upgrade() else {
                    return;
                };
                let Ok(mut pending) = leases.lock() else {
                    return;
                };
                let now = Instant::now();
                pending.retain(|_, entry| entry.claim_deadline > now);
            }
        });
        Self {
            engine,
            admission: Arc::new(Semaphore::new(capacity)),
            leases,
            capacity,
            claim_timeout: Duration::from_millis(u64::from(limits.idle_timeout_ms.get())),
            max_lifetime: Duration::from_millis(u64::from(limits.max_lifetime_ms.get())),
        }
    }

    pub(crate) fn claim(&self, message: &ProcessingRequest) -> Result<(Session, Instant), Status> {
        let lease = message
            .metadata_context
            .as_ref()
            .filter(|context| {
                !context
                    .typed_filter_metadata
                    .contains_key(METADATA_NAMESPACE)
            })
            .and_then(|context| context.filter_metadata.get(METADATA_NAMESPACE))
            .filter(|metadata| {
                checked_version(metadata) && !metadata.fields.contains_key(TERMINAL_FIELD)
            })
            .and_then(|metadata| metadata.fields.get(LEASE_FIELD))
            .and_then(|value| match &value.kind {
                Some(Kind::StringValue(value))
                    if value.len() == LEASE_BYTES * 2
                        && value
                            .bytes()
                            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) =>
                {
                    Some(value.as_str())
                }
                _ => None,
            })
            .ok_or_else(invalid_lease)?;
        let mut pending = self.lock()?;
        let entry = pending.remove(lease).ok_or_else(invalid_lease)?;
        if entry.claim_deadline <= Instant::now() {
            return Err(invalid_lease());
        }
        Ok((entry.session, entry.stream_deadline))
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, HashMap<String, Pending>>, Status> {
        self.leases
            .lock()
            .map_err(|_| Status::unavailable("Envoy response association state unavailable"))
    }

    fn register(&self, session: Session, stream_deadline: Instant) -> Result<String, Status> {
        let lease = new_lease()?;
        let now = Instant::now();
        if stream_deadline <= now {
            return Err(Status::deadline_exceeded(
                "Envoy authorization deadline expired",
            ));
        }
        let mut pending = self.lock()?;
        pending.retain(|_, entry| entry.claim_deadline > now);
        if pending.len() >= self.capacity {
            return Err(Status::resource_exhausted(
                "Envoy response association limit reached",
            ));
        }
        match pending.entry(lease.clone()) {
            std::collections::hash_map::Entry::Vacant(slot) => {
                slot.insert(Pending {
                    session,
                    claim_deadline: (now + self.claim_timeout).min(stream_deadline),
                    stream_deadline,
                });
            }
            std::collections::hash_map::Entry::Occupied(_) => {
                return Err(Status::unavailable(
                    "cannot create Envoy response association",
                ));
            }
        }
        Ok(lease)
    }
}

fn invalid_lease() -> Status {
    Status::failed_precondition("missing, expired or unknown Envoy response association")
}

fn checked_version(metadata: &Struct) -> bool {
    metadata
        .fields
        .get(VERSION_FIELD)
        .and_then(|value| value.kind.as_ref())
        == Some(&Kind::NumberValue(1.0))
}

/// Authenticated by the local Envoy filter chain, never by HTTP headers.
pub(crate) fn local_reply(message: &ProcessingRequest) -> bool {
    let Some(processing_request::Request::ResponseHeaders(headers)) = message.request.as_ref()
    else {
        return false;
    };
    let Some(map) = headers.headers.as_ref() else {
        return false;
    };
    let mut status = None;
    let mut location = false;
    for header in &map.headers {
        let value = header_value_bytes(header);
        match header.key.as_str() {
            ":status" => {
                if status.is_some()
                    || (!header.raw_value.is_empty() && !header.value.is_empty())
                    || value.len() != 3
                {
                    return false;
                }
                status = std::str::from_utf8(value)
                    .ok()
                    .and_then(|value| value.parse::<u16>().ok());
                if status.is_none() {
                    return false;
                }
            }
            key if key.eq_ignore_ascii_case("location") => {
                if location
                    || value.is_empty()
                    || value.len() > 2048
                    || value
                        .iter()
                        .any(|byte| byte.is_ascii_control() || byte.is_ascii_whitespace())
                {
                    return false;
                }
                location = true;
            }
            _ => {}
        }
    }
    let Some(status) = status else {
        return false;
    };
    if let Some(context) = message.metadata_context.as_ref() {
        if context
            .typed_filter_metadata
            .contains_key(METADATA_NAMESPACE)
        {
            return false;
        }
        if let Some(metadata) = context.filter_metadata.get(METADATA_NAMESPACE) {
            return checked_version(metadata)
                && !metadata.fields.contains_key(LEASE_FIELD)
                && matches!(
                    metadata.fields.get(TERMINAL_FIELD).and_then(|value| value.kind.as_ref()),
                    Some(Kind::StringValue(value)) if value == "request_block"
                )
                && match status {
                    300..=399 => location,
                    400..=599 => !location,
                    _ => false,
                };
        }
    }
    // The pinned filter supplies these internal StreamInfo attributes when
    // its pre-authorization buffer rejects the request. An upstream 413
    // and a request header named like an attribute do not meet this contract.
    let Some(attributes) = message.attributes.get(TRANSPORT_NAMESPACE) else {
        return false;
    };
    status == 413
        && !location
        && attributes
            .fields
            .get("response.code")
            .and_then(|value| value.kind.as_ref())
            == Some(&Kind::NumberValue(413.0))
        && matches!(
            attributes.fields.get("response.code_details").and_then(|value| value.kind.as_ref()),
            Some(Kind::StringValue(detail)) if detail == "request_payload_too_large"
        )
}

fn new_lease() -> Result<String, Status> {
    let mut random = [0; LEASE_BYTES];
    File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut random))
        .map_err(|_| Status::unavailable("cannot generate Envoy response association"))?;
    let mut lease = String::with_capacity(2 * LEASE_BYTES);
    for byte in random {
        write!(lease, "{byte:02x}").expect("writing to a String does not fail");
    }
    Ok(lease)
}

#[tonic::async_trait]
impl Authorization for CompositeAuthorization {
    async fn check(
        &self,
        request: Request<CheckRequest>,
    ) -> Result<Response<CheckResponse>, Status> {
        let (headers, body) = prepare(request.into_inner())?;
        // Drop expired pending sessions promptly, even if the periodic expiry
        // task has yet to run. The native worker releases their permits when
        // it completes cleanup.
        self.lock()?
            .retain(|_, entry| entry.claim_deadline > Instant::now());
        let permit = Arc::clone(&self.admission)
            .try_acquire_owned()
            .map_err(|_| Status::resource_exhausted("Envoy authorization stream limit reached"))?;
        let deadline = Instant::now() + self.max_lifetime;
        let session = self.engine.admit(permit, deadline)?;
        let head_reply = inspect(&session, headers).await?;
        if let processing_response::Response::ImmediateResponse(deny) = head_reply {
            return denied(deny).map(Response::new);
        }
        if !matches!(head_reply, processing_response::Response::RequestHeaders(_)) {
            return Err(Status::internal("unexpected Envoy request header decision"));
        }
        if let Some(body) = body {
            match inspect(&session, body).await? {
                processing_response::Response::ImmediateResponse(deny) => {
                    return denied(deny).map(Response::new);
                }
                processing_response::Response::RequestBody(_) => {}
                _ => return Err(Status::internal("unexpected Envoy request body decision")),
            }
        }
        let lease = self.register(session, deadline)?;
        Ok(Response::new(authorized(lease)))
    }
}

async fn inspect(
    session: &Session,
    message: ProcessingRequest,
) -> Result<processing_response::Response, Status> {
    let reply = session
        .inspect(Some(message))
        .await?
        .ok_or_else(|| Status::internal("Envoy authorization transaction has no decision"))?;
    match reply.reply {
        Reply::Send(response) => response
            .response
            .ok_or_else(|| Status::internal("Envoy authorization transaction has no response")),
        _ => Err(Status::internal(
            "unexpected silent Envoy authorization transaction",
        )),
    }
}

fn denied(deny: ImmediateResponse) -> Result<CheckResponse, Status> {
    let mut denied = DeniedHttpResponse::default();
    denied.status = deny.status;
    denied.body = String::from_utf8(deny.body)
        .map_err(|_| Status::internal("invalid Envoy terminal response body"))?;
    if let Some(headers) = deny.headers {
        denied.headers = headers.set_headers;
        for option in &mut denied.headers {
            if let Some(header) = &mut option.header {
                // ext_authz uses the string form when read_raw_header_value
                // is off, unlike the default ext_proc serializer.
                header.value = std::str::from_utf8(header_value_bytes(header))
                    .map_err(|_| Status::internal("invalid Envoy terminal response header"))?
                    .to_owned();
                header.raw_value.clear();
            }
        }
    }
    let mut status = RpcStatus::default();
    status.code = Code::PermissionDenied as i32;
    let mut response = CheckResponse::default();
    response.status = Some(status);
    response.http_response = Some(check_response::HttpResponse::DeniedResponse(denied));
    let mut metadata = Struct::default();
    metadata
        .fields
        .insert(VERSION_FIELD.to_owned(), field(Kind::NumberValue(1.0)));
    metadata.fields.insert(
        TERMINAL_FIELD.to_owned(),
        field(Kind::StringValue("request_block".to_owned())),
    );
    response.dynamic_metadata = Some(metadata);
    Ok(response)
}

fn authorized(lease: String) -> CheckResponse {
    let mut metadata = Struct::default();
    metadata
        .fields
        .insert(LEASE_FIELD.to_owned(), field(Kind::StringValue(lease)));
    metadata
        .fields
        .insert(VERSION_FIELD.to_owned(), field(Kind::NumberValue(1.0)));
    let mut ok = OkHttpResponse::default();
    ok.headers_to_remove.push(RESERVED_HEADER.to_owned());
    let mut response = CheckResponse::default();
    response.status = Some(RpcStatus::default());
    response.http_response = Some(check_response::HttpResponse::OkResponse(ok));
    response.dynamic_metadata = Some(metadata);
    response
}

fn prepare(
    request: CheckRequest,
) -> Result<(ProcessingRequest, Option<ProcessingRequest>), Status> {
    let attributes = request
        .attributes
        .ok_or_else(|| Status::invalid_argument("missing Envoy authorization attributes"))?;
    let source = socket_address(attributes.source)?;
    let destination = socket_address(attributes.destination)?;
    let http = attributes
        .request
        .and_then(|request| request.http)
        .ok_or_else(|| Status::invalid_argument("missing Envoy authorization HTTP request"))?;
    if http.raw_body.len() > MAX_BODY_BYTES {
        return Err(Status::resource_exhausted(
            "Envoy authorization body exceeds service capacity",
        ));
    }
    if !http.body.is_empty() || (http.header_map.is_some() && !http.headers.is_empty()) {
        return Err(Status::invalid_argument(
            "ambiguous Envoy authorization representation",
        ));
    }

    let mut map = HeaderMap::default();
    let raw = http.header_map.map(|map| map.headers).unwrap_or_else(|| {
        http.headers
            .into_iter()
            .map(|(key, value)| make_header(&key, value.into_bytes()))
            .collect()
    });
    let mut content_length = None;
    for header in raw {
        let name = header.key.as_str();
        let value = header_value_bytes(&header);
        if name.starts_with(':') {
            let expected = match name {
                ":method" => http.method.as_str(),
                ":path" => http.path.as_str(),
                ":authority" => http.host.as_str(),
                ":scheme" => http.scheme.as_str(),
                _ => {
                    return Err(Status::invalid_argument(
                        "unsupported Envoy authorization pseudo-header",
                    ))
                }
            };
            if expected.as_bytes() != value {
                return Err(Status::invalid_argument(
                    "contradictory Envoy authorization pseudo-header",
                ));
            }
            continue;
        }
        if name.eq_ignore_ascii_case(RESERVED_HEADER) {
            continue;
        }
        if name.eq_ignore_ascii_case("x-envoy-auth-partial-body") {
            if value != b"false" {
                return Err(Status::invalid_argument(
                    "incomplete Envoy authorization body",
                ));
            }
            continue;
        }
        if name.eq_ignore_ascii_case("content-length") {
            if content_length.is_some() || value.is_empty() || !value.iter().all(u8::is_ascii_digit)
            {
                return Err(Status::invalid_argument(
                    "invalid Envoy authorization content length",
                ));
            }
            content_length = Some(
                std::str::from_utf8(value)
                    .ok()
                    .and_then(|length| length.parse::<usize>().ok())
                    .ok_or_else(|| {
                        Status::invalid_argument("invalid Envoy authorization content length")
                    })?,
            );
        }
        map.headers.push(header);
    }
    if content_length.is_some_and(|length| length != http.raw_body.len()) {
        return Err(Status::invalid_argument(
            "incomplete Envoy authorization body",
        ));
    }
    for (field, value) in [
        (":method", http.method),
        (":path", http.path),
        (":authority", http.host),
    ] {
        map.headers.push(make_header(field, value.into_bytes()));
    }
    if !http.scheme.is_empty() {
        map.headers
            .push(make_header(":scheme", http.scheme.into_bytes()));
    }
    if !http.id.is_empty()
        && !map
            .headers
            .iter()
            .any(|header| header.key.eq_ignore_ascii_case("x-request-id"))
    {
        map.headers
            .push(make_header("x-request-id", http.id.into_bytes()));
    }

    let source_port = port(&source)?;
    let destination_port = port(&destination)?;
    let mut transport = Struct::default();
    for (key, value) in [
        ("request.protocol", Kind::StringValue(http.protocol)),
        ("source.address", Kind::StringValue(source.address)),
        (
            "destination.address",
            Kind::StringValue(destination.address),
        ),
        ("source.port", Kind::NumberValue(f64::from(source_port))),
        (
            "destination.port",
            Kind::NumberValue(f64::from(destination_port)),
        ),
    ] {
        transport.fields.insert(key.to_owned(), field(value));
    }
    let mut headers = HttpHeaders::default();
    headers.headers = Some(map);
    headers.end_of_stream = http.raw_body.is_empty();
    let mut opening = ProcessingRequest::default();
    opening.request = Some(processing_request::Request::RequestHeaders(headers));
    opening
        .attributes
        .insert(TRANSPORT_NAMESPACE.to_owned(), transport);
    let body = (!http.raw_body.is_empty()).then(|| {
        let mut body = HttpBody::default();
        body.body = http.raw_body;
        body.end_of_stream = true;
        let mut event = ProcessingRequest::default();
        event.request = Some(processing_request::Request::RequestBody(body));
        event
    });
    Ok((opening, body))
}

fn field(kind: Kind) -> Value {
    let mut value = Value::default();
    value.kind = Some(kind);
    value
}

fn make_header(name: &str, value: Vec<u8>) -> HeaderValue {
    let mut header = HeaderValue::default();
    header.key = name.to_owned();
    header.raw_value = value;
    header
}

fn socket_address(peer: Option<Peer>) -> Result<SocketAddress, Status> {
    let Some(address::Address::SocketAddress(address)) = peer
        .and_then(|peer| peer.address)
        .and_then(|address| address.address)
    else {
        return Err(Status::invalid_argument(
            "missing Envoy authorization socket endpoint",
        ));
    };
    if address.address.parse::<IpAddr>().is_err() {
        return Err(Status::invalid_argument(
            "invalid Envoy authorization socket endpoint",
        ));
    }
    Ok(address)
}

fn port(address: &SocketAddress) -> Result<u16, Status> {
    match address.port_specifier {
        Some(socket_address::PortSpecifier::PortValue(port)) => u16::try_from(port).ok(),
        _ => None,
    }
    .ok_or_else(|| Status::invalid_argument("invalid Envoy authorization socket port"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use envoy_types::pb::envoy::config::core::v3::Metadata;

    fn response(status: &[u8]) -> ProcessingRequest {
        let mut map = HeaderMap::default();
        map.headers.push(make_header(":status", status.to_vec()));
        let mut headers = HttpHeaders::default();
        headers.headers = Some(map);
        let mut message = ProcessingRequest::default();
        message.request = Some(processing_request::Request::ResponseHeaders(headers));
        message
    }

    #[test]
    fn accepts_only_the_marked_authorization_denial_without_a_lease() {
        let mut message = response(b"403");
        assert!(!local_reply(&message));
        let mut metadata = Struct::default();
        metadata
            .fields
            .insert(VERSION_FIELD.into(), field(Kind::NumberValue(1.0)));
        metadata.fields.insert(
            TERMINAL_FIELD.into(),
            field(Kind::StringValue("request_block".into())),
        );
        let mut context = Metadata::default();
        context
            .filter_metadata
            .insert(METADATA_NAMESPACE.into(), metadata.clone());
        message.metadata_context = Some(context.clone());
        assert!(local_reply(&message));
        metadata.fields.insert(
            LEASE_FIELD.into(),
            field(Kind::StringValue("opaque".into())),
        );
        context
            .filter_metadata
            .insert(METADATA_NAMESPACE.into(), metadata);
        message.metadata_context = Some(context);
        assert!(!local_reply(&message));
    }

    #[test]
    fn upstream_status_cannot_impersonate_a_host_body_limit() {
        let mut message = response(b"413");
        assert!(!local_reply(&message));
        let mut attributes = Struct::default();
        attributes
            .fields
            .insert("response.code".into(), field(Kind::NumberValue(413.0)));
        attributes.fields.insert(
            "response.code_details".into(),
            field(Kind::StringValue("request_payload_too_large".into())),
        );
        message
            .attributes
            .insert(TRANSPORT_NAMESPACE.into(), attributes);
        assert!(local_reply(&message));
    }
}
