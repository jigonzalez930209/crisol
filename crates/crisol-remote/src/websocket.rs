use std::io::{Read, Write};

use super::{MAX_FRAME_BYTES, RemoteError, io};

pub(super) struct Frame {
    pub(super) opcode: u8,
    pub(super) payload: Vec<u8>,
}

pub(super) fn read_websocket(reader: &mut impl Read) -> Result<Option<Frame>, RemoteError> {
    let mut header = [0u8; 2];
    if reader.read_exact(&mut header).is_err() {
        return Ok(None);
    }
    // No extension was negotiated, so RSV1-3 must be zero.
    if header[0] & 0x70 != 0 {
        return Err(RemoteError::WebSocket("frame uses reserved bits".to_owned()));
    }
    let fin = header[0] & 0x80 != 0;
    let opcode = header[0] & 0x0F;
    // Reassembling fragments is not implemented; refusing an unfinished data frame is
    // safer than treating it as a complete message.
    if opcode & 0x8 == 0 && !fin {
        return Err(RemoteError::WebSocket(
            "fragmented data frames are not supported".to_owned(),
        ));
    }
    if opcode & 0x8 != 0 && !fin {
        return Err(RemoteError::WebSocket(
            "a control frame must not be fragmented".to_owned(),
        ));
    }
    let masked = header[1] & 0x80 != 0;
    // RFC 6455 section 5.1: a server closes the connection on an unmasked client frame.
    if !masked {
        return Err(RemoteError::WebSocket("client frame is not masked".to_owned()));
    }
    let length = match header[1] & 0x7F {
        126 => {
            let mut extended = [0u8; 2];
            reader.read_exact(&mut extended).map_err(io)?;
            u64::from(u16::from_be_bytes(extended))
        }
        127 => {
            let mut extended = [0u8; 8];
            reader.read_exact(&mut extended).map_err(io)?;
            u64::from_be_bytes(extended)
        }
        length => u64::from(length),
    };
    if length > MAX_FRAME_BYTES {
        return Err(RemoteError::WebSocket(format!("frame of {length} bytes is too large")));
    }
    // Control frames (close, ping, pong) carry at most 125 bytes.
    if opcode & 0x8 != 0 && length > 125 {
        return Err(RemoteError::WebSocket("control frame is too large".to_owned()));
    }
    let mut mask = [0u8; 4];
    reader.read_exact(&mut mask).map_err(io)?;
    // Grow with the bytes that actually arrive instead of trusting the declared length:
    // 32 connections each announcing 64 MiB must not reserve 2 GiB up front.
    let mut payload = Vec::new();
    let received = reader.by_ref().take(length).read_to_end(&mut payload).map_err(io)?;
    if received as u64 != length {
        return Err(RemoteError::WebSocket("the frame ended early".to_owned()));
    }
    for (index, byte) in payload.iter_mut().enumerate() {
        *byte ^= mask[index % 4];
    }
    Ok(Some(Frame { opcode, payload }))
}

pub(super) fn write_websocket(writer: &mut impl Write, opcode: u8, payload: &[u8]) -> Result<(), RemoteError> {
    writer.write_all(&[0x80 | opcode]).map_err(io)?;
    match payload.len() {
        length @ 0..=125 => writer.write_all(&[length as u8]).map_err(io)?,
        length @ 126..=65_535 => {
            writer.write_all(&[126]).map_err(io)?;
            writer.write_all(&(length as u16).to_be_bytes()).map_err(io)?;
        }
        length => {
            writer.write_all(&[127]).map_err(io)?;
            writer.write_all(&(length as u64).to_be_bytes()).map_err(io)?;
        }
    }
    writer.write_all(payload).and_then(|()| writer.flush()).map_err(io)
}
