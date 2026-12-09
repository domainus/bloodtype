//! The WebSocket client the MCP bridge holds open to OpenCode's service (RFC 6455, text frames,
//! client-masked). Only what the bridge needs: one connection to `127.0.0.1`, text messages
//! both ways, ping, pong and close.

use std::io::{BufReader, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use crate::http::{Closer, Method, Server, WireError, base64, read_head};

/// How long a frame may take to arrive once its first byte has.
const FRAME_TIMEOUT: Duration = Duration::from_secs(10);

/// What arrived.
#[derive(Debug, PartialEq, Eq)]
pub enum Frame {
    Text(String),
    /// The server is closing (or the connection ended).
    Closed,
}

pub struct Socket {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
    /// A message split over several frames, until its last one.
    partial: Vec<u8>,
    /// Seeds the masking keys (they keep proxies from caching, not secrets from anyone).
    seed: u64,
}

fn io(e: std::io::Error) -> WireError {
    WireError::Io(e.to_string())
}

/// Opens a WebSocket at `path` on `server`.
pub fn connect(server: &Server, path: &str) -> Result<Socket, WireError> {
    let stream = server.connect(FRAME_TIMEOUT)?;
    let seed = rycast_platform::wall_ms() ^ u64::from(std::process::id()).rotate_left(32);
    let key = base64(&seed.to_le_bytes().repeat(2));
    let head = server.head(
        Method::Get,
        path,
        &[("Upgrade", "websocket"), ("Connection", "Upgrade"), ("Sec-WebSocket-Key", &key), ("Sec-WebSocket-Version", "13")],
        None,
    );
    let mut writer = stream.try_clone().map_err(io)?;
    writer.write_all(head.as_bytes()).map_err(io)?;
    let mut reader = BufReader::new(stream);
    let answer = read_head(&mut reader)?;
    if answer.status != 101 {
        let mut body = vec![0u8; 512];
        let n = reader.read(&mut body).unwrap_or(0);
        return Err(WireError::Status { status: answer.status, body: String::from_utf8_lossy(&body[..n]).into_owned() });
    }
    Ok(Socket { reader, writer, partial: Vec::new(), seed })
}

impl Socket {
    /// A handle that ends the connection from another thread.
    pub fn closer(&self) -> Option<Closer> {
        self.writer.try_clone().ok().map(Closer::from)
    }

    /// The next message, waiting up to `wait` for one to start. `Ok(None)` when none started.
    pub fn read(&mut self, wait: Duration) -> Result<Option<Frame>, WireError> {
        loop {
            self.reader.get_ref().set_read_timeout(Some(wait)).map_err(io)?;
            let mut first = [0u8; 1];
            match self.reader.read(&mut first) {
                Ok(0) => return Ok(Some(Frame::Closed)),
                Ok(_) => {}
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => return Ok(None),
                Err(e) => return Err(io(e)),
            }
            // The rest of a started frame is waited for properly.
            self.reader.get_ref().set_read_timeout(Some(FRAME_TIMEOUT)).map_err(io)?;
            let fin = first[0] & 0x80 != 0;
            let opcode = first[0] & 0x0f;
            let mut second = [0u8; 1];
            self.reader.read_exact(&mut second).map_err(io)?;
            let masked = second[0] & 0x80 != 0;
            let len = match second[0] & 0x7f {
                126 => {
                    let mut b = [0u8; 2];
                    self.reader.read_exact(&mut b).map_err(io)?;
                    u64::from(u16::from_be_bytes(b))
                }
                127 => {
                    let mut b = [0u8; 8];
                    self.reader.read_exact(&mut b).map_err(io)?;
                    u64::from_be_bytes(b)
                }
                n => u64::from(n),
            };
            if len > 64 * 1024 * 1024 {
                return Err(WireError::Shape(format!("a {len}-byte WebSocket frame")));
            }
            let mut mask = [0u8; 4];
            if masked {
                self.reader.read_exact(&mut mask).map_err(io)?;
            }
            let mut payload = vec![0u8; len as usize];
            self.reader.read_exact(&mut payload).map_err(io)?;
            if masked {
                payload.iter_mut().enumerate().for_each(|(i, b)| *b ^= mask[i % 4]);
            }
            match opcode {
                // Continuation, text (binary is read as text too: OpenCode sends JSON).
                0x0..=0x2 => {
                    self.partial.extend_from_slice(&payload);
                    if fin {
                        let text = String::from_utf8_lossy(&std::mem::take(&mut self.partial)).into_owned();
                        return Ok(Some(Frame::Text(text)));
                    }
                }
                0x8 => {
                    self.send(0x8, &payload).ok();
                    return Ok(Some(Frame::Closed));
                }
                0x9 => self.send(0xA, &payload)?,
                // Pong, or anything newer: nothing to do.
                _ => {}
            }
        }
    }

    pub fn send_text(&mut self, text: &str) -> Result<(), WireError> {
        self.send(0x1, text.as_bytes())
    }

    /// Says goodbye (best effort).
    pub fn close(&mut self) {
        self.send(0x8, &1000u16.to_be_bytes()).ok();
    }

    fn send(&mut self, opcode: u8, payload: &[u8]) -> Result<(), WireError> {
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mask = ((self.seed >> 32) as u32).to_be_bytes();
        let mut frame = Vec::with_capacity(payload.len() + 14);
        frame.push(0x80 | opcode);
        match payload.len() {
            n if n < 126 => frame.push(0x80 | n as u8),
            n if n <= 0xffff => {
                frame.push(0x80 | 126);
                frame.extend_from_slice(&(n as u16).to_be_bytes());
            }
            n => {
                frame.push(0x80 | 127);
                frame.extend_from_slice(&(n as u64).to_be_bytes());
            }
        }
        frame.extend_from_slice(&mask);
        frame.extend(payload.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
        self.writer.write_all(&frame).map_err(io)
    }
}
