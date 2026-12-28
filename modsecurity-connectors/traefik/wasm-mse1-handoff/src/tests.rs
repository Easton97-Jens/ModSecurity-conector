// SPDX-License-Identifier: Apache-2.0
use super::*;
use config::Config;
use context::ContextSlot;
use metadata::{Headers, RequestMetadata};
use modsecurity_connector_traefik::engine_wire::{read_frame, write_frame};
use session::BufferedSession;
use std::{
    cell::RefCell,
    io::{self, Cursor, Read, Write},
    rc::Rc,
};

#[derive(Default)]
struct State {
    writes: Vec<u8>,
    drops: usize,
}
struct Transport {
    replies: Cursor<Vec<u8>>,
    state: Rc<RefCell<State>>,
}
impl Read for Transport {
    fn read(&mut self, data: &mut [u8]) -> io::Result<usize> {
        self.replies.read(data)
    }
}
impl Write for Transport {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.state.borrow_mut().writes.extend_from_slice(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
impl Drop for Transport {
    fn drop(&mut self) {
        self.state.borrow_mut().drops += 1;
    }
}
fn result(command: u8, phase: u8, flags: u16, deny: bool) -> Vec<u8> {
    let id: &[u8] = if command == 9 { b"" } else { b"native-tx" };
    let mut payload = vec![command, 0, if deny { 2 } else { 0 }, phase];
    payload.extend(if deny { 403_u16 } else { 0 }.to_be_bytes());
    payload.extend(flags.to_be_bytes());
    payload.extend(u16::try_from(id.len()).unwrap().to_be_bytes());
    payload.extend([0; 4]);
    payload.extend(id);
    payload
}
fn ack(command: u8, phase: u8, flags: u16) -> Vec<u8> {
    result(command, phase, flags, false)
}
fn io(replies: Vec<Vec<u8>>) -> (Transport, Rc<RefCell<State>>) {
    let mut bytes = Vec::new();
    for payload in replies {
        write_frame(&mut bytes, 128, &payload).unwrap();
    }
    let state = Rc::new(RefCell::new(State::default()));
    (
        Transport {
            replies: Cursor::new(bytes),
            state: state.clone(),
        },
        state,
    )
}
fn frames(state: &Rc<RefCell<State>>) -> Vec<modsecurity_connector_traefik::engine_wire::Frame> {
    let state = state.borrow();
    let mut bytes = state.writes.as_slice();
    let mut frames = Vec::new();
    while let Some(frame) = read_frame(&mut bytes).unwrap() {
        frames.push(frame);
    }
    frames
}
fn commands(state: &Rc<RefCell<State>>) -> Vec<u8> {
    frames(state).iter().map(|frame| frame.opcode).collect()
}
fn config() -> Config {
    Config::parse(
        br#"{"unixPath":"/run/mse1.sock","listenerAddress":"192.0.2.20","listenerPort":8443}"#,
    )
    .unwrap()
}
fn metadata() -> RequestMetadata {
    let mut headers = Headers::default();
    headers.push(b"Host", b"example.test").unwrap();
    headers.push(b"X-Forwarded-For", b"203.0.113.250").unwrap();
    RequestMetadata::new(
        &config(),
        b"POST",
        b"/handoff?q=1",
        b"HTTP/1.1",
        b"192.0.2.15:43210",
        headers,
    )
    .unwrap()
}

#[test]
fn original_transport_survives_context_and_response_then_closes_once() {
    let (transport, state) = io(vec![
        ack(1, 2, 0),
        ack(2, 3, 0),
        ack(2, 3, 0),
        ack(3, 3, 4),
        ack(4, 4, 12),
        ack(5, 5, 12),
        ack(5, 5, 12),
        ack(6, 5, 28),
        ack(8, 6, 60),
        ack(9, 6, 124),
    ]);
    let body = vec![b'x'; MAX_CHUNK + 1];
    let session = BufferedSession::begin(transport, &metadata(), &body).unwrap();
    let mut contexts = ContextSlot::default();
    let context = contexts.store(session).unwrap();
    assert_eq!(state.borrow().drops, 0);
    contexts
        .take(context)
        .unwrap()
        .complete(200, &Headers::default(), &body)
        .unwrap();
    assert_eq!(state.borrow().drops, 1);
    assert_eq!(commands(&state), [1, 2, 2, 3, 4, 5, 5, 6, 8, 9]);
    let frames = frames(&state);
    for frame in frames.iter().filter(|frame| matches!(frame.opcode, 2 | 5)) {
        assert!(frame.payload.len() <= MAX_CHUNK);
    }
    assert!(matches!(contexts.take(context), Err(AdapterError::Context)));
}

#[test]
fn actual_source_and_configured_listener_are_encoded_without_header_identity() {
    let (transport, state) = io(vec![ack(1, 2, 0), ack(3, 3, 4)]);
    let session = BufferedSession::begin(transport, &metadata(), b"").unwrap();
    let all = frames(&state);
    let mut bytes = all[0].payload.as_slice();
    fn field<'a>(bytes: &mut &'a [u8]) -> &'a [u8] {
        let length = usize::from(u16::from_be_bytes(bytes[..2].try_into().unwrap()));
        let value = &bytes[2..2 + length];
        *bytes = &bytes[2 + length..];
        value
    }
    assert_eq!(field(&mut bytes), b"POST");
    assert_eq!(field(&mut bytes), b"/handoff?q=1");
    assert_eq!(field(&mut bytes), b"HTTP/1.1");
    assert_eq!(field(&mut bytes), b"example.test");
    assert_eq!(field(&mut bytes), b"192.0.2.15");
    assert_eq!(&bytes[..2], &43210_u16.to_be_bytes());
    bytes = &bytes[2..];
    assert_eq!(field(&mut bytes), b"192.0.2.20");
    assert_eq!(&bytes[..2], &8443_u16.to_be_bytes());
    bytes = &bytes[2..];
    assert!(field(&mut bytes).is_empty());
    drop(session);
    assert_eq!(commands(&state), [1, 3]);
    assert_eq!(state.borrow().drops, 1);
}

#[test]
fn early_deny_retains_original_owner_for_host_completion() {
    let (transport, state) = io(vec![result(1, 2, 1, true)]);
    let session = BufferedSession::begin(transport, &metadata(), b"original body");
    assert!(
        session.is_ok(),
        "a native denial must reach the host action path"
    );
    assert_eq!(commands(&state), [1]);
    assert_eq!(state.borrow().drops, 0);
    drop(session);
    assert_eq!(state.borrow().drops, 1);
}

#[test]
fn disruptive_decisions_drop_owner_without_outcome_or_finish() {
    for stage in [1, 3, 4, 6] {
        let mut replies = Vec::new();
        for (command, phase, flags) in [(1, 2, 0), (3, 3, 4), (4, 4, 12), (6, 5, 28)] {
            replies.push(result(
                command,
                phase,
                flags | u16::from(command == stage),
                command == stage,
            ));
            if command == stage {
                break;
            }
        }
        let (transport, state) = io(replies);
        let result = BufferedSession::begin(transport, &metadata(), b"")
            .and_then(|session| session.complete(200, &Headers::default(), b""));
        assert_eq!(result, Err(AdapterError::UnsupportedIntervention));
        assert_eq!(commands(&state).last(), Some(&stage));
        assert!(!commands(&state)
            .iter()
            .any(|command| [7, 8, 9, 10].contains(command)));
        assert_eq!(state.borrow().drops, 1);
    }
}

#[test]
fn response_transport_failure_has_no_success_finalization() {
    let (transport, state) = io(vec![ack(1, 2, 0), ack(3, 3, 4)]);
    let session = BufferedSession::begin(transport, &metadata(), b"").unwrap();
    assert!(matches!(
        session.complete(200, &Headers::default(), b""),
        Err(AdapterError::Client(_))
    ));
    assert_eq!(commands(&state), [1, 3, 4]);
    assert_eq!(state.borrow().drops, 1);
}

#[test]
fn busy_or_wrong_context_never_replaces_or_reuses_transport() {
    let (first, first_state) = io(vec![]);
    let (second, second_state) = io(vec![]);
    let mut contexts = ContextSlot::default();
    let context = contexts.store(first).unwrap();
    assert!(!contexts.available());
    assert!(matches!(contexts.store(second), Err(AdapterError::Context)));
    assert_eq!(first_state.borrow().drops, 0);
    assert_eq!(second_state.borrow().drops, 1);
    assert!(matches!(
        contexts.take(context + 1),
        Err(AdapterError::Context)
    ));
    assert_eq!(first_state.borrow().drops, 1);
    assert!(contexts.available());
    assert!(matches!(contexts.take(context), Err(AdapterError::Context)));
}

#[test]
fn body_bound_preserves_exact_boundary_and_rejects_one_more_byte() {
    let body = vec![b'x'; MAX_BODY];
    assert_eq!(&*collect_body([body.as_slice()]).unwrap(), &body);
    assert_eq!(
        collect_body([body.as_slice(), b"x"]),
        Err(AdapterError::BodyLimit)
    );
    let (transport, state) = io(vec![]);
    assert!(matches!(
        BufferedSession::begin(transport, &metadata(), &vec![0; MAX_BODY + 1]),
        Err(AdapterError::BodyLimit)
    ));
    assert!(commands(&state).is_empty());
    assert_eq!(state.borrow().drops, 1);
}

#[test]
fn trusted_listener_configuration_is_required_and_closed() {
    for value in [
        br#"{}"#.as_slice(),
        br#"{"unixPath":"relative","listenerAddress":"192.0.2.20","listenerPort":8443}"#,
        br#"{"unixPath":"/run/mse1.sock","listenerAddress":"example.test","listenerPort":8443}"#,
        br#"{"unixPath":"/run/mse1.sock","listenerAddress":"192.0.2.20","listenerPort":0}"#,
        br#"{"unixPath":"/run/mse1.sock","listenerAddress":"192.0.2.20","listenerPort":8443,"bufferResponse":false}"#,
    ] { assert!(matches!(Config::parse(value),Err(AdapterError::Configuration))); }
    let string_port = Config::parse(
        br#"{"unixPath":"/run/mse1.sock","listenerAddress":"::1","listenerPort":"8443"}"#,
    )
    .unwrap();
    assert_eq!(string_port.listener_port, 8443);
}

#[test]
fn missing_host_source_has_no_fallback_to_forwarded_header() {
    for source in [b"".as_slice(), b"unknown", b"192.0.2.1:0"] {
        assert!(matches!(
            RequestMetadata::new(
                &config(),
                b"GET",
                b"/",
                b"HTTP/1.1",
                source,
                Headers::default()
            ),
            Err(AdapterError::Metadata)
        ));
    }
    assert!(RequestMetadata::new(
        &config(),
        b"GET",
        b"/",
        b"HTTP/2.0",
        b"[2001:db8::1]:44321",
        Headers::default()
    )
    .is_ok());
}

fn action_reply(command: u8, phase: u8, flags: u16, redirect: bool) -> Vec<u8> {
    let mut payload = result(command, phase, flags, true);
    if redirect {
        const LOCATION: &[u8] = b"https://example.test/next?q=%2f#fragment";
        payload[2] = 3;
        payload[4..6].copy_from_slice(&307_u16.to_be_bytes());
        payload[12..14].copy_from_slice(&u16::try_from(LOCATION.len()).unwrap().to_be_bytes());
        payload.extend(LOCATION);
    }
    payload
}

fn action_replies(stage: u8, redirect: bool) -> (Vec<Vec<u8>>, Vec<u8>) {
    let mut replies = Vec::new();
    let mut expected = Vec::new();
    for (command, phase, flags) in [
        (1, 2, 0),
        (2, 3, 0),
        (3, 3, 4),
        (4, 4, 12),
        (5, 5, 12),
        (6, 5, 28),
    ] {
        expected.push(command);
        if command == stage {
            replies.push(action_reply(command, phase, flags | 1, redirect));
            replies.push(action_reply(10, phase, flags | 1, redirect));
            replies.push(ack(8, 6, flags | 32));
            replies.push(ack(9, 6, flags | 96));
            break;
        }
        replies.push(ack(command, phase, flags));
    }
    (replies, expected)
}

fn host_action_completes(stage: u8, redirect: bool) {
    use modsecurity_connector_traefik::engine_request::RequestDecision;
    let (replies, mut expected) = action_replies(stage, redirect);
    let (transport, state) = io(replies);
    let session = BufferedSession::begin(transport, &metadata(), b"request bytes").unwrap();
    assert_eq!(session.intervention_pending(), stage <= 3);
    let mut called = false;
    let apply = |decision: &RequestDecision| {
        assert_eq!(commands(&state), expected);
        assert_eq!(state.borrow().drops, 0);
        if redirect {
            assert_eq!(
                decision,
                &RequestDecision::Redirect {
                    status: 307,
                    location: zeroize::Zeroizing::new(
                        "https://example.test/next?q=%2f#fragment".into()
                    ),
                }
            );
        } else {
            assert_eq!(decision, &RequestDecision::Deny { status: 403 });
        }
        called = true;
        Ok(())
    };
    let replaced = if stage <= 3 {
        session.finish_with(apply)
    } else {
        session.complete_with(200, &Headers::default(), b"original response", apply)
    }
    .unwrap();
    assert!(replaced && called);
    expected.extend([10, 8, 9]);
    assert_eq!(commands(&state), expected);
    let frames = frames(&state);
    assert_eq!(
        &*frames[frames.len() - 3].payload,
        if redirect {
            &[3, 1, 1, 51]
        } else {
            &[2, 1, 1, 147]
        }
    );
    assert!(!commands(&state).contains(&7));
    assert_eq!(state.borrow().drops, 1);
}

#[test]
fn p1_deny_calls_host_before_outcome_and_original_cleanup() {
    host_action_completes(1, false);
}
#[test]
fn p1_redirect_calls_host_before_outcome_and_original_cleanup() {
    host_action_completes(1, true);
}
#[test]
fn p2_deny_waits_for_original_request_eos_then_calls_host() {
    host_action_completes(3, false);
}
#[test]
fn p2_redirect_waits_for_original_request_eos_then_calls_host() {
    host_action_completes(3, true);
}
#[test]
fn p3_deny_replaces_original_response_without_p4_or_commit() {
    host_action_completes(4, false);
}
#[test]
fn p3_redirect_replaces_original_response_without_p4_or_commit() {
    host_action_completes(4, true);
}
#[test]
fn p4_deny_replaces_original_response_after_eos_without_commit() {
    host_action_completes(6, false);
}
#[test]
fn p4_redirect_replaces_original_response_after_eos_without_commit() {
    host_action_completes(6, true);
}

#[test]
fn failed_request_host_action_drops_without_acknowledgement_or_finalization() {
    let (replies, expected) = action_replies(1, false);
    let (transport, state) = io(replies);
    let session = BufferedSession::begin(transport, &metadata(), b"request bytes").unwrap();
    assert_eq!(
        session.finish_with(|_| Err(AdapterError::Context)),
        Err(AdapterError::Context)
    );
    assert_eq!(commands(&state), expected);
    assert_eq!(state.borrow().drops, 1);
}

#[test]
fn failed_response_host_action_drops_without_acknowledgement_or_finalization() {
    let (replies, expected) = action_replies(6, true);
    let (transport, state) = io(replies);
    let session = BufferedSession::begin(transport, &metadata(), b"request bytes").unwrap();
    assert_eq!(
        session.complete_with(200, &Headers::default(), b"original response", |_| Err(
            AdapterError::Context
        )),
        Err(AdapterError::Context)
    );
    assert_eq!(commands(&state), expected);
    assert_eq!(state.borrow().drops, 1);
}

#[test]
fn outcome_failure_after_host_completion_never_claims_native_finish() {
    let (transport, state) = io(vec![result(1, 2, 1, true), ack(10, 2, 1)]);
    let session = BufferedSession::begin(transport, &metadata(), b"").unwrap();
    let mut called = false;
    assert_eq!(
        session.finish_with(|_| {
            called = true;
            Ok(())
        }),
        Err(AdapterError::Client(
            modsecurity_connector_traefik::engine_request::ClientError::Protocol
        ))
    );
    assert!(called);
    assert_eq!(commands(&state), [1, 10]);
    assert_eq!(state.borrow().drops, 1);
}

#[test]
fn finish_failure_after_host_completion_never_sends_destroy() {
    let (transport, state) = io(vec![
        result(1, 2, 1, true),
        result(10, 2, 1, true),
        ack(8, 6, 0),
    ]);
    let session = BufferedSession::begin(transport, &metadata(), b"").unwrap();
    assert!(session.finish_with(|_| Ok(())).is_err());
    assert_eq!(commands(&state), [1, 10, 8]);
    assert_eq!(state.borrow().drops, 1);
}

#[test]
fn no_body_p2_handoff_keeps_pending_decision_through_explicit_request_eos() {
    let (transport, state) = io(vec![
        result(1, 3, 1, true),
        ack(3, 3, 4),
        result(10, 3, 5, true),
        ack(8, 6, 36),
        ack(9, 6, 100),
    ]);
    let session = BufferedSession::begin(transport, &metadata(), b"").unwrap();
    assert!(session
        .finish_with(|_| {
            assert_eq!(commands(&state), [1, 3]);
            Ok(())
        })
        .unwrap());
    assert_eq!(commands(&state), [1, 3, 10, 8, 9]);
    assert_eq!(state.borrow().drops, 1);
}

#[test]
fn log_only_preserves_allow_path_without_calling_host_action() {
    let mut replies = vec![
        ack(1, 2, 0),
        ack(3, 3, 4),
        ack(4, 4, 12),
        ack(6, 5, 28),
        ack(8, 6, 60),
        ack(9, 6, 124),
    ];
    for reply in &mut replies[..4] {
        reply[2] = 1;
    }
    let (transport, state) = io(replies);
    let session = BufferedSession::begin(transport, &metadata(), b"").unwrap();
    assert!(!session.intervention_pending());
    assert!(!session
        .complete_with(200, &Headers::default(), b"", |_| panic!(
            "Allow/LogOnly has no host action"
        ))
        .unwrap());
    assert_eq!(commands(&state), [1, 3, 4, 6, 8, 9]);
    assert_eq!(state.borrow().drops, 1);
}
