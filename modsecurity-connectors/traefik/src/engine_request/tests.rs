// SPDX-License-Identifier: Apache-2.0
use super::*;
use crate::engine_wire::{read_frame, write_frame};
use std::io::{self, Cursor, Read, Write};

#[derive(Default)]
struct Transport {
    replies: Cursor<Vec<u8>>,
    written: Vec<u8>,
    read_error: Option<io::ErrorKind>,
    write_error: Option<io::ErrorKind>,
}

impl Read for Transport {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        if let Some(kind) = self.read_error {
            return Err(io::Error::from(kind));
        }
        self.replies.read(bytes)
    }
}
impl Write for Transport {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if let Some(kind) = self.write_error {
            return Err(io::Error::from(kind));
        }
        self.written.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn head<'a>(headers: &'a [Header<'a>]) -> RequestHead<'a> {
    RequestHead {
        method: "POST",
        uri: "/mse1",
        http_version: "HTTP/1.1",
        hostname: "example.test",
        client_address: "127.0.0.1",
        client_port: 12345,
        server_address: "127.0.0.1",
        server_port: 80,
        host_request_id: "mse1-host-request",
        headers,
    }
}

fn result(command: u8, action: u8, flags: u16, id: &[u8]) -> Vec<u8> {
    let phase = if command == 1 { 2 } else { 3 };
    let mut payload = vec![command, 0, action, phase, 0, 0];
    if action == 2 {
        payload[4..6].copy_from_slice(&403u16.to_be_bytes());
    }
    if action == 3 {
        payload[4..6].copy_from_slice(&302u16.to_be_bytes());
    }
    payload.extend_from_slice(&flags.to_be_bytes());
    payload.extend_from_slice(&u16::try_from(id.len()).unwrap().to_be_bytes());
    payload.extend_from_slice(&[0; 4]);
    payload.extend_from_slice(id);
    payload
}

fn transport(replies: &[Vec<u8>]) -> Transport {
    let mut wire = Vec::new();
    for reply in replies {
        write_frame(&mut wire, 128, reply).unwrap();
    }
    Transport {
        replies: Cursor::new(wire),
        ..Transport::default()
    }
}

fn redirect_result(values: [&[u8]; 3]) -> Vec<u8> {
    let mut reply = result(1, 3, 1, b"");
    for (index, value) in values.iter().enumerate() {
        let offset = 8 + 2 * index;
        reply[offset..offset + 2]
            .copy_from_slice(&u16::try_from(value.len()).unwrap().to_be_bytes());
        reply.extend_from_slice(value);
    }
    reply
}

#[test]
fn request_handoff_keeps_exact_commands_and_transaction_open() {
    let replies = [
        result(1, 0, 0, b"native-id"),
        result(2, 0, 0, b"native-id"),
        result(3, 0, 4, b"native-id"),
    ];
    let mut client = RequestClient::new(transport(&replies));
    let headers = [Header {
        name: b"X-ID",
        value: b"a\t\xff",
    }];
    assert_eq!(client.begin(&head(&headers)), Ok(RequestDecision::Allow));
    assert_eq!(
        client.append_chunk(b"marker=ordinary"),
        Ok(RequestDecision::Allow)
    );
    assert_eq!(client.end_request(), Ok(RequestDecision::Allow));
    assert_eq!(client.transaction_id(), Some("native-id"));
    let handoff = client.handoff().unwrap();
    assert_eq!(handoff.transaction_id(), "native-id");
    assert!(!handoff.intervention_pending());
    let io = handoff.into_transport();
    let mut sent = io.written.as_slice();
    let begin = read_frame(&mut sent).unwrap().unwrap();
    assert_eq!(begin.opcode, 1);
    assert!(begin.payload.ends_with(b"\0\x01\0\x04X-ID\0\x03a\t\xff"));
    assert_eq!(read_frame(&mut sent).unwrap().unwrap().opcode, 2);
    assert_eq!(read_frame(&mut sent).unwrap().unwrap().opcode, 3);
    assert!(read_frame(&mut sent).unwrap().is_none());
}

#[test]
fn denied_request_cannot_send_body_and_handoff_requires_host_outcome() {
    let mut client = RequestClient::new(transport(&[result(1, 2, 1, b"native-id")]));
    assert_eq!(
        client.begin(&head(&[])),
        Ok(RequestDecision::Deny { status: 403 })
    );
    let written = client.transport.written.len();
    assert_eq!(
        client.append_chunk(b"blocked"),
        Err(ClientError::InvalidState)
    );
    assert_eq!(client.end_request(), Err(ClientError::InvalidState));
    assert_eq!(client.transport.written.len(), written);
    let handoff = client.handoff().unwrap();
    assert!(handoff.intervention_pending());
}

#[test]
fn eos_deny_is_distinct_from_body_chunk_acceptance() {
    let mut client = RequestClient::new(transport(&[
        result(1, 0, 0, b"native-id"),
        result(2, 0, 0, b"native-id"),
        result(3, 2, 5, b"native-id"),
    ]));
    client.begin(&head(&[])).unwrap();
    assert_eq!(
        client.append_chunk(b"marker=blocked"),
        Ok(RequestDecision::Allow)
    );
    assert_eq!(
        client.end_request(),
        Ok(RequestDecision::Deny { status: 403 })
    );
    assert!(client.handoff().unwrap().intervention_pending());
}

#[test]
fn malformed_result_never_allows_and_poison_blocks_the_next_command() {
    let valid = result(1, 0, 0, b"native-id");
    let mut truncated = valid.clone();
    truncated.pop();
    let mut trailing = valid.clone();
    trailing.push(0);
    let mut bad_command = valid.clone();
    bad_command[0] = 3;
    let mut bad_action = valid.clone();
    bad_action[2] = 255;
    let mut bad_phase = valid.clone();
    bad_phase[3] = 4;
    let mut bad_status = valid.clone();
    bad_status[5] = 200;
    let mut bad_flags = valid.clone();
    bad_flags[7] = 4;
    let mut unknown_flags = valid.clone();
    unknown_flags[6] = 1;
    let mut invalid_utf8 = valid.clone();
    invalid_utf8[14] = 255;
    let mut nul_id = valid.clone();
    nul_id[14] = 0;
    for payload in [
        truncated,
        trailing,
        bad_command,
        bad_action,
        bad_phase,
        bad_status,
        bad_flags,
        unknown_flags,
        invalid_utf8,
        nul_id,
        result(1, 0, 0, b""),
    ] {
        let mut client = RequestClient::new(transport(&[payload]));
        assert_eq!(client.begin(&head(&[])), Err(ClientError::Protocol));
        let sent = client.transport.written.len();
        assert_eq!(client.begin(&head(&[])), Err(ClientError::InvalidState));
        assert_eq!(client.append_chunk(b"next"), Err(ClientError::InvalidState));
        assert_eq!(client.end_request(), Err(ClientError::InvalidState));
        assert_eq!(client.transport.written.len(), sent);
        assert!(matches!(client.handoff(), Err(ClientError::InvalidState)));
    }
}

#[test]
fn remote_error_with_empty_id_is_classified_before_success_fields() {
    let mut failure = result(1, 0, 0, b"");
    failure[1] = 4;
    failure[3] = 0;
    let mut client = RequestClient::new(transport(&[failure]));
    assert_eq!(
        client.begin(&head(&[])),
        Err(ClientError::Remote(RemoteError::Limit))
    );
    assert!(matches!(client.handoff(), Err(ClientError::InvalidState)));
}

#[test]
fn changed_transaction_identity_is_a_protocol_failure() {
    let mut client = RequestClient::new(transport(&[
        result(1, 0, 0, b"first"),
        result(3, 0, 4, b"second"),
    ]));
    client.begin(&head(&[])).unwrap();
    assert_eq!(client.end_request(), Err(ClientError::Protocol));
    assert!(matches!(client.handoff(), Err(ClientError::InvalidState)));
}

#[test]
fn transport_failure_is_redacted_and_cannot_be_handed_off() {
    for kind in [io::ErrorKind::TimedOut, io::ErrorKind::ConnectionReset] {
        let mut client = RequestClient::new(Transport {
            read_error: Some(kind),
            ..Transport::default()
        });
        assert_eq!(client.begin(&head(&[])), Err(ClientError::Transport(kind)));
        assert_eq!(client.end_request(), Err(ClientError::InvalidState));
        assert!(matches!(client.handoff(), Err(ClientError::InvalidState)));
    }
    let mut client = RequestClient::new(Transport {
        write_error: Some(io::ErrorKind::BrokenPipe),
        ..Transport::default()
    });
    assert_eq!(
        client.begin(&head(&[])),
        Err(ClientError::Transport(io::ErrorKind::BrokenPipe))
    );
    assert!(matches!(client.handoff(), Err(ClientError::InvalidState)));
}

#[test]
fn begin_validates_input_before_any_bytes_are_written() {
    let bad_headers = [Header {
        name: b"X-ID",
        value: b"line\r\nnext",
    }];
    let mut client = RequestClient::new(transport(&[]));
    assert_eq!(
        client.begin(&head(&bad_headers)),
        Err(ClientError::InvalidInput)
    );
    let mut invalid = head(&[]);
    invalid.method = "";
    assert_eq!(client.begin(&invalid), Err(ClientError::InvalidInput));
    invalid = head(&[]);
    invalid.client_address = "not-an-address";
    assert_eq!(client.begin(&invalid), Err(ClientError::InvalidInput));
    assert!(client.transport.written.is_empty());
}

#[test]
fn chunk_limit_is_checked_without_buffering_or_writing_an_oversized_chunk() {
    let mut client =
        RequestClient::new(transport(&[result(1, 0, 0, b"id"), result(2, 0, 0, b"id")]));
    client.begin(&head(&[])).unwrap();
    assert_eq!(
        client.append_chunk(&vec![0; 32768]),
        Ok(RequestDecision::Allow)
    );
    let sent = client.transport.written.len();
    assert_eq!(
        client.append_chunk(&vec![0; 32769]),
        Err(ClientError::InvalidInput)
    );
    assert_eq!(client.transport.written.len(), sent);
    assert!(matches!(client.handoff(), Err(ClientError::InvalidState)));
}

#[test]
fn incomplete_or_repeated_request_operations_do_not_reach_the_wire() {
    let mut client =
        RequestClient::new(transport(&[result(1, 0, 0, b"id"), result(3, 0, 4, b"id")]));
    assert_eq!(client.append_chunk(b"body"), Err(ClientError::InvalidState));
    assert_eq!(client.end_request(), Err(ClientError::InvalidState));
    assert!(client.transport.written.is_empty());
    client.begin(&head(&[])).unwrap();
    assert_eq!(client.begin(&head(&[])), Err(ClientError::InvalidState));
    client.end_request().unwrap();
    let sent = client.transport.written.len();
    assert_eq!(client.end_request(), Err(ClientError::InvalidState));
    assert_eq!(client.transport.written.len(), sent);
    assert!(client.handoff().is_ok());
}

#[test]
fn redirect_is_typed_and_its_debug_does_not_disclose_the_target() {
    let target = b"/private-target?dummy=known-test-data";
    let mut reply = result(1, 3, 1, b"native-id");
    reply[12..14].copy_from_slice(&u16::try_from(target.len()).unwrap().to_be_bytes());
    reply.extend_from_slice(target);
    let mut client = RequestClient::new(transport(&[reply]));
    let decision = client.begin(&head(&[])).unwrap();
    assert!(
        matches!(&decision, RequestDecision::Redirect { status: 302, location }
        if location.as_bytes() == target)
    );
    assert!(!format!("{decision:?}").contains("private-target"));
    assert!(client.handoff().unwrap().intervention_pending());
}

#[test]
fn every_known_remote_error_is_terminal_and_unknown_codes_are_protocol_errors() {
    for (code, expected) in [
        (1, RemoteError::Protocol),
        (2, RemoteError::State),
        (3, RemoteError::Runtime),
        (4, RemoteError::Limit),
        (5, RemoteError::Internal),
    ] {
        let mut reply = result(1, 0, 0, b"");
        reply[1] = code;
        reply[3] = 0;
        let mut client = RequestClient::new(transport(&[reply]));
        assert_eq!(client.begin(&head(&[])), Err(ClientError::Remote(expected)));
        assert!(matches!(client.handoff(), Err(ClientError::InvalidState)));
    }
    let mut reply = result(1, 0, 0, b"");
    reply[1] = 6;
    let mut client = RequestClient::new(transport(&[reply]));
    assert_eq!(client.begin(&head(&[])), Err(ClientError::Protocol));
}

#[test]
fn clean_eof_partial_frame_and_wrong_result_opcode_are_protocol_errors() {
    let mut wrong_opcode = Vec::new();
    write_frame(&mut wrong_opcode, 129, &result(1, 0, 0, b"id")).unwrap();
    for wire in [Vec::new(), b"MSE1".to_vec(), wrong_opcode] {
        let mut client = RequestClient::new(Transport {
            replies: Cursor::new(wire),
            ..Transport::default()
        });
        assert_eq!(client.begin(&head(&[])), Err(ClientError::Protocol));
        assert!(matches!(client.handoff(), Err(ClientError::InvalidState)));
    }
}

#[test]
fn inconsistent_deny_redirect_and_eos_results_fail_closed() {
    for mut reply in [
        result(1, 2, 0, b"id"),
        result(1, 0, 1, b"id"),
        result(1, 0, 2, b"id"),
        result(1, 0, 8, b"id"),
        result(1, 0, 16, b"id"),
        result(1, 0, 32, b"id"),
        result(1, 0, 64, b"id"),
    ] {
        let mut client = RequestClient::new(transport(&[reply.clone()]));
        assert_eq!(client.begin(&head(&[])), Err(ClientError::Protocol));
        reply[2] = 2;
        reply[4..6].copy_from_slice(&200u16.to_be_bytes());
        let mut client = RequestClient::new(transport(&[reply]));
        assert_eq!(client.begin(&head(&[])), Err(ClientError::Protocol));
    }
    let mut redirect = result(1, 3, 1, b"id");
    redirect[4..6].copy_from_slice(&403u16.to_be_bytes());
    let mut client = RequestClient::new(transport(&[redirect]));
    assert_eq!(client.begin(&head(&[])), Err(ClientError::Protocol));
    let mut client =
        RequestClient::new(transport(&[result(1, 0, 0, b"id"), result(3, 0, 0, b"id")]));
    client.begin(&head(&[])).unwrap();
    assert_eq!(client.end_request(), Err(ClientError::Protocol));
}

#[test]
fn result_text_bounds_and_redirect_controls_are_checked_exactly() {
    for (index, length) in [(0, 257usize), (1, 257), (2, 2049)] {
        let oversized = vec![b'x'; length];
        let mut values = [b"id".as_slice(), b"rule", b"/next"];
        values[index] = &oversized;
        // Every other field is valid and all lengths match the actual bytes.
        // Each variant must fail specifically on its own independent bound.
        let reply = redirect_result(values);
        let mut client = RequestClient::new(transport(&[reply]));
        assert_eq!(client.begin(&head(&[])), Err(ClientError::Protocol));
        assert!(matches!(client.handoff(), Err(ClientError::InvalidState)));
    }
    for target in [b"/a b".as_slice(), b"/a\r\nb", b"/a\0b"] {
        let mut reply = result(1, 3, 1, b"id");
        reply[12..14].copy_from_slice(&u16::try_from(target.len()).unwrap().to_be_bytes());
        reply.extend_from_slice(target);
        let mut client = RequestClient::new(transport(&[reply]));
        assert_eq!(client.begin(&head(&[])), Err(ClientError::Protocol));
    }
    let mut reply = result(1, 1, 0, &vec![b'i'; 256]);
    reply[10..12].copy_from_slice(&256u16.to_be_bytes());
    reply.extend(std::iter::repeat_n(b'r', 256));
    let mut client = RequestClient::new(transport(&[reply]));
    assert_eq!(client.begin(&head(&[])), Ok(RequestDecision::LogOnly));
    let max_id = vec![b'i'; 256];
    let max_rule = vec![b'r'; 256];
    let max_redirect = vec![b'x'; 2048];
    let mut client = RequestClient::new(transport(&[redirect_result([
        &max_id,
        &max_rule,
        &max_redirect,
    ])]));
    assert!(
        matches!(client.begin(&head(&[])), Ok(RequestDecision::Redirect { status: 302, location })
        if location.len() == 2048)
    );
    assert!(client.handoff().unwrap().intervention_pending());
}

#[test]
fn begin_payload_cannot_exceed_64_kib_even_with_individually_valid_headers() {
    let full = vec![b'x'; 8192];
    let fixed = payload::encode_begin(&head(&[])).unwrap().len();
    let tail = vec![b'y'; 65536 - fixed - 8 * 5 - 7 * full.len()];
    let mut headers: Vec<_> = (0..7)
        .map(|_| Header {
            name: b"x",
            value: &full,
        })
        .collect();
    headers.push(Header {
        name: b"x",
        value: &tail,
    });
    assert_eq!(payload::encode_begin(&head(&headers)).unwrap().len(), 65536);
    let mut oversized = tail.clone();
    oversized.push(b'y');
    headers.pop();
    headers.push(Header {
        name: b"x",
        value: &oversized,
    });
    let mut client = RequestClient::new(transport(&[]));
    assert_eq!(
        client.begin(&head(&headers)),
        Err(ClientError::InvalidInput)
    );
    assert!(client.transport.written.is_empty());
}

#[test]
fn begin_field_and_header_limits_are_rejected_before_transport_use() {
    let invalid_name = vec![b'x'; 257];
    let invalid_value = vec![b'x'; 8193];
    for header in [
        Header {
            name: &invalid_name,
            value: b"",
        },
        Header {
            name: b"x",
            value: &invalid_value,
        },
        Header {
            name: b"x:y",
            value: b"",
        },
        Header {
            name: b"x",
            value: b"\x7f",
        },
        Header {
            name: b"",
            value: b"",
        },
    ] {
        let mut client = RequestClient::new(transport(&[]));
        assert_eq!(
            client.begin(&head(&[header])),
            Err(ClientError::InvalidInput)
        );
        assert!(client.transport.written.is_empty());
    }
    let headers: Vec<_> = (0..129)
        .map(|_| Header {
            name: b"x",
            value: b"",
        })
        .collect();
    let mut client = RequestClient::new(transport(&[]));
    assert_eq!(
        client.begin(&head(&headers)),
        Err(ClientError::InvalidInput)
    );
    let long_method = "x".repeat(33);
    let mut invalid = head(&[]);
    invalid.method = &long_method;
    assert_eq!(client.begin(&invalid), Err(ClientError::InvalidInput));
    invalid.method = "GET\0bad";
    assert_eq!(client.begin(&invalid), Err(ClientError::InvalidInput));
    assert!(client.transport.written.is_empty());
}

#[test]
fn no_body_begin_allows_phase_three_but_still_requires_explicit_wire_eos() {
    let mut begin = result(1, 0, 0, b"native-id");
    begin[3] = 3;
    let mut client = RequestClient::new(transport(&[begin.clone(), result(3, 0, 4, b"native-id")]));
    assert_eq!(client.begin(&head(&[])), Ok(RequestDecision::Allow));
    let sent = client.transport.written.len();
    assert_eq!(
        client.append_chunk(b"unavailable"),
        Err(ClientError::InvalidState)
    );
    assert_eq!(client.transport.written.len(), sent);
    assert_eq!(client.end_request(), Ok(RequestDecision::Allow));
    let handoff = client.handoff().unwrap();
    assert_eq!(handoff.transaction_id(), "native-id");
    assert!(!handoff.intervention_pending());
    let mut client = RequestClient::new(transport(&[begin]));
    client.begin(&head(&[])).unwrap();
    assert!(matches!(client.handoff(), Err(ClientError::InvalidState)));
}

#[test]
fn no_body_begin_denial_remains_pending_when_transport_passes_to_next_owner() {
    let mut begin = result(1, 2, 1, b"native-id");
    begin[3] = 3;
    let mut client = RequestClient::new(transport(&[begin, result(3, 0, 4, b"native-id")]));
    assert_eq!(
        client.begin(&head(&[])),
        Ok(RequestDecision::Deny { status: 403 })
    );
    assert_eq!(
        client.append_chunk(b"unavailable"),
        Err(ClientError::InvalidState)
    );
    assert_eq!(client.end_request(), Err(ClientError::InvalidState));
    let handoff = client.handoff().unwrap();
    assert_eq!(handoff.transaction_id(), "native-id");
    assert!(handoff.intervention_pending());
    let mut next_owner = handoff.into_transport();
    write_frame(&mut next_owner, 3, &[]).unwrap();
    let ack = read_frame(&mut next_owner).unwrap().unwrap();
    assert_eq!(&ack.payload[..8], &[3, 0, 0, 3, 0, 0, 0, 4]);
    // This is the next owner's explicit wire acknowledgement. It cannot turn
    // the original Deny into a new request-client Allow or host outcome.
}

#[test]
fn no_body_begin_still_rejects_wire_eos_response_phases_and_other_flags() {
    for (phase, flags) in [
        (3, 4),
        (3, 2),
        (3, 8),
        (3, 16),
        (3, 32),
        (3, 64),
        (3, 128),
        (4, 0),
        (5, 0),
        (6, 0),
        (255, 0),
    ] {
        let mut begin = result(1, 0, flags, b"native-id");
        begin[3] = phase;
        let mut client = RequestClient::new(transport(&[begin]));
        assert_eq!(client.begin(&head(&[])), Err(ClientError::Protocol));
        assert!(matches!(client.handoff(), Err(ClientError::InvalidState)));
    }
}

#[test]
fn disabled_connection_phase_eos_requires_the_same_begin_history_and_allow() {
    let mut begin = result(1, 0, 0, b"native-id");
    begin[3] = 0;
    let mut eos = result(3, 0, 4, b"native-id");
    eos[3] = 0;
    let mut client = RequestClient::new(transport(&[begin.clone(), eos.clone()]));
    assert_eq!(client.begin(&head(&[])), Ok(RequestDecision::Allow));
    assert_eq!(client.end_request(), Ok(RequestDecision::Allow));
    assert!(client.handoff().is_ok());

    for (begin_phase, action, flags) in [(2, 0, 4), (0, 1, 4), (0, 2, 5)] {
        begin[3] = begin_phase;
        let mut reply = result(3, action, flags, b"native-id");
        reply[3] = 0;
        let mut client = RequestClient::new(transport(&[begin.clone(), reply]));
        client.begin(&head(&[])).unwrap();
        assert_eq!(client.end_request(), Err(ClientError::Protocol));
        assert!(matches!(client.handoff(), Err(ClientError::InvalidState)));
    }
}
