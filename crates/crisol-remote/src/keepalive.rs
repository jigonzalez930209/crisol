//! Waiting for the next client frame without dropping clients that are only idle.

use std::io::{BufRead, BufReader, ErrorKind};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use super::websocket::write_websocket;
use super::{RemoteError, io};

/// Block until the client sends something, pinging it every `interval` of silence.
///
/// Returns `false` when the client closed the socket or stayed silent for `limit`. A
/// client that is alive answers a ping with a pong, which counts as a frame.
pub(super) fn wait_for_frame(
    reader: &mut BufReader<TcpStream>,
    writer: &mut TcpStream,
    interval: Duration,
    limit: Duration,
) -> Result<bool, RemoteError> {
    let started = Instant::now();
    writer.set_read_timeout(Some(interval.min(limit))).map_err(io)?;
    loop {
        // `fill_buf` consumes nothing, so a timeout cannot tear a frame apart.
        match reader.fill_buf() {
            Ok(bytes) => {
                let open = !bytes.is_empty();
                writer.set_read_timeout(Some(limit)).map_err(io)?;
                return Ok(open);
            }
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                if started.elapsed() >= limit {
                    return Ok(false);
                }
                write_websocket(writer, 0x9, b"")?;
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(_) => return Ok(false),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use super::*;

    fn pair() -> (TcpStream, BufReader<TcpStream>, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let client = TcpStream::connect(listener.local_addr().expect("address")).expect("connect");
        let (server, _) = listener.accept().expect("accept");
        let reader = BufReader::new(server.try_clone().expect("clone"));
        (client, reader, server)
    }

    #[test]
    fn a_quiet_client_is_pinged_before_it_is_dropped() {
        let (mut client, mut reader, mut writer) = pair();
        let answer = std::thread::spawn(move || {
            let mut ping = [0u8; 2];
            client.read_exact(&mut ping).expect("ping");
            assert_eq!(ping, [0x89, 0]);
            client.write_all(&[0x8A, 0x80, 0, 0, 0, 0]).expect("pong");
            client
        });
        let interval = Duration::from_millis(20);
        let limit = Duration::from_secs(5);
        assert!(wait_for_frame(&mut reader, &mut writer, interval, limit).expect("wait"));
        drop(answer.join().expect("client"));
    }

    #[test]
    fn a_silent_client_is_eventually_dropped() {
        let (_client, mut reader, mut writer) = pair();
        let interval = Duration::from_millis(10);
        let limit = Duration::from_millis(50);
        assert!(!wait_for_frame(&mut reader, &mut writer, interval, limit).expect("wait"));
    }
}
