// SPDX-License-Identifier: BSD-3-Clause
// State-machine port of lighttpd 1.4.85 src/http_chunk.c.
// Copyright (c) 2019 Glenn Strauss <gstrauss()gluelogic.com>
// The original external trailer validator/framer remains the native callee.
use super::Fault;

#[derive(Clone, Debug, Default)]
pub struct State {
    /// Original gw_dechunk.b contents, excluding the terminating NUL.
    pub header: Vec<u8>,
    /// Remaining chunk entity octets plus the data-ending CRLF.
    pub chunked: i64,
    /// Original HTTP status at terminal completion, zero while incomplete.
    pub done: i32,
}

pub trait Backend {
    fn entity(&mut self, data: &[u8]) -> Result<(), Fault>;
    fn payload(&mut self, data: &[u8]) -> Result<(), Fault>;
    fn framing(&mut self, data: &[u8], whole: bool) -> Result<(), Fault>;
    fn clear_input(&mut self);
    fn commit(&mut self, state: &State) -> Result<(), Fault>;
    /// Native backend calls the original trailer validation/forwarding helper.
    fn trailers(&mut self, header: &mut Vec<u8>, input: &[u8], out: bool) -> Result<i32, Fault>;
    fn close_entity(&mut self) -> Result<(), Fault>;
}

fn hex(byte: u8) -> Option<i64> {
    match byte {
        b'0'..=b'9' => Some((byte - b'0') as i64),
        b'a'..=b'f' => Some((byte - b'a' + 10) as i64),
        b'A'..=b'F' => Some((byte - b'A' + 10) as i64),
        _ => None,
    }
}

fn header_size(line: &[u8], buffered: bool) -> Result<i64, Fault> {
    let mut index = 0;
    let mut size = 0i64;
    while let Some(value) = line.get(index).copied().and_then(hex) {
        // Same pre-shift off_t bound as the selected 64-bit external SDK.
        if size > (1i64 << 59) - 3 {
            return Err(Fault::Overflow);
        }
        size = (size << 4) | value;
        index += 1;
    }
    // Keep the selected source's fast-line vs accumulated-header distinction.
    if (buffered && index == 0) || line.len() < 2 || !line.ends_with(b"\r\n") {
        return Err(Fault::HeaderChars);
    }
    let last = line.len() - 2;
    if index != last {
        while matches!(line.get(index), Some(b' ' | b'\t')) {
            index += 1;
        }
        if index != last
            && (line.get(index) != Some(&b';')
                || line[index + 1..].iter().position(|b| *b == b'\r') != Some(last - index - 1))
        {
            return Err(Fault::HeaderChars);
        }
    }
    Ok(size)
}

/// Parse actual backend transfer bytes; notify only the decoded entity ranges.
/// In encoded output mode the original wire, including extensions, is forwarded.
pub fn decode(
    state: &mut State,
    input: &[u8],
    output_chunked: bool,
    status: i32,
    backend: &mut impl Backend,
) -> Result<(), Fault> {
    if state.done != 0 || state.chunked < 0 {
        return Err(Fault::Wire);
    }
    let mut te = state.chunked;
    let mut at = 0;
    let mut input_cleared = false;
    while at < input.len() {
        if te == 0 {
            let buffered = !state.header.is_empty();
            let (line, suffix) = if !buffered {
                let Some(lf) = input[at..].iter().position(|b| *b == b'\n') else {
                    if input.len() - at >= 1024 {
                        return Err(Fault::HeaderLong);
                    }
                    state.header.extend_from_slice(&input[at..]);
                    break;
                };
                if lf == 0 {
                    return Err(Fault::HeaderChars);
                }
                let start = at;
                at += lf + 1;
                (input[start..at].to_vec(), input[at..].starts_with(b"\r\n"))
            } else {
                // Original strchr stops at NUL; incoming memchr does not.
                let before_nul = state
                    .header
                    .iter()
                    .position(|b| *b == 0)
                    .unwrap_or(state.header.len());
                let old_lf = state.header[..before_nul].iter().position(|b| *b == b'\n');
                let end = if let Some(lf) = old_lf {
                    lf + 1
                } else {
                    let lf = input[at..].iter().position(|b| *b == b'\n');
                    let take = lf.map_or(input.len() - at, |n| n + 1);
                    if state.header.len() > 1024 || take > 1024 - state.header.len() {
                        return Err(Fault::HeaderLong);
                    }
                    state.header.extend_from_slice(&input[at..at + take]);
                    if lf.is_none() {
                        break;
                    }
                    at += take;
                    state.header.len()
                };
                (
                    state.header[..end].to_vec(),
                    state.header[end..].starts_with(b"\r\n"),
                )
            };
            te = header_size(&line, buffered)?;
            if te == 0 {
                if input.len() - at >= 2 && suffix {
                    if input.len() - at != 2 {
                        return Err(Fault::Wire);
                    }
                    state.header.clear();
                    state.done = status;
                    break;
                }
                if output_chunked && at != 0 {
                    backend.framing(&input[..at], false)?;
                }
                backend.clear_input();
                input_cleared = true;
                state.done = backend.trailers(&mut state.header, &input[at..], output_chunked)?;
                break;
            }
            te += 2;
            state.header.clear();
            if at == input.len() {
                break;
            }
        }
        if te >= 2 {
            let size = (te - 2).min((input.len() - at) as i64) as usize;
            if size != 0 {
                if output_chunked {
                    backend.entity(&input[at..at + size])?;
                } else {
                    backend.payload(&input[at..at + size])?;
                }
            }
            at += size;
            te -= size as i64;
            if te == 2 {
                match input.len() - at {
                    0 => (),
                    1 if input[at] == b'\r' => {
                        te = 1;
                        break;
                    }
                    1 => return Err(Fault::Wire),
                    _ if input[at..].starts_with(b"\r\n") => {
                        at += 2;
                        te = 0;
                    }
                    _ => return Err(Fault::Wire),
                }
            }
        } else if te == 1 {
            if input[at] != b'\n' {
                return Err(Fault::Wire);
            }
            at += 1;
            te = 0;
        }
    }
    state.chunked = te;
    backend.commit(state)?;
    if output_chunked {
        if !input_cleared {
            backend.framing(input, true)?;
        }
    } else {
        backend.clear_input();
    }
    if state.done != 0 {
        backend.close_entity()?;
    }
    Ok(())
}
