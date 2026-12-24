//! Length framing as pure functions on buffers: a big-endian `u32` length and
//! that many bytes. A length of 0 is a keep-alive. Public so that the fuzz
//! target reads what a link reads.

use bytes::{Buf, BytesMut};

use crate::net::link::error::LinkError;

/// Bytes of the length prefix.
pub const PREFIX: usize = 4;

/// The most bytes reserved ahead of what has arrived, so a claimed length
/// costs no memory before its bytes come.
const RESERVE_STEP: usize = 64 * 1024;

/// The prefix of a frame of `len` bytes.
#[must_use]
pub fn header(len: usize) -> [u8; PREFIX] {
    u32::try_from(len).unwrap_or(u32::MAX).to_be_bytes()
}

/// Takes one whole frame from the front of `buf`, if it holds one. An empty
/// frame is a keep-alive.
///
/// # Errors
///
/// Fails on a length over `max`, as soon as the prefix is there.
pub fn decode(buf: &mut BytesMut, max: usize) -> Result<Option<Vec<u8>>, LinkError> {
    let Some(prefix) = buf.first_chunk::<PREFIX>() else {
        return Ok(None);
    };
    let len = usize::try_from(u32::from_be_bytes(*prefix)).unwrap_or(usize::MAX);
    if len > max {
        return Err(LinkError::FrameTooLong { len, max });
    }
    let total = PREFIX.saturating_add(len);
    if buf.len() < total {
        buf.reserve(total.saturating_sub(buf.len()).min(RESERVE_STEP));
        return Ok(None);
    }
    buf.advance(PREFIX);
    Ok(Some(buf.split_to(len).to_vec()))
}
