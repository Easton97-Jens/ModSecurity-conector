// SPDX-License-Identifier: Apache-2.0
//! Minimal Envoy `ext_authz` gRPC service in Rust for the ModSecurity connector
//! proof of concept.
//!
//! The service implements `envoy.service.auth.v3.Authorization.Check` and uses
//! the libModSecurity engine (through `modsecurity-rs` and `modsecurity-core`)
//! for every request. A disruptive intervention results in `Deny`; otherwise
//! the request is `Allow`ed. This demonstrates a basic Allow/Deny flow without
//! any C, C++ or Go adapter code in this crate.

use std::net::SocketAddr;

use envoy_types::pb::envoy::r#type::v3::HttpStatus;
use envoy_types::pb::envoy::service::auth::v3::authorization_server::{
    Authorization, AuthorizationServer,
};
use envoy_types::pb::envoy::service::auth::v3::{
    CheckRequest, CheckResponse, DeniedHttpResponse, OkHttpResponse,
};
use envoy_types::pb::google::protobuf::value::Kind;
use envoy_types::pb::google::protobuf::{Struct, Value};
use envoy_types::pb::google::rpc::Status as RpcStatus;
use tonic::{Code, Request, Response, Status};

mod engine;
use engine::{init, Decision};

/// Address the ext_authz service listens on.
const LISTEN_ADDR: &str = "0.0.0.0:50051";
/// ModSecurity rule set used by the proof of concept.
const RULES_FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/rules/poc.conf");

/// Connector identity reported to libModSecurity.
const CONNECTOR: &str = "envoy-ext-authz";

#[derive(Clone)]
struct AuthzService;

#[tonic::async_trait]
impl Authorization for AuthzService {
    async fn check(
        &self,
        request: Request<CheckRequest>,
    ) -> Result<Response<CheckResponse>, Status> {
        let req = request.into_inner();
        let Some(attributes) = req.attributes else {
            return Err(Status::invalid_argument("missing attributes"));
        };
        let Some(http) = attributes.request.and_then(|r| r.http) else {
            return Err(Status::invalid_argument("missing http request"));
        };

        let uri = http.path;
        let method = http.method;
        let headers: Vec<(&str, &str)> = http
            .headers
            .iter()
            .filter(|(key, value)| !key.is_empty() && !value.is_empty())
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();

        let decision = match engine::inspect(&uri, &method, &headers) {
            Ok(decision) => decision,
            Err(cause) => {
                eprintln!("modsecurity inspection failed: {cause}");
                return Err(Status::internal("modsecurity inspection failed"));
            }
        };

        match decision {
            Decision::Allow => {
                eprintln!("ext_authz: ALLOW {} {}", method, uri);
                let mut response = CheckResponse::default();
                response.status = Some(RpcStatus::default());
                response.http_response = Some(
                    envoy_types::pb::envoy::service::auth::v3::check_response::HttpResponse::OkResponse(
                        OkHttpResponse::default(),
                    ),
                );
                Ok(Response::new(response))
            }
            Decision::Deny { status } => {
                eprintln!("ext_authz: DENY {} {} status={status}", method, uri);
                let mut denied = DeniedHttpResponse::default();
                let mut http_status = HttpStatus::default();
                http_status.code = status as i32;
                denied.status = Some(http_status);
                denied.body = "denied by modsecurity ext_authz\n".into();
                let mut status = RpcStatus::default();
                status.code = Code::PermissionDenied as i32;
                let mut response = CheckResponse::default();
                response.status = Some(status);
                response.http_response = Some(
                    envoy_types::pb::envoy::service::auth::v3::check_response::HttpResponse::DeniedResponse(
                        denied,
                    ),
                );
                let mut metadata = Struct::default();
                metadata.fields.insert(
                    "connector".to_string(),
                    field(Kind::StringValue(CONNECTOR.to_string())),
                );
                response.dynamic_metadata = Some(metadata);
                Ok(Response::new(response))
            }
        }
    }
}

fn field(kind: Kind) -> Value {
    let mut value = Value::default();
    value.kind = Some(kind);
    value
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    init(RULES_FILE).map_err(|cause| format!("engine init failed: {cause}"))?;
    eprintln!("{} engine initialized with rules {}", CONNECTOR, RULES_FILE);

    let addr: SocketAddr = LISTEN_ADDR.parse()?;
    let service = AuthzService;
    eprintln!("ext_authz listening on {addr}");

    tonic::transport::Server::builder()
        .add_service(AuthorizationServer::new(service))
        .serve(addr)
        .await?;

    Ok(())
}
