use super::{
    decoder::{decode, Backend, State},
    ranges::{clamp_range, inspect_file},
    Fault,
};
use std::io;

#[derive(Default)]
struct Peer {
    entity: Vec<Vec<u8>>,
    wire: Vec<u8>,
    eos: usize,
    clears: usize,
    fail_body: bool,
    trailers: Vec<u8>,
}
impl Backend for Peer {
    fn entity(&mut self, data: &[u8]) -> Result<(), Fault> {
        if self.fail_body {
            return Err(Fault::Handled);
        }
        if !data.is_empty() {
            self.entity.push(data.to_vec());
        }
        Ok(())
    }
    fn payload(&mut self, data: &[u8]) -> Result<(), Fault> {
        self.entity(data)?;
        self.wire.extend_from_slice(data);
        Ok(())
    }
    fn framing(&mut self, data: &[u8], _whole: bool) -> Result<(), Fault> {
        self.wire.extend_from_slice(data);
        Ok(())
    }
    fn clear_input(&mut self) {
        self.clears += 1;
    }
    fn commit(&mut self, _state: &State) -> Result<(), Fault> {
        Ok(())
    }
    fn trailers(&mut self, header: &mut Vec<u8>, input: &[u8], out: bool) -> Result<i32, Fault> {
        if header.is_empty() {
            header.extend_from_slice(b"0\r\n");
        }
        header.extend_from_slice(input);
        self.trailers.extend_from_slice(input);
        if let Some(end) = header.windows(4).position(|s| s == b"\r\n\r\n") {
            if end + 4 != header.len() {
                return Err(Fault::Wire);
            }
            if out {
                let first = header.iter().position(|b| *b == b'\n').unwrap() + 1;
                self.wire.extend_from_slice(&header[first..]);
            }
            Ok(200)
        } else {
            Ok(0)
        }
    }
    fn close_entity(&mut self) -> Result<(), Fault> {
        self.eos += 1;
        Ok(())
    }
}

#[test]
fn chunked_passthrough_keeps_wire_and_inspects_only_entity_ranges() {
    let mut state = State::default();
    let mut peer = Peer::default();
    decode(&mut state, b"4\r\nab", true, 200, &mut peer).unwrap();
    decode(&mut state, b"cd\r\n0\r\n\r\n", true, 200, &mut peer).unwrap();
    assert_eq!(peer.entity, vec![b"ab".to_vec(), b"cd".to_vec()]);
    assert_eq!(peer.wire, b"4\r\nabcd\r\n0\r\n\r\n");
    assert_eq!(peer.eos, 1);
}
#[test]
fn decoded_mode_forwards_plain_entity_without_transfer_bytes() {
    let mut state = State::default();
    let mut peer = Peer::default();
    decode(
        &mut state,
        b"2\r\nab\r\n1\r\nc\r\n0\r\n\r\n",
        false,
        200,
        &mut peer,
    )
    .unwrap();
    assert_eq!(peer.wire, b"abc");
    assert_eq!(peer.entity.concat(), b"abc");
    assert_eq!(peer.eos, 1);
}
#[test]
fn fragmented_extensions_and_trailers_are_metadata_not_body() {
    let mut state = State::default();
    let mut peer = Peer::default();
    decode(&mut state, b"2;tag=", true, 200, &mut peer).unwrap();
    decode(
        &mut state,
        b"x\r\nab\r\n0\r\nX-End: y",
        true,
        200,
        &mut peer,
    )
    .unwrap();
    assert_eq!(peer.eos, 0);
    decode(&mut state, b"es\r\n\r\n", true, 200, &mut peer).unwrap();
    assert_eq!(peer.entity.concat(), b"ab");
    assert_eq!(peer.eos, 1);
    assert_eq!(peer.wire, b"2;tag=x\r\nab\r\n0\r\nX-End: yes\r\n\r\n");
}
#[test]
fn invalid_data_suffix_has_no_normal_eos() {
    let mut state = State::default();
    let mut peer = Peer::default();
    assert_eq!(
        decode(&mut state, b"1\r\naX\n", false, 200, &mut peer),
        Err(Fault::Wire)
    );
    assert_eq!(peer.eos, 0);
    assert_eq!(state.done, 0);
}
#[test]
fn callback_denial_stops_output_before_original_data_append() {
    let mut state = State::default();
    let mut peer = Peer {
        fail_body: true,
        ..Peer::default()
    };
    assert_eq!(
        decode(&mut state, b"1\r\nx\r\n0\r\n\r\n", true, 200, &mut peer),
        Err(Fault::Handled)
    );
    assert!(peer.wire.is_empty());
    assert_eq!(peer.eos, 0);
}
#[test]
fn complete_decoder_refuses_extra_call_instead_of_duplicate_eos() {
    let mut state = State::default();
    let mut peer = Peer::default();
    decode(&mut state, b"0\r\n\r\n", true, 200, &mut peer).unwrap();
    assert_eq!(
        decode(&mut state, b"x", true, 200, &mut peer),
        Err(Fault::Wire)
    );
    assert_eq!(peer.eos, 1);
}
#[test]
fn partial_header_bound_and_chunk_size_overflow_are_preserved() {
    let mut state = State::default();
    let mut peer = Peer::default();
    assert_eq!(
        decode(&mut state, &vec![b'1'; 1024], false, 200, &mut peer),
        Err(Fault::HeaderLong)
    );
    let mut state = State::default();
    assert_eq!(
        decode(&mut state, b"ffffffffffffffff\r\n", false, 200, &mut peer),
        Err(Fault::Overflow)
    );
}
#[test]
fn split_data_crlf_is_not_exposed_as_entity() {
    let mut state = State::default();
    let mut peer = Peer::default();
    decode(&mut state, b"1\r\na\r", true, 200, &mut peer).unwrap();
    decode(&mut state, b"\n0\r\n\r\n", true, 200, &mut peer).unwrap();
    assert_eq!(peer.entity.concat(), b"a");
    assert_eq!(peer.eos, 1);
}
#[test]
fn file_ranges_retry_interruptions_and_keep_exact_offsets() {
    let mut calls = Vec::new();
    let mut interrupted = true;
    let mut data = Vec::new();
    inspect_file(
        2,
        5,
        |at, out| {
            calls.push(at);
            if interrupted {
                interrupted = false;
                return Err(io::Error::from(io::ErrorKind::Interrupted));
            }
            let source = b"0123456789";
            let n = out.len().min(2);
            out[..n].copy_from_slice(&source[at as usize..at as usize + n]);
            Ok(n)
        },
        |bytes| {
            data.extend_from_slice(bytes);
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(data, b"23456");
    assert_eq!(calls, vec![2, 2, 4, 6]);
}
#[test]
fn file_short_read_is_failure_and_never_fabricates_padding() {
    let mut data = Vec::new();
    let mut once = true;
    assert_eq!(
        inspect_file(
            0,
            3,
            |_, out| {
                if once {
                    once = false;
                    out[0] = b'a';
                    Ok(1)
                } else {
                    Ok(0)
                }
            },
            |bytes| {
                data.extend_from_slice(bytes);
                Ok(())
            }
        ),
        Err(Fault::Io)
    );
    assert_eq!(data, b"a");
}
#[test]
fn stat_range_clamps_to_real_end_without_reading_past_file() {
    assert_eq!(clamp_range(10, 8, 7).unwrap(), 2);
    assert_eq!(clamp_range(10, 12, 3).unwrap(), 0);
    assert_eq!(clamp_range(10, -1, 3), Err(Fault::Range));
}
#[test]
fn file_callback_failure_prevents_further_reads() {
    let mut reads = 0;
    assert_eq!(
        inspect_file(
            0,
            3,
            |_, out| {
                reads += 1;
                out[0] = b'x';
                Ok(1)
            },
            |_| Err(Fault::Handled)
        ),
        Err(Fault::Handled)
    );
    assert_eq!(reads, 1);
}
