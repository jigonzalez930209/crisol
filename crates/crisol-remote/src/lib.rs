//! The remote UI server.
//!
//! A [`Host`] runs on the server; a browser renders the spec with the wasm host. Messages
//! are the versioned [`crisol_host::Message`] values inside binary WebSocket
//! frames, each prefixed with a four-byte big-endian length. The default bind address is
//! `127.0.0.1`; put authentication and TLS in front of it when exposing it.

use std::io::{BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use crisol_host::{Host, HostError, Message, PROTOCOL_VERSION, Request, Response, write_frame};
use sha1::{Digest, Sha1};

/// A command callback: the server holds the host lock while it runs.
pub type CommandHandler = Arc<dyn Fn(&mut Host, &str) + Send + Sync>;

/// A remote server with a bound listener.
pub struct RemoteServer {
    listener: TcpListener,
    host: Arc<Mutex<Host>>,
    handler: CommandHandler,
    allowed_origins: Vec<String>,
    token: Option<Arc<String>>,
}

/// Most connections served at once. Further sockets are refused instead of spawning an
/// unbounded number of threads.
const MAX_CONNECTIONS: usize = 32;

/// Most bytes and lines read before the WebSocket upgrade is complete.
const MAX_HANDSHAKE_BYTES: u64 = 8 * 1024;
const MAX_HEADER_LINES: usize = 64;

/// Time a client has to finish the WebSocket upgrade.
const HANDSHAKE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
/// Time a write may block on a client that stopped reading.
const WRITE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
/// Silence after which the server pings, so an idle client has something to answer.
const PING_INTERVAL: std::time::Duration = std::time::Duration::from_secs(20);
/// Time without a single byte, pings included, before a half-open WebSocket is closed.
const READ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);
/// Largest WebSocket frame payload accepted.
const MAX_FRAME_BYTES: u64 = 64 * 1024 * 1024;

impl RemoteServer {
    /// Bind `addr` and serve `host`. Use port `0` in tests to pick a free port.
    ///
    /// # Errors
    /// When the address cannot be bound.
    pub fn new(host: Host, addr: impl ToSocketAddrs) -> Result<Self, RemoteError> {
        let listener = TcpListener::bind(addr).map_err(|error| RemoteError::Io(error.to_string()))?;
        Ok(Self {
            listener,
            host: Arc::new(Mutex::new(host)),
            handler: Arc::new(|_, _| {}),
            allowed_origins: Vec::new(),
            token: None,
        })
    }

    /// Load a spec file and bind `addr`.
    ///
    /// # Errors
    /// When the file cannot be read or the address cannot be bound.
    pub fn load(path: impl AsRef<std::path::Path>, addr: impl ToSocketAddrs) -> Result<Self, RemoteError> {
        let host = Host::load(path).map_err(RemoteError::Host)?;
        Self::new(host, addr)
    }

    /// Install the command handler. It runs on the connection thread with the host lock.
    pub fn on_command(mut self, handler: impl Fn(&mut Host, &str) + Send + Sync + 'static) -> Self {
        self.handler = Arc::new(handler);
        self
    }

    /// Require `Authorization: Bearer <token>` during the WebSocket upgrade.
    ///
    /// A non-loopback listener refuses to serve without a token. The comparison is
    /// constant-time so a client cannot probe the secret one byte at a time.
    pub fn with_token(mut self, token: impl Into<String>) -> Self {
        self.token = Some(Arc::new(token.into()));
        self
    }

    /// Accept a browser `Origin` value in the WebSocket handshake.
    ///
    /// Native clients send no `Origin` and are always accepted. A request that carries an
    /// `Origin` not added here is refused with `403`, which blocks cross-site WebSocket
    /// hijacking from a page the user has open.
    pub fn allow_origin(mut self, origin: impl Into<String>) -> Self {
        self.allowed_origins.push(origin.into());
        self
    }

    /// The address the listener is bound to.
    ///
    /// # Errors
    /// When the local address cannot be read.
    pub fn local_addr(&self) -> Result<SocketAddr, RemoteError> {
        self.listener
            .local_addr()
            .map_err(|error| RemoteError::Io(error.to_string()))
    }

    /// Accept connections until the process stops.
    ///
    /// # Errors
    /// When accepting a connection fails.
    pub fn serve(self) -> Result<(), RemoteError> {
        let local = self
            .listener
            .local_addr()
            .map_err(|error| RemoteError::Io(error.to_string()))?;
        if !local.ip().is_loopback() && self.token.is_none() {
            return Err(RemoteError::Auth(
                "a non-loopback bind requires an authentication token".to_owned(),
            ));
        }
        let connections = Arc::new(AtomicUsize::new(0));
        let allowed_origins = Arc::new(self.allowed_origins);
        let token = self.token.clone();
        for stream in self.listener.incoming() {
            let stream = stream.map_err(|error| RemoteError::Io(error.to_string()))?;
            if connections.load(Ordering::SeqCst) >= MAX_CONNECTIONS {
                let mut stream = stream;
                let _ = stream
                    .write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                continue;
            }
            connections.fetch_add(1, Ordering::SeqCst);
            let host = Arc::clone(&self.host);
            let handler = Arc::clone(&self.handler);
            let origins = Arc::clone(&allowed_origins);
            let token = token.clone();
            let guard = ConnectionGuard(Arc::clone(&connections));
            std::thread::spawn(move || {
                let _guard = guard;
                if let Err(error) = serve_connection(
                    stream,
                    host,
                    handler,
                    &origins,
                    token.as_ref().map(|token| token.as_str()),
                ) {
                    eprintln!("remote connection ended: {error}");
                }
            });
        }
        Ok(())
    }
}

struct ConnectionGuard(Arc<AtomicUsize>);

impl Drop for ConnectionGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Why a remote server or connection failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum RemoteError {
    /// A host operation failed.
    Host(HostError),
    /// The socket or handshake failed.
    Io(String),
    /// A WebSocket frame was malformed.
    WebSocket(String),
    /// A protocol message was malformed.
    Protocol(String),
    /// Authentication is required or the supplied token is wrong.
    Auth(String),
}

impl std::fmt::Display for RemoteError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Host(error) => write!(formatter, "{error}"),
            Self::Io(error) => formatter.write_str(error),
            Self::WebSocket(error) => write!(formatter, "websocket: {error}"),
            Self::Protocol(error) => write!(formatter, "protocol: {error}"),
            Self::Auth(error) => write!(formatter, "authentication: {error}"),
        }
    }
}

impl std::error::Error for RemoteError {}

impl From<HostError> for RemoteError {
    fn from(error: HostError) -> Self {
        Self::Host(error)
    }
}

mod handshake;
mod keepalive;
mod websocket;
use handshake::handshake;
use keepalive::wait_for_frame;
use websocket::{read_websocket, write_websocket};

fn serve_connection(
    stream: TcpStream,
    host: Arc<Mutex<Host>>,
    handler: CommandHandler,
    allowed_origins: &[String],
    token: Option<&str>,
) -> Result<(), RemoteError> {
    // A client that opens a socket and goes quiet must not hold a connection slot.
    stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT)).map_err(io)?;
    stream.set_write_timeout(Some(WRITE_TIMEOUT)).map_err(io)?;
    let mut reader = BufReader::new(stream.try_clone().map_err(io)?);
    let mut writer = stream;
    handshake(&mut reader, &mut writer, allowed_origins, token)?;
    write_message(
        &mut writer,
        &Message::Hello {
            version: PROTOCOL_VERSION,
            capabilities: vec!["patches".to_owned(), "data".to_owned(), "schema".to_owned()],
        },
    )?;
    write_spec(&mut writer, &host)?;

    while wait_for_frame(&mut reader, &mut writer, PING_INTERVAL, READ_TIMEOUT)? {
        let Some(frame) = read_websocket(&mut reader)? else {
            break;
        };
        match frame.opcode {
            0x1 | 0x2 => {
                let message = decode_message(&frame.payload)?;
                handle_message(message, &host, &handler, &mut writer)?;
            }
            0x8 => break,
            0x9 => write_websocket(&mut writer, 0xA, &frame.payload)?,
            0xA => {}
            other => return Err(RemoteError::WebSocket(format!("unsupported opcode {other}"))),
        }
    }
    Ok(())
}

fn handle_message(
    message: Message,
    host: &Arc<Mutex<Host>>,
    handler: &CommandHandler,
    writer: &mut TcpStream,
) -> Result<(), RemoteError> {
    let (id, request) = match message {
        Message::Request { id, request } => (id, request),
        Message::Patch { patch } => {
            let mut guard = host.lock().unwrap_or_else(|error| error.into_inner());
            let applied = guard.apply(&patch);
            drop(guard);
            return match applied {
                Ok(()) => write_spec(writer, host),
                Err(error) => write_message(
                    writer,
                    &Message::Error {
                        message: error.to_string(),
                    },
                ),
            };
        }
        Message::Hello { .. } => {
            return write_message(
                writer,
                &Message::Response {
                    id: 0,
                    response: Response::Ok,
                },
            );
        }
        _ => return Ok(()),
    };
    let response = match request {
        Request::GetSpec => Response::Spec {
            spec: host.lock().unwrap_or_else(|error| error.into_inner()).json().clone(),
        },
        Request::ApplyPatch { patch } => {
            let mut host = host.lock().unwrap_or_else(|error| error.into_inner());
            match host.apply(&patch) {
                Ok(()) => Response::Spec {
                    spec: host.json().clone(),
                },
                Err(error) => Response::Error {
                    message: error.to_string(),
                },
            }
        }
        Request::RunCommand { id: command } => {
            let mut host = host.lock().unwrap_or_else(|error| error.into_inner());
            handler(&mut host, &command);
            let _ = host.apply_actions();
            let events = host.poll_events();
            let response = Response::Spec {
                spec: host.json().clone(),
            };
            drop(host);
            write_message(writer, &Message::Response { id, response })?;
            for event in events {
                write_message(writer, &Message::Event { event })?;
            }
            return Ok(());
        }
        Request::SetData { name, columns } => {
            let mut host = host.lock().unwrap_or_else(|error| error.into_inner());
            let dataset = crisol_host::data::dataset_from_columns(columns);
            match host.try_set_dataset(name, dataset) {
                Ok(()) => Response::Spec {
                    spec: host.json().clone(),
                },
                Err(error) => Response::Error {
                    message: error.to_string(),
                },
            }
        }
        Request::Reload => {
            let mut host = host.lock().unwrap_or_else(|error| error.into_inner());
            if host.reload_if_changed() {
                Response::Spec {
                    spec: host.json().clone(),
                }
            } else {
                Response::Ok
            }
        }
        _ => Response::Error {
            message: "unsupported request".to_owned(),
        },
    };
    write_message(writer, &Message::Response { id, response })
}

fn write_spec(writer: &mut TcpStream, host: &Arc<Mutex<Host>>) -> Result<(), RemoteError> {
    let spec = host.lock().unwrap_or_else(|error| error.into_inner()).json().clone();
    write_message(
        writer,
        &Message::Response {
            id: 0,
            response: Response::Spec { spec },
        },
    )
}

fn decode_message(payload: &[u8]) -> Result<Message, RemoteError> {
    // The WebSocket payload already holds the protocol's length-prefixed frame. Decode it
    // in place: `to_vec()` followed by `read_frame` copied a 64 MiB message twice before
    // JSON parsing even started.
    let Some((prefix, json)) = payload.split_at_checked(4) else {
        return Err(RemoteError::Protocol("the frame is shorter than its prefix".to_owned()));
    };
    let length = u32::from_be_bytes([prefix[0], prefix[1], prefix[2], prefix[3]]) as usize;
    if length != json.len() {
        return Err(RemoteError::Protocol(format!(
            "the frame announces {length} bytes but carries {}",
            json.len()
        )));
    }
    let json = std::str::from_utf8(json).map_err(|error| RemoteError::Protocol(error.to_string()))?;
    Message::decode(json).map_err(|error| RemoteError::Protocol(error.to_string()))
}

fn write_message(writer: &mut TcpStream, message: &Message) -> Result<(), RemoteError> {
    let mut payload = Vec::new();
    write_frame(&mut payload, message).map_err(|error| RemoteError::Protocol(error.to_string()))?;
    write_websocket(writer, 0x2, &payload)
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    let mut difference = left.len() ^ right.len();
    let length = left.len().max(right.len());
    for index in 0..length {
        let a = left.get(index).copied().unwrap_or(0);
        let b = right.get(index).copied().unwrap_or(0);
        difference |= usize::from(a ^ b);
    }
    difference == 0
}

fn io(error: std::io::Error) -> RemoteError {
    RemoteError::Io(error.to_string())
}

#[cfg(test)]
mod frame_tests {
    use super::*;

    fn frame(first: u8, payload: &[u8]) -> Vec<u8> {
        let mut bytes = vec![first, 0x80 | payload.len() as u8, 0, 0, 0, 0];
        bytes.extend_from_slice(payload);
        bytes
    }

    #[test]
    fn reserved_bits_and_fragmented_data_frames_are_rejected() {
        let mut reserved = std::io::Cursor::new(frame(0xC1, b"{}"));
        assert!(read_websocket(&mut reserved).is_err());
        let mut fragmented = std::io::Cursor::new(frame(0x01, b"{}"));
        assert!(read_websocket(&mut fragmented).is_err());
        let mut complete = std::io::Cursor::new(frame(0x81, b"{}"));
        assert!(read_websocket(&mut complete).expect("frame").is_some());
    }

    #[test]
    fn a_length_prefixed_payload_is_decoded_without_an_extra_copy() {
        let message = Message::Request {
            id: 7,
            request: Request::GetSpec,
        };
        let mut payload = Vec::new();
        write_frame(&mut payload, &message).expect("frame");
        assert!(matches!(
            decode_message(&payload).expect("decode"),
            Message::Request {
                id: 7,
                request: Request::GetSpec
            }
        ));
        assert!(decode_message(&payload[..3]).is_err());
        let mut wrong = payload;
        wrong[3] = wrong[3].wrapping_add(1);
        assert!(decode_message(&wrong).is_err());
    }
}
