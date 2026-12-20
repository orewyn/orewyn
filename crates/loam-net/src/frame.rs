//! Length framing and compression, as pure functions on buffers. Public
//! so benchmarks can call them; connections use them through
//! [`crate::Connection`].

use std::io::{Read as _, Write as _};

use bytes::{Buf, BytesMut};
use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;

use crate::error::NetError;
use crate::varint;

/// The longest frame: the largest length a 3-byte VarInt holds.
pub const MAX_FRAME: usize = 2_097_151;

/// The longest packet after decompression, as in vanilla.
pub const MAX_DECOMPRESSED: usize = 8_388_608;

/// Builds a frame around `payload` (packet ID and body).
///
/// With a compression threshold, payloads of at least `threshold` bytes are
/// compressed; shorter ones are sent with a data length of 0.
#[must_use]
pub fn encode(payload: &[u8], threshold: Option<usize>) -> Vec<u8> {
    let mut inner = Vec::with_capacity(payload.len().saturating_add(5));
    match threshold {
        None => inner.extend_from_slice(payload),
        Some(t) if payload.len() < t => {
            varint::write(&mut inner, 0);
            inner.extend_from_slice(payload);
        }
        Some(_) => {
            varint::write(&mut inner, u32::try_from(payload.len()).unwrap_or(u32::MAX));
            let mut z = ZlibEncoder::new(inner, Compression::default());
            // Writing to a Vec cannot fail.
            let _ = z.write_all(payload);
            inner = z.finish().unwrap_or_default();
        }
    }
    let mut frame = Vec::with_capacity(inner.len().saturating_add(3));
    varint::write(&mut frame, u32::try_from(inner.len()).unwrap_or(u32::MAX));
    frame.extend_from_slice(&inner);
    frame
}

/// Takes one whole frame from the front of `buf`, if it holds one, and
/// returns its payload (decompressed).
///
/// # Errors
///
/// Fails on a bad length, a frame over [`MAX_FRAME`], or bad compression.
pub fn decode(buf: &mut BytesMut, threshold: Option<usize>) -> Result<Option<Vec<u8>>, NetError> {
    let (len, prefix) = match varint::read(buf, 3) {
        varint::Read::Done(len, prefix) => (
            usize::try_from(len).map_err(|_| NetError::BadLength)?,
            prefix,
        ),
        varint::Read::Incomplete => return Ok(None),
        varint::Read::TooLong => return Err(NetError::BadLength),
    };
    if len > MAX_FRAME {
        return Err(NetError::FrameTooLong {
            len,
            max: MAX_FRAME,
        });
    }
    if buf.len() < prefix.saturating_add(len) {
        buf.reserve(prefix.saturating_add(len).saturating_sub(buf.len()));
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
    let mut out = Vec::with_capacity(data_len);
    // Read one byte past the claimed length to catch a lying data length.
    let limit = u64::try_from(data_len.saturating_add(1)).unwrap_or(u64::MAX);
    ZlibDecoder::new(body)
        .take(limit)
        .read_to_end(&mut out)
        .map_err(|_| NetError::BadCompression("bad zlib data"))?;
    if out.len() != data_len {
        return Err(NetError::BadCompression("data length does not match"));
    }
    Ok(out)
}
