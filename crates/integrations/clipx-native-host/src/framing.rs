//! Chromium Native Messaging binary framing (32-bit little-endian length prefix + UTF-8 JSON).

use clipx_core::native_ipc::{MAX_NATIVE_MESSAGE_BYTES, MAX_NATIVE_RESPONSE_BYTES};
use std::io::{self, Read, Write};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameError {
    Eof,
    Truncated,
    TooLarge { len: usize, max: usize },
    Io(String),
}

impl std::fmt::Display for FrameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Eof => write!(f, "End of input stream"),
            Self::Truncated => write!(f, "Incomplete Native Messaging frame"),
            Self::TooLarge { len, max } => {
                write!(f, "Frame size {len} bytes exceeds limit of {max} bytes")
            }
            Self::Io(msg) => write!(f, "I/O error: {msg}"),
        }
    }
}

impl std::error::Error for FrameError {}

/// Reads a single length-prefixed Native Messaging JSON payload from `reader`.
pub fn read_frame<R: Read>(reader: &mut R) -> Result<Vec<u8>, FrameError> {
    let mut header = [0u8; 4];
    let mut read_total = 0usize;
    while read_total < 4 {
        match reader.read(&mut header[read_total..]) {
            Ok(0) if read_total == 0 => return Err(FrameError::Eof),
            Ok(0) => return Err(FrameError::Truncated),
            Ok(n) => read_total += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(FrameError::Io(e.to_string())),
        }
    }
    let len = u32::from_le_bytes(header) as usize;
    if len == 0 {
        return Err(FrameError::Truncated);
    }
    if len > MAX_NATIVE_MESSAGE_BYTES {
        return Err(FrameError::TooLarge {
            len,
            max: MAX_NATIVE_MESSAGE_BYTES,
        });
    }
    let mut payload = vec![0u8; len];
    let mut offset = 0usize;
    while offset < len {
        match reader.read(&mut payload[offset..]) {
            Ok(0) => return Err(FrameError::Truncated),
            Ok(n) => offset += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(FrameError::Io(e.to_string())),
        }
    }
    Ok(payload)
}

/// Writes a single length-prefixed Native Messaging JSON payload to `writer`.
pub fn write_frame<W: Write>(writer: &mut W, payload: &[u8]) -> Result<(), FrameError> {
    if payload.len() > MAX_NATIVE_RESPONSE_BYTES {
        return Err(FrameError::TooLarge {
            len: payload.len(),
            max: MAX_NATIVE_RESPONSE_BYTES,
        });
    }
    let len = payload.len() as u32;
    writer
        .write_all(&len.to_le_bytes())
        .map_err(|e| FrameError::Io(e.to_string()))?;
    writer
        .write_all(payload)
        .map_err(|e| FrameError::Io(e.to_string()))?;
    writer.flush().map_err(|e| FrameError::Io(e.to_string()))?;
    Ok(())
}
