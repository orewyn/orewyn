//! The gzip wrapper (RFC 1952) around a deflate stream.

use alloc::vec::Vec;

use super::Error;

/// Wraps `data` in one gzip member.
#[must_use]
pub fn deflate(data: &[u8]) -> Vec<u8> {
    let mut out = alloc::vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 255];
    out.extend(miniz_oxide::deflate::compress_to_vec(data, 6));
    out.extend(crc32(data).to_le_bytes());
    // The trailer holds the length modulo 2^32.
    #[allow(clippy::cast_possible_truncation, reason = "modulo 2^32, see above")]
    let size = data.len() as u32;
    out.extend(size.to_le_bytes());
    out
}

/// Inflates one gzip member, at most `limit` bytes, and checks its CRC
/// and length.
///
/// # Errors
/// [`Error::Gzip`] for anything else, also when the data is larger than `limit`.
pub fn inflate(bytes: &[u8], limit: usize) -> Result<Vec<u8>, Error> {
    let body = body(bytes).ok_or(Error::Gzip("not a gzip stream"))?;
    let trailer = body.len().checked_sub(8).ok_or(Error::Gzip("no trailer"))?;
    let out = miniz_oxide::inflate::decompress_to_vec_with_limit(&body[..trailer], limit)
        .map_err(|_| Error::Gzip("bad deflate data, or larger than the limit"))?;
    let word = |i: usize| {
        let mut w = [0; 4];
        w.copy_from_slice(&body[trailer + i..trailer + i + 4]);
        u32::from_le_bytes(w)
    };
    // The trailer holds the length modulo 2^32.
    #[allow(clippy::cast_possible_truncation, reason = "modulo 2^32, see above")]
    let size = out.len() as u32;
    if word(0) != crc32(&out) || word(4) != size {
        return Err(Error::Gzip("the CRC or length does not match"));
    }
    Ok(out)
}

/// The deflate stream and trailer after the header.
fn body(b: &[u8]) -> Option<&[u8]> {
    if b.get(..3)? != [0x1f, 0x8b, 8] {
        return None;
    }
    let flags = *b.get(3)?;
    let mut at = 10;
    if flags & 4 != 0 {
        let n = usize::from(u16::from_le_bytes([*b.get(at)?, *b.get(at + 1)?]));
        at += 2 + n;
    }
    for bit in [8, 16] {
        if flags & bit != 0 {
            at += b.get(at..)?.iter().position(|c| *c == 0)? + 1;
        }
    }
    if flags & 2 != 0 {
        at += 2;
    }
    b.get(at..)
}

/// CRC-32 (IEEE), bit by bit: the files are small and read once.
#[must_use]
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}
