use std::io::{BufRead, Write};

use super::*;

pub(super) fn handshake(
    reader: &mut impl BufRead,
    writer: &mut impl Write,
    allowed_origins: &[String],
    token: Option<&str>,
) -> Result<(), RemoteError> {
    let mut key = None;
    let mut origin = None;
    let mut authorization = None;
    let mut upgrade = false;
    let mut connection = false;
    let mut websocket_version = false;
    let mut host_header = false;
    let mut used = 0u64;
    let mut lines = 0usize;
    let started = std::time::Instant::now();
    loop {
        // The per-read timeout alone allowed a slow client to spend it on every header.
        if started.elapsed() > HANDSHAKE_TIMEOUT {
            return reject(writer, "408 Request Timeout", "the handshake took too long");
        }
        if lines >= MAX_HEADER_LINES {
            return reject(
                writer,
                "431 Request Header Fields Too Large",
                "too many handshake headers",
            );
        }
        let mut line = String::new();
        let remaining = MAX_HANDSHAKE_BYTES.saturating_sub(used);
        let read = reader.by_ref().take(remaining).read_line(&mut line).map_err(io)?;
        if read == 0 {
            return Err(RemoteError::WebSocket("the handshake ended early".to_owned()));
        }
        used += read as u64;
        if !line.ends_with('\n') {
            return reject(
                writer,
                "431 Request Header Fields Too Large",
                "handshake headers are too large",
            );
        }
        lines += 1;
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            break;
        }
        if lines == 1 {
            if line != "GET / HTTP/1.1" {
                return reject(writer, "400 Bad Request", "the WebSocket request line is invalid");
            }
            continue;
        }
        let Some((name, value)) = line.split_once(':') else {
            return reject(writer, "400 Bad Request", "malformed handshake header");
        };
        let value = value.trim().to_owned();
        if name.eq_ignore_ascii_case("Sec-WebSocket-Key") {
            if key.is_some() {
                return reject(writer, "400 Bad Request", "duplicate Sec-WebSocket-Key");
            }
            key = Some(value);
        } else if name.eq_ignore_ascii_case("Origin") {
            if origin.is_some() {
                return reject(writer, "400 Bad Request", "duplicate Origin");
            }
            origin = Some(value);
        } else if name.eq_ignore_ascii_case("Authorization") {
            if authorization.is_some() {
                return reject(writer, "400 Bad Request", "duplicate Authorization");
            }
            authorization = Some(value);
        } else if name.eq_ignore_ascii_case("Upgrade") {
            upgrade = value.eq_ignore_ascii_case("websocket");
        } else if name.eq_ignore_ascii_case("Connection") {
            connection = value.split(',').any(|part| part.trim().eq_ignore_ascii_case("upgrade"));
        } else if name.eq_ignore_ascii_case("Sec-WebSocket-Version") {
            websocket_version = value == "13";
        } else if name.eq_ignore_ascii_case("Host") {
            host_header = !value.is_empty();
        }
    }
    if !upgrade || !connection || !websocket_version || !host_header {
        return reject(
            writer,
            "400 Bad Request",
            "the WebSocket handshake headers are incomplete",
        );
    }
    if let Some(origin) = &origin {
        if origin.eq_ignore_ascii_case("null") && !allowed_origins.iter().any(|allowed| allowed == "null") {
            return reject(writer, "403 Forbidden", "the null origin is not allowed");
        }
        if !allowed_origins
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(origin))
        {
            return reject(writer, "403 Forbidden", "origin is not allowed");
        }
    }
    if let Some(expected) = token {
        let Some(supplied) = authorization.as_deref().and_then(|value| value.strip_prefix("Bearer ")) else {
            return reject(writer, "401 Unauthorized", "a bearer token is required");
        };
        if !constant_time_eq(supplied.as_bytes(), expected.as_bytes()) {
            return reject(writer, "401 Unauthorized", "the bearer token is invalid");
        }
    }
    let key = key.ok_or_else(|| RemoteError::WebSocket("missing Sec-WebSocket-Key".to_owned()))?;
    let mut hasher = Sha1::new();
    hasher.update(key.as_bytes());
    hasher.update(b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    let accept = STANDARD.encode(hasher.finalize());
    write!(
        writer,
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
    )
    .and_then(|()| writer.flush())
    .map_err(io)
}

fn reject(writer: &mut impl Write, status: &str, reason: &str) -> Result<(), RemoteError> {
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reason}",
        reason.len()
    );
    writer
        .write_all(response.as_bytes())
        .and_then(|()| writer.flush())
        .map_err(io)?;
    Err(RemoteError::WebSocket(reason.to_owned()))
}
