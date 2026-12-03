use msconnector_ffi::{Engine, Transaction};
use std::env;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, TcpListener, TcpStream};

const HELLO: u8 = 1;
const DISCONNECT: u8 = 2;
const NOTIFY: u8 = 3;
const AGENT_HELLO: u8 = 101;
const AGENT_DISCONNECT: u8 = 102;
const ACK: u8 = 103;
const FIN: u32 = 1;
const MAX_FRAME_SIZE: u32 = 16384;
const MIN_FRAME_SIZE: u32 = 256;

fn read_exact(stream: &mut TcpStream, len: usize) -> std::io::Result<Vec<u8>> {
    let mut data = vec![0u8; len];
    stream.read_exact(&mut data)?;
    Ok(data)
}

fn read_varint(data: &[u8], pos: &mut usize) -> Option<u64> {
    if *pos >= data.len() {
        return None;
    }
    let first = data[*pos] as u64;
    *pos += 1;
    if first < 240 {
        return Some(first);
    }
    if *pos >= data.len() {
        return None;
    }
    let mut value = first;
    let mut shift = 4u32;
    for _ in 0..9 {
        if *pos >= data.len() {
            return None;
        }
        let next = data[*pos] as u64;
        *pos += 1;
        if shift >= 64 {
            return None;
        }
        if shift == 60 && next > 0x0f {
            return None;
        }
        value = value.checked_add(next << shift)?;
        if next < 128 {
            return Some(value);
        }
        if shift > 57 {
            return None;
        }
        shift += 7;
    }
    None
}

fn read_spop_string<'a>(data: &'a [u8], pos: &mut usize) -> Option<&'a [u8]> {
    let len = usize::try_from(read_varint(data, pos)?).ok()?;
    let end = pos.checked_add(len)?;
    let value = data.get(*pos..end)?;
    *pos = end;
    Some(value)
}

fn skip_typed_data(data: &[u8], pos: &mut usize, type_byte: u8) -> Option<()> {
    match type_byte & 0x0f {
        0 => Some(()),
        2..=5 => {
            read_varint(data, pos)?;
            Some(())
        }
        6 => {
            let end = pos.checked_add(4)?;
            data.get(*pos..end)?;
            *pos = end;
            Some(())
        }
        7 => {
            let end = pos.checked_add(16)?;
            data.get(*pos..end)?;
            *pos = end;
            Some(())
        }
        8 | 9 => {
            read_spop_string(data, pos)?;
            Some(())
        }
        _ => None,
    }
}

fn parse_ip_address(data: &[u8], pos: &mut usize, type_byte: u8) -> Option<IpAddr> {
    match type_byte & 0x0f {
        6 => {
            let end = (*pos).checked_add(4)?;
            let octets: [u8; 4] = data.get(*pos..end)?.try_into().ok()?;
            *pos = end;
            Some(IpAddr::V4(Ipv4Addr::from(octets)))
        }
        7 => {
            let end = (*pos).checked_add(16)?;
            let octets: [u8; 16] = data.get(*pos..end)?.try_into().ok()?;
            *pos = end;
            Some(IpAddr::V6(Ipv6Addr::from(octets)))
        }
        8 => {
            let value = read_spop_string(data, pos)?;
            std::str::from_utf8(value).ok()?.parse().ok()
        }
        _ => None,
    }
}

fn parse_port(data: &[u8], pos: &mut usize, type_byte: u8) -> Option<u16> {
    if !matches!(type_byte & 0x0f, 3 | 4) {
        return None;
    }
    u16::try_from(read_varint(data, pos)?).ok()
}

fn parse_request_args(payload: &[u8]) -> Result<(&[u8], &[u8], IpAddr, u16, IpAddr, u16), ()> {
    const MAX_ARGUMENTS: usize = 256;

    let mut pos = 0;
    let message_name = read_spop_string(payload, &mut pos).ok_or(())?;
    if message_name != b"rust-check" && message_name != b"check-request" {
        return Err(());
    }
    let count = *payload.get(pos).ok_or(())? as usize;
    pos += 1;
    if count > MAX_ARGUMENTS {
        return Err(());
    }

    let mut method = None;
    let mut path = None;
    let mut client_ip = None;
    let mut client_port = None;
    let mut server_ip = None;
    let mut server_port = None;
    for _ in 0..count {
        let name = read_spop_string(payload, &mut pos).ok_or(())?;
        let type_byte = *payload.get(pos).ok_or(())?;
        pos += 1;
        if name == b"method" {
            if type_byte & 0x0f != 8 || method.is_some() {
                return Err(());
            }
            method = Some(read_spop_string(payload, &mut pos).ok_or(())?);
        } else if name == b"path" {
            if type_byte & 0x0f != 8 || path.is_some() {
                return Err(());
            }
            path = Some(read_spop_string(payload, &mut pos).ok_or(())?);
        } else if name == b"src" {
            if client_ip.is_some() {
                return Err(());
            }
            client_ip = Some(parse_ip_address(payload, &mut pos, type_byte).ok_or(())?);
        } else if name == b"src_port" {
            if client_port.is_some() {
                return Err(());
            }
            client_port = Some(parse_port(payload, &mut pos, type_byte).ok_or(())?);
        } else if name == b"dst" {
            if server_ip.is_some() {
                return Err(());
            }
            server_ip = Some(parse_ip_address(payload, &mut pos, type_byte).ok_or(())?);
        } else if name == b"dst_port" {
            if server_port.is_some() {
                return Err(());
            }
            server_port = Some(parse_port(payload, &mut pos, type_byte).ok_or(())?);
        } else {
            skip_typed_data(payload, &mut pos, type_byte).ok_or(())?;
        }
    }

    if pos != payload.len() {
        return Err(());
    }
    match (method, path, client_ip, client_port, server_ip, server_port) {
        (
            Some(method),
            Some(path),
            Some(client_ip),
            Some(client_port),
            Some(server_ip),
            Some(server_port),
        ) => Ok((method, path, client_ip, client_port, server_ip, server_port)),
        _ => Err(()),
    }
}

fn parse_hello_max_frame_size(payload: &[u8]) -> Option<u32> {
    let mut pos = 0;
    let mut peer_max_frame_size = None;
    while pos < payload.len() {
        let name = read_spop_string(payload, &mut pos)?;
        let type_byte = *payload.get(pos)?;
        pos += 1;
        if name == b"max-frame-size" {
            if type_byte & 0x0f != 3 || peer_max_frame_size.is_some() {
                return None;
            }
            let value = u32::try_from(read_varint(payload, &mut pos)?).ok()?;
            if value < MIN_FRAME_SIZE {
                return None;
            }
            peer_max_frame_size = Some(value.min(MAX_FRAME_SIZE));
        } else {
            skip_typed_data(payload, &mut pos, type_byte)?;
        }
    }
    peer_max_frame_size
}

fn append_varint(output: &mut Vec<u8>, mut value: u64) {
    if value < 240 {
        output.push(value as u8);
        return;
    }
    output.push(((value & 0xff) | 240) as u8);
    value = (value - 240) >> 4;
    while value >= 128 {
        output.push(((value & 0xff) | 128) as u8);
        value = (value - 128) >> 7;
    }
    output.push(value as u8);
}

fn append_string(output: &mut Vec<u8>, value: &[u8]) {
    append_varint(output, value.len() as u64);
    output.extend_from_slice(value);
}

fn append_typed_string(output: &mut Vec<u8>, value: &[u8]) {
    output.push(8);
    append_string(output, value);
}

fn append_typed_uint32(output: &mut Vec<u8>, value: u32) {
    output.push(3);
    append_varint(output, value as u64);
}

#[cfg(test)]
fn append_typed_int64(output: &mut Vec<u8>, value: u64) {
    output.push(4);
    append_varint(output, value);
}

fn append_typed_empty_string(output: &mut Vec<u8>) {
    output.push(8);
    append_varint(output, 0);
}

fn append_set_var(output: &mut Vec<u8>, name: &[u8], value: &[u8]) {
    output.push(1);
    output.push(3);
    output.push(2);
    append_string(output, name);
    append_typed_string(output, value);
}

fn build_agent_hello_payload(max_frame_size: u32) -> Vec<u8> {
    let mut payload = Vec::new();
    append_string(&mut payload, b"version");
    append_typed_string(&mut payload, b"2.0");
    append_string(&mut payload, b"max-frame-size");
    append_typed_uint32(&mut payload, max_frame_size);
    append_string(&mut payload, b"capabilities");
    append_typed_empty_string(&mut payload);
    payload
}

fn recv_frame(
    stream: &mut TcpStream,
    max_frame_size: u32,
) -> std::io::Result<(u8, u32, u64, u64, Vec<u8>)> {
    let len = u32::from_be_bytes(read_exact(stream, 4)?.try_into().unwrap());
    if len == 0 || len > max_frame_size {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "invalid SPOP frame size",
        ));
    }
    let data = read_exact(stream, len as usize)?;
    if data.len() < 6 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "short SPOP frame",
        ));
    }
    let frame_type = data[0];
    let flags = u32::from_be_bytes([data[1], data[2], data[3], data[4]]);
    if flags & FIN == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "SPOP frame is not FIN",
        ));
    }
    let mut pos = 5;
    let stream_id = read_varint(&data, &mut pos)
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidData, "bad stream id"))?;
    let frame_id = read_varint(&data, &mut pos)
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidData, "bad frame id"))?;
    Ok((frame_type, flags, stream_id, frame_id, data[pos..].to_vec()))
}

fn send_frame(
    stream: &mut TcpStream,
    frame_type: u8,
    stream_id: u64,
    frame_id: u64,
    payload: &[u8],
) -> std::io::Result<()> {
    let mut data = Vec::new();
    data.push(frame_type);
    data.extend_from_slice(&FIN.to_be_bytes());
    append_varint(&mut data, stream_id);
    append_varint(&mut data, frame_id);
    data.extend_from_slice(payload);
    stream.write_all(&(data.len() as u32).to_be_bytes())?;
    stream.write_all(&data)
}

fn handle(mut stream: TcpStream, engine: &Engine, rules: &msconnector_ffi::Rules) {
    let (frame_type, _, _, _, hello_payload) = match recv_frame(&mut stream, MAX_FRAME_SIZE) {
        Ok(frame) => frame,
        Err(_) => return,
    };
    if frame_type != HELLO {
        let _ = send_frame(&mut stream, AGENT_DISCONNECT, 0, 0, b"");
        return;
    }
    let max_frame_size = match parse_hello_max_frame_size(&hello_payload) {
        Some(size) => size,
        None => {
            let _ = send_frame(&mut stream, AGENT_DISCONNECT, 0, 0, b"");
            return;
        }
    };
    let agent_hello_payload = build_agent_hello_payload(max_frame_size);
    if send_frame(&mut stream, AGENT_HELLO, 0, 0, &agent_hello_payload).is_err() {
        return;
    }

    loop {
        let (frame_type, _, stream_id, frame_id, payload) =
            match recv_frame(&mut stream, max_frame_size) {
                Ok(frame) => frame,
                Err(_) => return,
            };
        if frame_type == DISCONNECT {
            let _ = send_frame(&mut stream, AGENT_DISCONNECT, stream_id, frame_id, b"");
            return;
        }
        if frame_type != NOTIFY {
            continue;
        }
        let (method, path, client_ip, client_port, server_ip, server_port) =
            match parse_request_args(&payload) {
                Ok((method, path, client_ip, client_port, server_ip, server_port)) => {
                    let method = match std::str::from_utf8(method) {
                        Ok(method) => method,
                        Err(_) => {
                            let _ =
                                send_frame(&mut stream, AGENT_DISCONNECT, stream_id, frame_id, b"");
                            return;
                        }
                    };
                    let path = match std::str::from_utf8(path) {
                        Ok(path) => path,
                        Err(_) => {
                            let _ =
                                send_frame(&mut stream, AGENT_DISCONNECT, stream_id, frame_id, b"");
                            return;
                        }
                    };
                    (
                        method,
                        path,
                        client_ip.to_string(),
                        client_port,
                        server_ip.to_string(),
                        server_port,
                    )
                }
                Err(()) => {
                    eprintln!("Rejecting malformed SPOP NOTIFY arguments");
                    let _ = send_frame(&mut stream, AGENT_DISCONNECT, stream_id, frame_id, b"");
                    return;
                }
            };
        let mut transaction = Transaction::new(
            engine,
            rules,
            format!("haproxy-spop-{stream_id}-{frame_id}"),
        );
        let status = match transaction.as_mut() {
            Some(tx) => {
                let connection_result =
                    tx.process_connection(&client_ip, client_port, &server_ip, server_port);
                let uri_result = tx.process_uri(path, method, "1.1");
                let headers_result = tx.process_request_headers();
                if connection_result != 1 || uri_result != 1 || headers_result != 1 {
                    eprintln!("ModSecurity transaction processing failed; denying request");
                    500
                } else {
                    let status = tx.disruptive_status();
                    if status >= 400 {
                        status
                    } else {
                        200
                    }
                }
            }
            None => 500,
        };
        let mut ack_payload = Vec::new();
        append_set_var(
            &mut ack_payload,
            b"action",
            if status >= 400 { b"deny" } else { b"pass" },
        );
        if let Err(error) = send_frame(&mut stream, ACK, stream_id, frame_id, &ack_payload) {
            eprintln!("Failed to send SPOP ACK: {error}");
            return;
        }
    }
}

fn main() -> Result<(), String> {
    let listen = env::var("HAPROXY_SPOP_LISTEN").unwrap_or_else(|_| "127.0.0.1:18100".to_string());
    let rules =
        env::var("MSCONNECTOR_RULES").map_err(|_| "MSCONNECTOR_RULES is required".to_string())?;
    let mut engine =
        Engine::new().ok_or_else(|| "failed to initialize libmodsecurity".to_string())?;
    let rules = engine.load_rules(&rules).map_err(|error| error)?;
    let listener =
        TcpListener::bind(&listen).map_err(|error| format!("failed to bind {listen}: {error}"))?;
    for connection in listener.incoming() {
        if let Ok(stream) = connection {
            handle(stream, &engine, &rules);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_hello_advertises_supported_versions_and_frame_limit() {
        let payload = build_agent_hello_payload(MAX_FRAME_SIZE);
        let mut pos = 0;

        assert_eq!(read_spop_string(&payload, &mut pos), Some(&b"version"[..]));
        assert_eq!(payload.get(pos), Some(&8));
        pos += 1;
        assert_eq!(read_spop_string(&payload, &mut pos), Some(&b"2.0"[..]));

        assert_eq!(
            read_spop_string(&payload, &mut pos),
            Some(&b"max-frame-size"[..])
        );
        assert_eq!(payload.get(pos), Some(&3));
        pos += 1;
        assert_eq!(read_varint(&payload, &mut pos), Some(MAX_FRAME_SIZE as u64));

        assert_eq!(
            read_spop_string(&payload, &mut pos),
            Some(&b"capabilities"[..])
        );
        assert_eq!(payload.get(pos), Some(&8));
        pos += 1;
        assert_eq!(read_spop_string(&payload, &mut pos), Some(&b""[..]));
        assert_eq!(pos, payload.len());
    }

    #[test]
    fn negotiates_frame_size_with_peer_limit() {
        let mut payload = Vec::new();
        append_string(&mut payload, b"max-frame-size");
        append_typed_uint32(&mut payload, 4096);
        assert_eq!(parse_hello_max_frame_size(&payload), Some(4096));

        payload.clear();
        append_string(&mut payload, b"max-frame-size");
        append_typed_uint32(&mut payload, MAX_FRAME_SIZE + 1);
        assert_eq!(parse_hello_max_frame_size(&payload), Some(MAX_FRAME_SIZE));
    }

    #[test]
    fn rejects_too_small_peer_frame_limit() {
        let mut payload = Vec::new();
        append_string(&mut payload, b"max-frame-size");
        append_typed_uint32(&mut payload, MIN_FRAME_SIZE - 1);
        assert_eq!(parse_hello_max_frame_size(&payload), None);
    }

    #[test]
    fn parses_method_path_and_connection_by_argument_name() {
        let mut payload = Vec::new();
        append_string(&mut payload, b"rust-check");
        payload.push(7);
        append_string(&mut payload, b"unrelated");
        append_typed_string(&mut payload, b"/deny");
        append_string(&mut payload, b"method");
        append_typed_string(&mut payload, b"GET");
        append_string(&mut payload, b"path");
        append_typed_string(&mut payload, b"/allowed?q=1");
        append_string(&mut payload, b"src");
        payload.push(6);
        payload.extend_from_slice(&[127, 0, 0, 1]);
        append_string(&mut payload, b"src_port");
        append_typed_int64(&mut payload, 54321);
        append_string(&mut payload, b"dst");
        payload.push(6);
        payload.extend_from_slice(&[192, 0, 2, 10]);
        append_string(&mut payload, b"dst_port");
        append_typed_int64(&mut payload, 8080);

        let (method, path, client_ip, client_port, server_ip, server_port) =
            parse_request_args(&payload).unwrap();
        assert_eq!(method, b"GET");
        assert_eq!(path, b"/allowed?q=1");
        assert_eq!(client_ip, IpAddr::V4(Ipv4Addr::LOCALHOST));
        assert_eq!(client_port, 54321);
        assert_eq!(server_ip, IpAddr::V4(Ipv4Addr::new(192, 0, 2, 10)));
        assert_eq!(server_port, 8080);
    }

    #[test]
    fn parses_ipv6_source_and_server_addresses() {
        let mut payload = Vec::new();
        append_string(&mut payload, b"rust-check");
        payload.push(6);
        append_string(&mut payload, b"method");
        append_typed_string(&mut payload, b"POST");
        append_string(&mut payload, b"path");
        append_typed_string(&mut payload, b"/");
        append_string(&mut payload, b"src");
        payload.push(7);
        payload.extend_from_slice(&Ipv6Addr::LOCALHOST.octets());
        append_string(&mut payload, b"src_port");
        append_typed_int64(&mut payload, 12345);
        append_string(&mut payload, b"dst");
        payload.push(7);
        payload.extend_from_slice(&Ipv6Addr::LOCALHOST.octets());
        append_string(&mut payload, b"dst_port");
        append_typed_int64(&mut payload, 443);

        assert_eq!(
            parse_request_args(&payload).unwrap(),
            (
                &b"POST"[..],
                &b"/"[..],
                IpAddr::V6(Ipv6Addr::LOCALHOST),
                12345,
                IpAddr::V6(Ipv6Addr::LOCALHOST),
                443,
            )
        );
    }

    #[test]
    fn rejects_invalid_source_address() {
        let mut payload = Vec::new();
        append_string(&mut payload, b"rust-check");
        payload.push(2);
        append_string(&mut payload, b"path");
        append_typed_string(&mut payload, b"/");
        append_string(&mut payload, b"src");
        append_typed_string(&mut payload, b"not-an-ip");

        assert_eq!(parse_request_args(&payload), Err(()));
    }

    #[test]
    fn rejects_truncated_path_value() {
        let mut payload = Vec::new();
        append_string(&mut payload, b"rust-check");
        payload.push(2);
        append_string(&mut payload, b"path");
        payload.push(8);
        append_varint(&mut payload, 3);
        payload.extend_from_slice(b"/x");
        append_string(&mut payload, b"src");
        payload.push(6);
        payload.extend_from_slice(&[127, 0, 0, 1]);

        assert_eq!(parse_request_args(&payload), Err(()));
    }

    #[test]
    fn rejects_duplicate_path_arguments() {
        let mut payload = Vec::new();
        append_string(&mut payload, b"rust-check");
        payload.push(3);
        append_string(&mut payload, b"path");
        append_typed_string(&mut payload, b"/first");
        append_string(&mut payload, b"path");
        append_typed_string(&mut payload, b"/second");
        append_string(&mut payload, b"src");
        payload.push(6);
        payload.extend_from_slice(&[127, 0, 0, 1]);

        assert_eq!(parse_request_args(&payload), Err(()));
    }
}
