//! Length framing and compression, as pure functions on buffers. Public
//! so benchmarks can call them; connections use them through
//! [`crate::net::Connection`].

use bytes::{Buf, BytesMut};

use crate::net::error::NetError;
use crate::net::{varint, zlib};

/// The longest frame: the largest length a 3-byte VarInt holds.
pub const MAX_FRAME: usize = 2_097_151;

/// The longest packet after decompression, as in vanilla.
pub const MAX_DECOMPRESSED: usize = 8_388_608;

/// The least room that a frame length reserves before its bytes arrive.
const READ_AHEAD: usize = 4096;

/// Room for the longest frame length prefix.
const PREFIX: usize = 3;

/// Builds a frame around `payload` (packet ID and body).
///
/// With a compression threshold, payloads of at least `threshold` bytes are
/// compressed; shorter ones are sent with a data length of 0.
#[must_use]
pub fn encode(payload: &[u8], threshold: Option<usize>) -> Vec<u8> {
    let mut frame = Vec::with_capacity(payload.len().saturating_add(8));
    encode_into(&mut frame, payload, threshold);
    frame
}

/// Appends the frame around `payload` to `out`, as [`encode`] builds it,
/// without a buffer of its own.
pub fn encode_into(out: &mut Vec<u8>, payload: &[u8], threshold: Option<usize>) {
    let start = out.len();
    out.extend([0; PREFIX]);
    match threshold {
        None => out.extend_from_slice(payload),
        Some(t) if payload.len() < t => {
            out.push(0);
            out.extend_from_slice(payload);
        }
        Some(_) => {
            let body = out.len();
            varint::write(out, u32::try_from(payload.len()).unwrap_or(u32::MAX));
            if !zlib::compress_into(out, payload) {
                // Cannot happen with a buffer of the bound; a client takes a
                // long packet that is not compressed.
                out.truncate(body);
                out.push(0);
                out.extend_from_slice(payload);
            }
        }
    }
    close_prefix(out, start);
}

/// Writes the length of the frame that starts at `start` into the room kept
/// for it, and moves the frame up against it.
fn close_prefix(out: &mut Vec<u8>, start: usize) {
    let body = start.saturating_add(PREFIX);
    let len = out.len().saturating_sub(body);
    let (prefix, used) = varint::encode(u32::try_from(len).unwrap_or(u32::MAX));
    let used = used.min(PREFIX);
    if let (Some(room), Some(bytes)) = (
        out.get_mut(start..start.saturating_add(used)),
        prefix.get(..used),
    ) {
        room.copy_from_slice(bytes);
    }
    if used < PREFIX {
        out.copy_within(body.., start.saturating_add(used));
        out.truncate(start.saturating_add(used).saturating_add(len));
    }
}

/// Takes one whole frame from the front of `buf`, if it holds one, and
/// returns its payload (decompressed).
///
/// # Errors
///
/// Fails on a bad length, a frame over [`MAX_FRAME`], or bad compression.
pub fn decode(buf: &mut BytesMut, threshold: Option<usize>) -> Result<Option<Vec<u8>>, NetError> {
    decode_within(buf, threshold, MAX_FRAME)
}

/// [`decode`] with a limit of `max` bytes for the frame, for a state whose
/// packets are short.
///
/// # Errors
///
/// As [`decode`], with `max` in place of [`MAX_FRAME`].
pub fn decode_within(
    buf: &mut BytesMut,
    threshold: Option<usize>,
    max: usize,
) -> Result<Option<Vec<u8>>, NetError> {
    let (len, prefix) = match varint::read(buf, 3) {
        varint::Read::Done(len, prefix) => (
            usize::try_from(len).map_err(|_| NetError::BadLength)?,
            prefix,
        ),
        varint::Read::Incomplete => return Ok(None),
        varint::Read::TooLong => return Err(NetError::BadLength),
    };
    if len > max {
        return Err(NetError::FrameTooLong { len, max });
    }
    if buf.len() < prefix.saturating_add(len) {
        // Room for what is missing, but no more than what has arrived: a
        // length that a client only claims must not cost the memory of the
        // frame, and a long frame that does arrive is read in few calls.
        let missing = prefix.saturating_add(len).saturating_sub(buf.len());
        buf.reserve(missing.min(buf.len().max(READ_AHEAD)));
        return Ok(None);
    }
    buf.advance(prefix);
    let frame = buf.split_to(len);
    let Some(threshold) = threshold else {
        return Ok(Some(frame.to_vec()));
    };
    decompress(&frame, threshold).map(Some)
}

fn decompress(frame: &[u8], threshold: usize) -> Result<Vec<u8>, NetError> {
    let (data_len, prefix) = match varint::read(frame, 5) {
        varint::Read::Done(n, p) => (usize::try_from(n).map_err(|_| NetError::BadLength)?, p),
        _ => return Err(NetError::BadCompression("bad data length")),
    };
    let body = frame.get(prefix..).unwrap_or_default();
    if data_len == 0 {
        return Ok(body.to_vec());
    }
    if data_len < threshold {
        return Err(NetError::BadCompression(
            "compressed packet below the threshold",
        ));
    }
    if data_len > MAX_DECOMPRESSED {
        return Err(NetError::BadCompression(
            "decompressed length over the limit",
        ));
    }
    zlib::decompress(body, data_len).map_err(NetError::BadCompression)
}

#[cfg(test)]
mod tests;
