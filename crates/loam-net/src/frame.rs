//! Length framing and compression, as pure functions on buffers. Public
//! so benchmarks can call them; connections use them through
//! [`crate::Connection`].

use std::io::Read as _;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use bytes::{Buf, BytesMut};
use flate2::read::ZlibDecoder;
use flate2::{Compress, Compression, FlushCompress, Status};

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
            deflate(payload, &mut inner);
        }
    }
    let mut frame = Vec::with_capacity(inner.len().saturating_add(3));
    varint::write(&mut frame, u32::try_from(inner.len()).unwrap_or(u32::MAX));
    frame.extend_from_slice(&inner);
    frame
}

/// The compressors, one for each core. The state of one is some 340 KiB, too
/// much to make for each packet. All are made at the first use, so what the
/// instance allocates does not depend on which thread compresses.
static COMPRESSORS: LazyLock<Vec<Mutex<Compress>>> = LazyLock::new(|| {
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    std::iter::repeat_with(|| Mutex::new(Compress::new(Compression::default(), true)))
        .take(cores)
        .collect()
});

/// A free compressor, or the first one once it is free. A poisoned one is
/// usable, because every use starts with a reset.
fn compressor() -> Option<MutexGuard<'static, Compress>> {
    COMPRESSORS
        .iter()
        .find_map(|c| c.try_lock().ok())
        .or_else(|| {
            let first = COMPRESSORS.first()?;
            Some(first.lock().unwrap_or_else(PoisonError::into_inner))
        })
}

/// Appends the zlib stream of `payload` to `out`.
fn deflate(mut payload: &[u8], out: &mut Vec<u8>) {
    // There is at least one compressor, so this never returns early.
    let Some(mut z) = compressor() else { return };
    z.reset();
    out.reserve(payload.len() / 2 + 64);
    loop {
        let before = z.total_in();
        let status = z.compress_vec(payload, out, FlushCompress::Finish);
        let used = usize::try_from(z.total_in() - before).unwrap_or(payload.len());
        payload = payload.get(used..).unwrap_or_default();
        // Compressing into a Vec cannot fail.
        if !matches!(status, Ok(Status::Ok | Status::BufError)) {
            break;
        }
        out.reserve(payload.len() / 2 + 1024);
    }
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

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test")]
mod tests {
    use std::io::Write as _;

    use flate2::write::ZlibEncoder;

    use super::*;

    /// The reused compressor writes the bytes that a new one writes, also
    /// for data that does not shrink and needs more than the first reserve.
    #[test]
    fn the_reused_compressor_matches_a_new_one() {
        let mut x = 1_u32;
        let noise: Vec<u8> = std::iter::repeat_with(|| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            x.to_be_bytes()[0]
        })
        .take(200_000)
        .collect();
        let runs = vec![5_u8; 70_000];
        let short: &[u8] = noise.get(..300).unwrap_or_default();
        for payload in [noise.as_slice(), runs.as_slice(), short, &[]] {
            let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
            z.write_all(payload).unwrap();
            let mut out = Vec::new();
            deflate(payload, &mut out);
            assert_eq!(out, z.finish().unwrap());
        }
    }
}
