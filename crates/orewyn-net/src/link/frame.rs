//! Length framing as pure functions on buffers: a big-endian `u32` length and
//! that many bytes. A length of 0 is a keep-alive. Public so that the fuzz
//! target reads what a link reads.

use bytes::{Buf, Bytes, BytesMut};

use crate::net::link::error::LinkError;

/// Bytes of the length prefix.
pub const PREFIX: usize = 4;

/// The most bytes reserved ahead of what has arrived, so a claimed length
/// costs no memory before its bytes come.
const RESERVE_STEP: usize = 64 * 1024;

/// A frame this long shares the read buffer. A shorter one is copied out of it,
/// so that a queued message keeps no more memory alive than about twice its
/// length, which is what the queue's byte budget counts.
const SHARED_FROM: usize = 16 * 1024;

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
pub fn decode(buf: &mut BytesMut, max: usize) -> Result<Option<Bytes>, LinkError> {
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
    let frame = buf.split_to(len);
    Ok(Some(if len < SHARED_FROM {
        Bytes::copy_from_slice(&frame)
    } else {
        frame.freeze()
    }))
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::net::link::{handshake, token};

    proptest! {
        #[test]
        fn any_bytes_from_a_peer_are_read_or_refused(
            bytes in proptest::collection::vec(any::<u8>(), 0..256),
        ) {
            let framed = [&header(bytes.len())[..], &bytes].concat();
            let hello = [&b"OREW\x02"[..], &bytes].concat();
            let token_like = [&[1][..], &bytes].concat();
            for input in [&bytes, &framed, &hello, &token_like] {
                let mut buf = BytesMut::from(input.as_slice());
                while let Ok(Some(message)) = decode(&mut buf, 64 * 1024) {
                    let _ = handshake::decode_hello(&message);
                    let _ = handshake::decode_reply(&message);
                    let _ = token::parse(&message);
                }
                let _ = handshake::decode_hello(input);
                let _ = handshake::decode_reply(input);
                let _ = token::parse(input);
            }
        }
    }
}
