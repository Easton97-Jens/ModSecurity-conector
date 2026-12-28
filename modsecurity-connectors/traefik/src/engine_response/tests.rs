// SPDX-License-Identifier: Apache-2.0
use super::*;
use crate::{
    engine_request::{RequestClient, RequestHead},
    engine_wire::{read_frame, write_frame},
};
use std::{
    cell::RefCell,
    io::{self, Cursor, Read, Write},
    rc::Rc,
};

#[derive(Default)]
struct State {
    written: Vec<u8>,
    read_error: Option<io::ErrorKind>,
    write_error: Option<io::ErrorKind>,
    flush_error: Option<io::ErrorKind>,
}
struct Transport {
    replies: Cursor<Vec<u8>>,
    state: Rc<RefCell<State>>,
}
impl Read for Transport {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        if let Some(kind) = self.state.borrow().read_error {
            return Err(io::Error::from(kind));
        }
        self.replies.read(bytes)
    }
}
impl Write for Transport {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut state = self.state.borrow_mut();
        if let Some(kind) = state.write_error {
            return Err(io::Error::from(kind));
        }
        state.written.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        self.state
            .borrow()
            .flush_error
            .map_or(Ok(()), |kind| Err(io::Error::from(kind)))
    }
}
fn reply(
    command: u8,
    action: u8,
    phase: u8,
    status: u16,
    flags: u16,
    id: &[u8],
    redirect: &[u8],
) -> Vec<u8> {
    let mut p = vec![command, 0, action, phase];
    p.extend(status.to_be_bytes());
    p.extend(flags.to_be_bytes());
    p.extend((id.len() as u16).to_be_bytes());
    p.extend([0, 0]);
    p.extend((redirect.len() as u16).to_be_bytes());
    p.extend(id);
    p.extend(redirect);
    p
}
fn ack(command: u8, phase: u8, flags: u16) -> Vec<u8> {
    reply(
        command,
        0,
        phase,
        0,
        flags,
        if command == 9 { b"" } else { b"tx" },
        b"",
    )
}
fn head() -> ResponseHead<'static> {
    ResponseHead {
        status: 200,
        http_version: "HTTP/1.1",
        headers: &[],
    }
}
fn request(version: &str) -> RequestHead<'_> {
    RequestHead {
        method: "POST",
        uri: "/response",
        http_version: version,
        hostname: "example.test",
        client_address: "127.0.0.1",
        client_port: 12345,
        server_address: "127.0.0.1",
        server_port: 80,
        host_request_id: "case",
        headers: &[],
    }
}
fn handoff(
    replies: Vec<Vec<u8>>,
    version: &str,
) -> (RequestHandoff<Transport>, Rc<RefCell<State>>) {
    let mut responses = vec![ack(1, 2, 0), ack(3, 3, 4)];
    responses.extend(replies);
    let (mut client, state) = request_client(responses);
    client.begin(&request(version)).unwrap();
    client.end_request().unwrap();
    (client.handoff().unwrap(), state)
}
fn request_client(replies: Vec<Vec<u8>>) -> (RequestClient<Transport>, Rc<RefCell<State>>) {
    let mut bytes = Vec::new();
    for payload in replies {
        write_frame(&mut bytes, 128, &payload).unwrap();
    }
    let state = Rc::new(RefCell::new(State::default()));
    (
        RequestClient::new(Transport {
            replies: Cursor::new(bytes),
            state: state.clone(),
        }),
        state,
    )
}
fn commands(state: &Rc<RefCell<State>>) -> Vec<u8> {
    let state = state.borrow();
    let mut bytes = state.written.as_slice();
    let mut result = Vec::new();
    while let Some(frame) = read_frame(&mut bytes).unwrap() {
        result.push(frame.opcode);
    }
    result
}
fn normal() -> Vec<Vec<u8>> {
    vec![
        ack(4, 4, 12),
        ack(5, 5, 12),
        ack(6, 5, 28),
        ack(8, 6, 60),
        ack(9, 6, 124),
    ]
}

#[test]
fn response_lifecycle_keeps_native_identity_and_exact_commands() {
    let (h, state) = handoff(normal(), "HTTP/1.1");
    let mut c = ResponseClient::new(h);
    assert_eq!(c.transaction_id(), "tx");
    assert!(!c.intervention_pending());
    assert_eq!(c.begin_response(&head()), Ok(ResponseDecision::Allow));
    assert_eq!(c.append_chunk(b"body"), Ok(ResponseDecision::Allow));
    assert_eq!(c.end_response(), Ok(ResponseDecision::Allow));
    c.finish().unwrap();
    assert_eq!(commands(&state), [1, 3, 4, 5, 6, 8, 9]);
}

#[test]
fn applied_intervention_is_reported_once_and_stays_terminal_for_body() {
    let (h, state) = handoff(
        vec![
            reply(4, 2, 4, 403, 13, b"tx", b""),
            reply(10, 2, 4, 403, 13, b"tx", b""),
            ack(8, 6, 44),
            ack(9, 6, 108),
        ],
        "HTTP/1.1",
    );
    let mut c = ResponseClient::new(h);
    assert_eq!(
        c.begin_response(&head()),
        Ok(ResponseDecision::Deny { status: 403 })
    );
    assert!(c.intervention_pending());
    let sent = state.borrow().written.len();
    assert_eq!(c.append_chunk(b"blocked"), Err(ClientError::InvalidState));
    assert_eq!(
        c.acknowledge_outcome(HostOutcome::Denied { status: 404 }),
        Err(ClientError::InvalidInput)
    );
    assert_eq!(state.borrow().written.len(), sent);
    c.acknowledge_outcome(HostOutcome::Denied { status: 403 })
        .unwrap();
    assert!(!c.intervention_pending());
    assert_eq!(
        c.acknowledge_outcome(HostOutcome::Denied { status: 403 }),
        Err(ClientError::InvalidState)
    );
    assert_eq!(c.end_response(), Err(ClientError::InvalidState));
    c.finish().unwrap();
    assert_eq!(commands(&state), [1, 3, 4, 10, 8, 9]);
}

fn late(action: u8, flags: u16, outcome: HostOutcome) {
    let (h, state) = handoff(
        vec![
            ack(4, 4, 12),
            ack(7, 4, 12),
            ack(5, 5, 12),
            reply(6, 2, 5, 403, 29, b"tx", b""),
            reply(
                10,
                action,
                5,
                if action == 5 { 200 } else { 0 },
                flags,
                b"tx",
                b"",
            ),
            ack(8, 6, 60),
            ack(9, 6, 124),
        ],
        "HTTP/1.1",
    );
    let mut c = ResponseClient::new(h);
    c.begin_response(&head()).unwrap();
    c.commit(true, true).unwrap();
    c.append_chunk(b"body").unwrap();
    assert_eq!(c.end_response(), Ok(ResponseDecision::Deny { status: 403 }));
    c.acknowledge_outcome(outcome).unwrap();
    c.finish().unwrap();
    assert_eq!(commands(&state), [1, 3, 4, 7, 5, 6, 10, 8, 9]);
}
#[test]
fn committed_safe_rule_uses_only_the_callers_reported_log_outcome() {
    late(
        1,
        30,
        HostOutcome::LogOnly {
            visible_status: 200,
        },
    );
}
#[test]
fn committed_strict_http1_rule_uses_only_the_callers_reported_abort() {
    late(
        5,
        31,
        HostOutcome::Http1ConnectionAborted {
            visible_status: 200,
        },
    );
}

#[test]
fn http2_cannot_acknowledge_an_http1_connection_abort() {
    let (h, state) = handoff(
        vec![
            ack(4, 4, 12),
            ack(7, 4, 12),
            reply(6, 2, 5, 403, 29, b"tx", b""),
        ],
        "HTTP/2",
    );
    let mut c = ResponseClient::new(h);
    c.begin_response(&head()).unwrap();
    c.commit(true, false).unwrap();
    c.end_response().unwrap();
    let sent = state.borrow().written.len();
    assert_eq!(
        c.acknowledge_outcome(HostOutcome::Http1ConnectionAborted {
            visible_status: 200
        }),
        Err(ClientError::InvalidInput)
    );
    assert_eq!(state.borrow().written.len(), sent);
    assert!(c.intervention_pending());
    assert_eq!(c.finish(), Err(ClientError::InvalidState));
    assert_eq!(commands(&state), [1, 3, 4, 7, 6]);
}

#[test]
fn no_body_response_eos_keeps_wire_completion_without_inventing_inspection() {
    let (h, state) = handoff(
        vec![ack(4, 4, 12), ack(6, 0, 28), ack(8, 6, 60), ack(9, 6, 124)],
        "HTTP/1.1",
    );
    let mut c = ResponseClient::new(h);
    c.begin_response(&head()).unwrap();
    assert_eq!(c.end_response(), Ok(ResponseDecision::Allow));
    c.finish().unwrap();
    assert_eq!(commands(&state), [1, 3, 4, 6, 8, 9]);
}

#[test]
fn no_body_request_eos_preserves_the_original_pending_deny() {
    let (mut request, state) = request_client(vec![
        reply(1, 2, 3, 403, 1, b"tx", b""),
        ack(3, 3, 4),
        reply(10, 2, 3, 403, 5, b"tx", b""),
        ack(8, 6, 36),
        ack(9, 6, 100),
    ]);
    request.begin(&super::tests::request("HTTP/1.1")).unwrap();
    let mut c = ResponseClient::new(request.handoff().unwrap());
    c.acknowledge_request_eos().unwrap();
    assert!(c.intervention_pending());
    assert_eq!(c.acknowledge_request_eos(), Err(ClientError::InvalidState));
    c.acknowledge_outcome(HostOutcome::Denied { status: 403 })
        .unwrap();
    c.finish().unwrap();
    assert_eq!(commands(&state), [1, 3, 10, 8, 9]);
}

#[test]
fn local_metadata_order_and_commit_limits_do_not_write_or_poison() {
    let (h, state) = handoff(
        vec![
            ack(4, 4, 12),
            ack(7, 4, 12),
            ack(7, 4, 12),
            ack(5, 5, 12),
            ack(6, 5, 28),
            ack(8, 6, 60),
            ack(9, 6, 124),
        ],
        "HTTP/1.1",
    );
    let mut c = ResponseClient::new(h);
    let before = state.borrow().written.len();
    assert_eq!(c.end_response(), Err(ClientError::InvalidState));
    assert_eq!(c.commit(true, false), Err(ClientError::InvalidState));
    let mut invalid = head();
    invalid.status = 99;
    assert_eq!(c.begin_response(&invalid), Err(ClientError::InvalidInput));
    let bad = [Header {
        name: b"x:y",
        value: b"value",
    }];
    invalid = head();
    invalid.headers = &bad;
    assert_eq!(c.begin_response(&invalid), Err(ClientError::InvalidInput));
    assert_eq!(state.borrow().written.len(), before);
    c.begin_response(&head()).unwrap();
    let before = state.borrow().written.len();
    assert_eq!(
        c.append_chunk(&vec![0; 32769]),
        Err(ClientError::InvalidInput)
    );
    assert_eq!(c.commit(false, true), Err(ClientError::InvalidInput));
    assert_eq!(state.borrow().written.len(), before);
    c.commit(true, false).unwrap();
    let before = state.borrow().written.len();
    assert_eq!(c.commit(false, false), Err(ClientError::InvalidInput));
    assert_eq!(state.borrow().written.len(), before);
    c.commit(true, true).unwrap();
    c.append_chunk(&vec![0; 32768]).unwrap();
    c.end_response().unwrap();
    c.finish().unwrap();
}

#[test]
fn malformed_response_or_remote_error_blocks_every_following_operation() {
    let mut wrong_command = ack(4, 4, 12);
    wrong_command[0] = 6;
    let mut wrong_flags = ack(4, 4, 12);
    wrong_flags[7] = 28;
    let mut changed_id = ack(4, 4, 12);
    changed_id[14] = b'u';
    let mut remote = ack(4, 0, 4);
    remote[1] = 4;
    for (p, want) in [
        (wrong_command, ClientError::Protocol),
        (wrong_flags, ClientError::Protocol),
        (changed_id, ClientError::Protocol),
        (
            remote,
            ClientError::Remote(crate::engine_request::RemoteError::Limit),
        ),
    ] {
        let (h, state) = handoff(vec![p], "HTTP/1.1");
        let mut c = ResponseClient::new(h);
        assert_eq!(c.begin_response(&head()), Err(want));
        let sent = state.borrow().written.len();
        assert_eq!(c.begin_response(&head()), Err(ClientError::InvalidState));
        assert_eq!(c.append_chunk(b"next"), Err(ClientError::InvalidState));
        assert_eq!(c.end_response(), Err(ClientError::InvalidState));
        assert_eq!(c.commit(true, false), Err(ClientError::InvalidState));
        assert_eq!(c.finish(), Err(ClientError::InvalidState));
        assert_eq!(state.borrow().written.len(), sent);
    }
}

#[test]
fn transport_read_write_and_flush_errors_remain_terminal() {
    for mode in 0..3 {
        let (h, state) = handoff(normal(), "HTTP/1.1");
        let mut c = ResponseClient::new(h);
        let kind = if mode == 0 {
            io::ErrorKind::TimedOut
        } else {
            io::ErrorKind::BrokenPipe
        };
        match mode {
            0 => state.borrow_mut().read_error = Some(kind),
            1 => state.borrow_mut().write_error = Some(kind),
            _ => state.borrow_mut().flush_error = Some(kind),
        }
        assert_eq!(c.begin_response(&head()), Err(ClientError::Transport(kind)));
        let sent = state.borrow().written.len();
        assert_eq!(c.end_response(), Err(ClientError::InvalidState));
        assert_eq!(c.finish(), Err(ClientError::InvalidState));
        assert_eq!(state.borrow().written.len(), sent);
    }
}

#[test]
fn finish_requires_complete_response_and_validates_finish_then_empty_destroy_id() {
    let (h, state) = handoff(vec![], "HTTP/1.1");
    assert_eq!(
        ResponseClient::new(h).finish(),
        Err(ClientError::InvalidState)
    );
    assert_eq!(commands(&state), [1, 3]);
    for invalid_finish in [true, false] {
        let mut finished = ack(8, 6, 60);
        let mut destroyed = ack(9, 6, 124);
        if invalid_finish {
            finished[7] = 28;
        } else {
            destroyed = reply(9, 0, 6, 0, 124, b"tx", b"");
        }
        let (h, state) = handoff(
            vec![ack(4, 4, 12), ack(6, 5, 28), finished, destroyed],
            "HTTP/1.1",
        );
        let mut c = ResponseClient::new(h);
        c.begin_response(&head()).unwrap();
        c.end_response().unwrap();
        assert_eq!(c.finish(), Err(ClientError::Protocol));
        assert_eq!(
            commands(&state),
            if invalid_finish {
                vec![1, 3, 4, 6, 8]
            } else {
                vec![1, 3, 4, 6, 8, 9]
            }
        );
    }
}

#[test]
fn redirect_outcome_retains_the_exact_target_and_original_phase() {
    let (h, state) = handoff(
        vec![
            reply(4, 3, 4, 302, 13, b"tx", b"/next"),
            reply(10, 3, 4, 302, 13, b"tx", b"/next"),
            ack(8, 6, 44),
            ack(9, 6, 108),
        ],
        "HTTP/1.1",
    );
    let mut c = ResponseClient::new(h);
    let decision = c.begin_response(&head()).unwrap();
    assert!(
        matches!(decision,ResponseDecision::Redirect {status:302,location} if location.as_str()=="/next")
    );
    c.acknowledge_outcome(HostOutcome::Redirected { status: 302 })
        .unwrap();
    c.finish().unwrap();
    assert_eq!(commands(&state), [1, 3, 4, 10, 8, 9]);
}
