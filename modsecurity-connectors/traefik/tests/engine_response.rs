// SPDX-License-Identifier: Apache-2.0
//! Actual MSE1 client/service lifecycle tests; reported outcomes are wire coordination.
#![cfg(feature = "native-engine")]
#![forbid(unsafe_code)]

#[path = "engine_response/fixture.rs"]
mod fixture;
use fixture::Service;
use modsecurity_connector_traefik::{
    engine_request::{
        ClientError, Header, RemoteError, RequestClient, RequestDecision, RequestHead,
    },
    engine_response::{HostOutcome, ResponseClient, ResponseHead},
    engine_wire::{read_frame, write_frame},
};

fn request<'a>(headers: &'a [Header<'a>]) -> RequestHead<'a> {
    RequestHead {
        method: "POST",
        uri: "/response-client",
        http_version: "HTTP/1.1",
        hostname: "example.test",
        client_address: "127.0.0.1",
        client_port: 12345,
        server_address: "127.0.0.1",
        server_port: 80,
        host_request_id: "mse1-response-request",
        headers,
    }
}

#[test]
fn disabled_runtime_request_eos_retains_the_original_transaction() {
    let mut service = Service::start(
        "enabled=off\nrequest_body_mode=streaming\nresponse_body_mode=none",
        "SecRuleEngine On\n",
    );
    let mut client = RequestClient::new(service.connect());
    assert_eq!(client.begin(&request(&[])), Ok(RequestDecision::Allow));
    let id = client.transaction_id().unwrap().to_owned();
    assert_eq!(client.end_request(), Ok(RequestDecision::Allow));
    let handoff = client.handoff().unwrap();
    assert!(handoff.transaction_id() == id);
    let mut transport = handoff.into_transport();
    let response = b"\x00\xc8\x00\x08HTTP/1.1\x00\x00";
    for (command, payload) in [(4u8, response.as_slice()), (6, &[]), (8, &[]), (9, &[])] {
        write_frame(&mut transport, command, payload).unwrap();
        let reply = read_frame(&mut transport).unwrap().unwrap();
        assert_eq!(&reply.payload[..3], &[command, 0, 0]);
    }
    drop(transport);
    service.stopped();
}

const RULES: &str = concat!(
    "SecRuleEngine On\nSecRequestBodyAccess On\nSecResponseBodyAccess On\n",
    "SecResponseBodyMimeType text/plain\n",
    "SecAction \"id:9100,phase:1,pass,nolog,setvar:tx.response_client=1\"\n",
    "SecRule REQUEST_HEADERS:X-Response-Phase \"@streq 1\" \"id:9101,phase:1,deny,status:403\"\n",
    "SecRule ARGS:marker \"@streq phase2\" \"id:9102,phase:2,deny,status:403\"\n",
    "SecRule RESPONSE_HEADERS:X-Response-Phase \"@streq 3\" \"id:9103,phase:3,deny,status:403,chain\"\n",
    "SecRule TX:response_client \"@eq 1\" \"t:none\"\n",
    "SecRule RESPONSE_BODY \"@contains phase4\" \"id:9104,phase:4,deny,status:403,chain\"\n",
    "SecRule TX:response_client \"@eq 1\" \"t:none\"\n",
);
const STREAMING: &str =
    "enabled=on\nrequest_body_mode=streaming\nresponse_body_mode=streaming\nphase4_mode=safe";

fn response<'a>(headers: &'a [Header<'a>]) -> ResponseHead<'a> {
    ResponseHead {
        status: 200,
        http_version: "HTTP/1.1",
        headers,
    }
}

fn allowed_request(
    service: &Service,
    version: &str,
) -> (ResponseClient<std::os::unix::net::UnixStream>, String) {
    let headers = [Header {
        name: b"content-type",
        value: b"application/x-www-form-urlencoded",
    }];
    let mut head = request(&headers);
    head.http_version = version;
    let mut request = RequestClient::new(service.connect());
    assert_eq!(request.begin(&head), Ok(RequestDecision::Allow));
    let id = request.transaction_id().unwrap().to_owned();
    assert_eq!(
        request.append_chunk(b"marker=ordinary"),
        Ok(RequestDecision::Allow)
    );
    assert_eq!(request.end_request(), Ok(RequestDecision::Allow));
    (ResponseClient::new(request.handoff().unwrap()), id)
}

fn native_phase(phase: u8) {
    let mut service = Service::start(STREAMING, RULES);
    let headers = [
        Header {
            name: b"content-type",
            value: b"application/x-www-form-urlencoded",
        },
        Header {
            name: b"x-response-phase",
            value: if phase == 1 { b"1" } else { b"0" },
        },
    ];
    let mut request = RequestClient::new(service.connect());
    assert_eq!(
        request.begin(&request_head(&headers)),
        Ok(if phase == 1 {
            RequestDecision::Deny { status: 403 }
        } else {
            RequestDecision::Allow
        })
    );
    let id = request.transaction_id().unwrap().to_owned();
    if phase != 1 {
        assert_eq!(
            request.append_chunk(if phase == 2 {
                b"marker=phase2"
            } else {
                b"marker=ordinary"
            }),
            Ok(RequestDecision::Allow)
        );
        assert_eq!(
            request.end_request(),
            Ok(if phase == 2 {
                RequestDecision::Deny { status: 403 }
            } else {
                RequestDecision::Allow
            })
        );
    }
    let mut client = ResponseClient::new(request.handoff().unwrap());
    assert!(client.transaction_id() == id);
    if phase <= 2 && phase != 0 {
        assert!(client.intervention_pending());
        client
            .acknowledge_outcome(HostOutcome::Denied { status: 403 })
            .unwrap();
    } else {
        let headers = [
            Header {
                name: b"content-type",
                value: b"text/plain",
            },
            Header {
                name: b"x-response-phase",
                value: if phase == 3 { b"3" } else { b"0" },
            },
        ];
        assert_eq!(
            client.begin_response(&response(&headers)),
            Ok(if phase == 3 {
                RequestDecision::Deny { status: 403 }
            } else {
                RequestDecision::Allow
            })
        );
        if phase == 3 {
            client
                .acknowledge_outcome(HostOutcome::Denied { status: 403 })
                .unwrap();
        } else {
            assert_eq!(
                client.append_chunk(if phase == 4 {
                    b"phase4"
                } else {
                    b"ordinary response"
                }),
                Ok(RequestDecision::Allow)
            );
            assert_eq!(
                client.end_response(),
                Ok(if phase == 4 {
                    RequestDecision::Deny { status: 403 }
                } else {
                    RequestDecision::Allow
                })
            );
            if phase == 4 {
                client
                    .acknowledge_outcome(HostOutcome::Denied { status: 403 })
                    .unwrap();
            }
        }
    }
    client.finish().unwrap();
    service.finished(&id);
}

fn request_head<'a>(headers: &'a [Header<'a>]) -> RequestHead<'a> {
    request(headers)
}

#[test]
fn response_client_native_allow_keeps_one_transaction_through_normal_cleanup() {
    native_phase(0);
}
#[test]
fn response_client_native_p1_deny_reports_outcome_then_finishes() {
    native_phase(1);
}
#[test]
fn response_client_native_p2_deny_reports_the_eos_decision_then_finishes() {
    native_phase(2);
}
#[test]
fn response_client_native_p3_deny_consumes_the_p1_only_native_marker() {
    native_phase(3);
}
#[test]
fn response_client_native_p4_deny_consumes_the_p1_only_native_marker() {
    native_phase(4);
}

fn late(mode: &str, outcome: HostOutcome) {
    let mut service=Service::start(&format!("enabled=on\nrequest_body_mode=streaming\nresponse_body_mode=streaming\nphase4_mode={mode}"),RULES);
    let (mut client, id) = allowed_request(&service, "HTTP/1.1");
    let headers = [Header {
        name: b"content-type",
        value: b"text/plain",
    }];
    assert_eq!(
        client.begin_response(&response(&headers)),
        Ok(RequestDecision::Allow)
    );
    client.commit(true, false).unwrap();
    client.commit(true, true).unwrap();
    assert_eq!(client.append_chunk(b"phase4"), Ok(RequestDecision::Allow));
    assert_eq!(
        client.end_response(),
        Ok(RequestDecision::Deny { status: 403 })
    );
    client.acknowledge_outcome(outcome).unwrap();
    client.finish().unwrap();
    service.finished(&id);
}

#[test]
fn response_client_native_safe_late_rule_records_the_reported_continuation() {
    late(
        "safe",
        HostOutcome::LogOnly {
            visible_status: 200,
        },
    );
}
#[test]
fn response_client_native_strict_http1_records_the_reported_abort() {
    // Wire coordination only: this fixture is not a physical HTTP/1 writer.
    late(
        "strict",
        HostOutcome::Http1ConnectionAborted {
            visible_status: 200,
        },
    );
}

#[test]
fn response_client_native_strict_http2_keeps_unsupported_abort_unacknowledged() {
    let mut service = Service::start(
        "enabled=on\nrequest_body_mode=streaming\nresponse_body_mode=streaming\nphase4_mode=strict",
        RULES,
    );
    let (mut client, id) = allowed_request(&service, "HTTP/2");
    let headers = [Header {
        name: b"content-type",
        value: b"text/plain",
    }];
    client.begin_response(&response(&headers)).unwrap();
    client.commit(true, true).unwrap();
    client.append_chunk(b"phase4").unwrap();
    assert_eq!(
        client.end_response(),
        Ok(RequestDecision::Deny { status: 403 })
    );
    assert_eq!(
        client.acknowledge_outcome(HostOutcome::Http1ConnectionAborted {
            visible_status: 200
        }),
        Err(ClientError::InvalidInput)
    );
    assert!(client.intervention_pending());
    drop(client);
    service.stopped();
    service.check_cleanup(&id);
}

#[test]
fn response_client_native_no_body_modes_keep_both_explicit_eos_commands() {
    let mut service = Service::start(
        "enabled=on\nrequest_body_mode=none\nresponse_body_mode=none",
        RULES,
    );
    let mut request = RequestClient::new(service.connect());
    assert_eq!(
        request.begin(&request_head(&[])),
        Ok(RequestDecision::Allow)
    );
    let id = request.transaction_id().unwrap().to_owned();
    request.end_request().unwrap();
    let mut client = ResponseClient::new(request.handoff().unwrap());
    client.begin_response(&response(&[])).unwrap();
    assert_eq!(client.end_response(), Ok(RequestDecision::Allow));
    client.finish().unwrap();
    service.finished(&id);
}

#[test]
fn response_client_native_no_body_p2_handoff_keeps_deny_through_request_eos() {
    let rules = format!(
        "{RULES}SecRule REQUEST_METHOD \"@streq POST\" \"id:9105,phase:2,deny,status:403\"\n"
    );
    let mut service = Service::start(
        "enabled=on\nrequest_body_mode=none\nresponse_body_mode=none",
        &rules,
    );
    let mut request = RequestClient::new(service.connect());
    assert_eq!(
        request.begin(&request_head(&[])),
        Ok(RequestDecision::Deny { status: 403 })
    );
    let id = request.transaction_id().unwrap().to_owned();
    let mut client = ResponseClient::new(request.handoff().unwrap());
    client.acknowledge_request_eos().unwrap();
    assert!(client.intervention_pending());
    client
        .acknowledge_outcome(HostOutcome::Denied { status: 403 })
        .unwrap();
    client.finish().unwrap();
    service.finished(&id);
}

#[test]
fn response_client_disabled_runtime_uses_connection_phase_response_and_no_body_eos() {
    let mut service = Service::start(
        "enabled=off\nrequest_body_mode=streaming\nresponse_body_mode=none",
        RULES,
    );
    let (mut client, id) = allowed_request(&service, "HTTP/1.1");
    assert!(client.transaction_id() == id);
    client.begin_response(&response(&[])).unwrap();
    assert_eq!(client.end_response(), Ok(RequestDecision::Allow));
    client.finish().unwrap();
    service.stopped();
    // Disabled Runtime deliberately opens no event file or native transaction.
    assert!(!service.root.join("events.jsonl").exists());
}

#[test]
fn response_client_committed_native_reject_remains_a_terminal_runtime_error() {
    let rules="SecRuleEngine On\nSecRequestBodyAccess On\nSecResponseBodyAccess On\nSecResponseBodyMimeType text/plain\nSecResponseBodyLimit 8\nSecResponseBodyLimitAction Reject\n";
    let mut service = Service::start(STREAMING, rules);
    let (mut client, id) = allowed_request(&service, "HTTP/1.1");
    let headers = [Header {
        name: b"content-type",
        value: b"text/plain",
    }];
    client.begin_response(&response(&headers)).unwrap();
    client.commit(true, true).unwrap();
    assert_eq!(
        client.append_chunk(b"abcdefghijklmnop"),
        Ok(RequestDecision::Allow)
    );
    assert_eq!(
        client.end_response(),
        Err(ClientError::Remote(RemoteError::Runtime))
    );
    assert_eq!(client.finish(), Err(ClientError::InvalidState));
    service.stopped();
    service.check_cleanup(&id);
}
