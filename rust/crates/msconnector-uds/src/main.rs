use msconnector_ffi::{Engine, Transaction};
use std::env;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

const MAGIC: &[u8; 4] = b"MSE1";
const VERSION: u8 = 1;
const BEGIN: u8 = 1;
const REQUEST_CHUNK: u8 = 2;
const REQUEST_EOS: u8 = 3;
const RESPONSE_HEADERS: u8 = 4;
const RESPONSE_CHUNK: u8 = 5;
const RESPONSE_EOS: u8 = 6;
const FINISH: u8 = 8;
const DESTROY: u8 = 9;
const RESULT: u8 = 128;

static NEXT_TRANSACTION_ID: AtomicU64 = AtomicU64::new(1);

fn read_exact(stream: &mut UnixStream, len: usize) -> std::io::Result<Vec<u8>> {
    let mut bytes = vec![0u8; len];
    stream.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn read_frame(stream: &mut UnixStream) -> std::io::Result<(u8, Vec<u8>)> {
    let header = read_exact(stream, 12)?;
    if &header[0..4] != MAGIC || header[4] != VERSION {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "invalid MSE1 frame",
        ));
    }
    let flags = u16::from_be_bytes([header[6], header[7]]);
    if flags != 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "reserved flags",
        ));
    }
    let len = u32::from_be_bytes([header[8], header[9], header[10], header[11]]) as usize;
    if len > 65_536 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "frame too large",
        ));
    }
    Ok((header[5], read_exact(stream, len)?))
}

fn write_frame(stream: &mut UnixStream, opcode: u8, payload: &[u8]) -> std::io::Result<()> {
    let mut header = vec![0u8; 12];
    header[0..4].copy_from_slice(MAGIC);
    header[4] = VERSION;
    header[5] = opcode;
    header[8..12].copy_from_slice(&(payload.len() as u32).to_be_bytes());
    stream.write_all(&header)?;
    stream.write_all(payload)
}

fn read_u16(payload: &[u8], offset: &mut usize) -> Option<u16> {
    if *offset + 2 > payload.len() {
        return None;
    }
    let value = u16::from_be_bytes([payload[*offset], payload[*offset + 1]]);
    *offset += 2;
    Some(value)
}

fn read_text(payload: &[u8], offset: &mut usize) -> Option<String> {
    let len = read_u16(payload, offset)? as usize;
    if *offset + len > payload.len() {
        return None;
    }
    let text = String::from_utf8(payload[*offset..*offset + len].to_vec()).ok()?;
    *offset += len;
    Some(text)
}

fn parse_begin(
    payload: &[u8],
) -> Option<(
    String,
    String,
    String,
    String,
    u16,
    String,
    u16,
    Vec<(String, String)>,
)> {
    let mut offset = 0;
    let method = read_text(payload, &mut offset)?;
    let uri = read_text(payload, &mut offset)?;
    let http_version = read_text(payload, &mut offset)?;
    let _hostname = read_text(payload, &mut offset)?;
    let client_address = read_text(payload, &mut offset)?;
    let client_port = read_u16(payload, &mut offset)?;
    let server_address = read_text(payload, &mut offset)?;
    let server_port = read_u16(payload, &mut offset)?;
    let _host_request_id = read_text(payload, &mut offset)?;
    let header_count = read_u16(payload, &mut offset)? as usize;
    if header_count > 128 {
        return None;
    }
    let mut headers = Vec::with_capacity(header_count);
    for _ in 0..header_count {
        let name = read_text(payload, &mut offset)?;
        let value = read_text(payload, &mut offset)?;
        headers.push((name, value));
    }
    if offset != payload.len() {
        return None;
    }
    Some((
        method,
        uri,
        http_version,
        client_address,
        client_port,
        server_address,
        server_port,
        headers,
    ))
}

fn parse_response_headers(payload: &[u8]) -> Option<(u16, Vec<(String, String)>)> {
    let mut offset = 0;
    let status = read_u16(payload, &mut offset)?;
    if !(100..=599).contains(&status) {
        return None;
    }
    let _http_version = read_text(payload, &mut offset)?;
    let header_count = read_u16(payload, &mut offset)? as usize;
    if header_count > 128 {
        return None;
    }
    let mut headers = Vec::with_capacity(header_count);
    for _ in 0..header_count {
        let name = read_text(payload, &mut offset)?;
        let value = read_text(payload, &mut offset)?;
        headers.push((name, value));
    }
    if offset != payload.len() {
        return None;
    }
    Some((status, headers))
}

fn result_payload(status: u16, action: u8, phase: u8, flags: u16) -> Vec<u8> {
    let mut payload = vec![0u8; 14];
    payload[0] = RESULT;
    payload[1] = 0;
    payload[2] = action;
    payload[3] = phase;
    payload[4..6].copy_from_slice(&status.to_be_bytes());
    payload[6..8].copy_from_slice(&flags.to_be_bytes());
    payload
}

#[cfg(test)]
mod tests {
    use super::*;

    fn append_text(payload: &mut Vec<u8>, value: &str) {
        payload.extend_from_slice(&(value.len() as u16).to_be_bytes());
        payload.extend_from_slice(value.as_bytes());
    }

    fn begin_payload(header_count: u16) -> Vec<u8> {
        let mut payload = Vec::new();
        append_text(&mut payload, "POST");
        append_text(&mut payload, "/inspect");
        append_text(&mut payload, "HTTP/1.1");
        append_text(&mut payload, "example.test");
        append_text(&mut payload, "192.0.2.15");
        payload.extend_from_slice(&54321u16.to_be_bytes());
        append_text(&mut payload, "198.51.100.20");
        payload.extend_from_slice(&8443u16.to_be_bytes());
        append_text(&mut payload, "host-request-1");
        payload.extend_from_slice(&header_count.to_be_bytes());
        payload
    }

    #[test]
    fn begin_parser_preserves_method_and_both_host_endpoints() {
        let mut payload = begin_payload(1);
        append_text(&mut payload, "x-test");
        append_text(&mut payload, "value");

        let parsed = parse_begin(&payload).unwrap();
        assert_eq!(parsed.0, "POST");
        assert_eq!(parsed.1, "/inspect");
        assert_eq!(parsed.2, "HTTP/1.1");
        assert_eq!(parsed.3, "192.0.2.15");
        assert_eq!(parsed.4, 54321);
        assert_eq!(parsed.5, "198.51.100.20");
        assert_eq!(parsed.6, 8443);
        assert_eq!(parsed.7, vec![("x-test".to_owned(), "value".to_owned())]);
    }

    #[test]
    fn begin_parser_rejects_trailing_bytes_and_excess_headers() {
        let mut trailing = begin_payload(0);
        trailing.push(0);
        assert!(parse_begin(&trailing).is_none());

        let excessive_headers = begin_payload(129);
        assert!(parse_begin(&excessive_headers).is_none());
    }

    #[test]
    fn response_header_parser_rejects_invalid_status_and_trailing_bytes() {
        let mut payload = 99u16.to_be_bytes().to_vec();
        append_text(&mut payload, "HTTP/1.1");
        payload.extend_from_slice(&0u16.to_be_bytes());
        assert!(parse_response_headers(&payload).is_none());

        payload[0..2].copy_from_slice(&200u16.to_be_bytes());
        payload.push(0);
        assert!(parse_response_headers(&payload).is_none());
    }
}

fn handle_connection(mut stream: UnixStream, engine: &Engine, rules: &msconnector_ffi::Rules) {
    let mut transaction: Option<Transaction> = None;
    let mut begun = false;
    loop {
        let (opcode, payload) = match read_frame(&mut stream) {
            Ok(frame) => frame,
            Err(_) => break,
        };
        match opcode {
            BEGIN if !begun => {
                let Some((
                    method,
                    uri,
                    http_version,
                    client_address,
                    client_port,
                    server_address,
                    server_port,
                    headers,
                )) = parse_begin(&payload)
                else {
                    let _ = write_frame(&mut stream, RESULT, &result_payload(400, 2, 1, 0));
                    break;
                };
                let id = format!(
                    "traefik-{}-{}",
                    std::process::id(),
                    NEXT_TRANSACTION_ID.fetch_add(1, Ordering::Relaxed)
                );
                let Some(mut tx) = Transaction::new(engine, rules, id) else {
                    let _ = write_frame(&mut stream, RESULT, &result_payload(500, 2, 1, 0));
                    break;
                };
                let processing_succeeded = tx.process_connection(
                    &client_address,
                    client_port,
                    &server_address,
                    server_port,
                ) == 1
                    && tx.process_uri(&uri, &method, &http_version) == 1
                    && headers
                        .into_iter()
                        .all(|(name, value)| tx.add_request_header(&name, &value) == 1)
                    && tx.process_request_headers() == 1;
                if !processing_succeeded {
                    let _ = write_frame(&mut stream, RESULT, &result_payload(500, 2, 1, 0));
                    break;
                }
                let disruptive = tx.disruptive_status();
                begun = true;
                transaction = Some(tx);
                let action = if disruptive >= 400 { 2 } else { 0 };
                let status = if disruptive >= 100 { disruptive } else { 200 };
                let _ = write_frame(&mut stream, RESULT, &result_payload(status, action, 1, 0));
            }
            REQUEST_CHUNK => {
                let Some(tx) = transaction.as_mut() else {
                    let _ = write_frame(&mut stream, RESULT, &result_payload(400, 2, 2, 0));
                    break;
                };
                if tx.append_request_body(&payload) != 1 {
                    let _ = write_frame(&mut stream, RESULT, &result_payload(500, 2, 2, 0));
                    break;
                }
                let disruptive = tx.disruptive_status();
                let action = if disruptive >= 400 { 2 } else { 0 };
                let status = if disruptive >= 100 { disruptive } else { 200 };
                let _ = write_frame(&mut stream, RESULT, &result_payload(status, action, 2, 0));
            }
            REQUEST_EOS => {
                let Some(tx) = transaction.as_mut() else {
                    let _ = write_frame(&mut stream, RESULT, &result_payload(400, 2, 2, 0));
                    break;
                };
                if tx.finish_request_body() != 1 {
                    let _ = write_frame(&mut stream, RESULT, &result_payload(500, 2, 2, 0));
                    break;
                }
                let disruptive = tx.disruptive_status();
                let action = if disruptive >= 400 { 2 } else { 0 };
                let status = if disruptive >= 100 { disruptive } else { 200 };
                let _ = write_frame(
                    &mut stream,
                    RESULT,
                    &result_payload(status, action, 2, 1 << 2),
                );
            }
            RESPONSE_HEADERS => {
                let Some((status, headers)) = parse_response_headers(&payload) else {
                    let _ = write_frame(&mut stream, RESULT, &result_payload(400, 2, 3, 0));
                    break;
                };
                let Some(tx) = transaction.as_mut() else {
                    let _ = write_frame(&mut stream, RESULT, &result_payload(400, 2, 3, 0));
                    break;
                };
                let headers_succeeded = headers
                    .into_iter()
                    .all(|(name, value)| tx.add_response_header(&name, &value) == 1);
                let result = if headers_succeeded {
                    tx.process_response_headers(status)
                } else {
                    -1
                };
                if result != 1 {
                    let _ = write_frame(&mut stream, RESULT, &result_payload(500, 2, 3, 0));
                    break;
                }
                let disruptive = tx.disruptive_status();
                let action = if disruptive >= 400 { 2 } else { 0 };
                let status = if disruptive >= 100 {
                    disruptive
                } else {
                    status
                };
                let _ = write_frame(
                    &mut stream,
                    RESULT,
                    &result_payload(status, action, 3, 1 << 3),
                );
            }
            RESPONSE_CHUNK => {
                let Some(tx) = transaction.as_mut() else {
                    let _ = write_frame(&mut stream, RESULT, &result_payload(400, 2, 4, 0));
                    break;
                };
                if tx.append_response_body(&payload) != 1 {
                    let _ = write_frame(&mut stream, RESULT, &result_payload(500, 2, 4, 0));
                    break;
                }
                let disruptive = tx.disruptive_status();
                let action = if disruptive >= 400 { 2 } else { 0 };
                let status = if disruptive >= 100 { disruptive } else { 200 };
                let _ = write_frame(
                    &mut stream,
                    RESULT,
                    &result_payload(status, action, 4, 1 << 4),
                );
            }
            RESPONSE_EOS => {
                let Some(tx) = transaction.as_mut() else {
                    let _ = write_frame(&mut stream, RESULT, &result_payload(400, 2, 4, 0));
                    break;
                };
                if tx.finish_response_body() != 1 {
                    let _ = write_frame(&mut stream, RESULT, &result_payload(500, 2, 4, 0));
                    break;
                }
                let disruptive = tx.disruptive_status();
                let action = if disruptive >= 400 { 2 } else { 0 };
                let status = if disruptive >= 100 { disruptive } else { 200 };
                let _ = write_frame(
                    &mut stream,
                    RESULT,
                    &result_payload(status, action, 4, 1 << 4),
                );
            }
            FINISH => {
                let Some(tx) = transaction.as_mut() else {
                    let _ = write_frame(&mut stream, RESULT, &result_payload(400, 2, 4, 0));
                    break;
                };
                if tx.process_logging() != 1 {
                    let _ = write_frame(&mut stream, RESULT, &result_payload(500, 2, 4, 0));
                    break;
                }
                let _ = write_frame(&mut stream, RESULT, &result_payload(200, 0, 4, 1 << 5));
            }
            DESTROY => {
                let _ = write_frame(&mut stream, RESULT, &result_payload(200, 0, 4, 1 << 6));
                break;
            }
            _ => break,
        }
    }
}

fn main() -> Result<(), String> {
    let socket_path = env::var("TRAEFIK_ENGINE_SOCKET")
        .unwrap_or_else(|_| "/var/tmp/codex/git/traefik-engine.sock".to_string());
    let rules_path =
        env::var("MSCONNECTOR_RULES").map_err(|_| "MSCONNECTOR_RULES is required".to_string())?;
    let mut engine =
        Engine::new().ok_or_else(|| "failed to initialize libmodsecurity".to_string())?;
    let rules = engine.load_rules(&rules_path).map_err(|error| error)?;
    let path = Path::new(&socket_path);
    if path.exists() {
        fs::remove_file(path).map_err(|error| format!("failed to remove stale socket: {error}"))?;
    }
    let listener =
        UnixListener::bind(path).map_err(|error| format!("failed to bind UDS: {error}"))?;

    for connection in listener.incoming() {
        match connection {
            Ok(stream) => handle_connection(stream, &engine, &rules),
            Err(error) => eprintln!("accept failed: {error}"),
        }
    }
    Ok(())
}
