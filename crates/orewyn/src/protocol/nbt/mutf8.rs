//! Java's modified UTF-8, as NBT strings use it.

use crate::protocol::codec::{Decode, Encode, take};
use crate::protocol::error::{DecodeError, DecodeErrorKind, DecodeResult};

/// Writes Java's modified UTF-8 with a u16 length.
pub(super) fn write_mutf8(out: &mut Vec<u8>, s: &str) {
    let mut bytes = Vec::with_capacity(s.len());
    for unit in s.encode_utf16() {
        match unit {
            0x0001..=0x007f => bytes.push(u8::try_from(unit).unwrap_or(0)),
            0x0000 | 0x0080..=0x07ff => {
                bytes.push(0xc0 | u8::try_from(unit >> 6).unwrap_or(0));
                bytes.push(0x80 | u8::try_from(unit & 0x3f).unwrap_or(0));
            }
            _ => {
                bytes.push(0xe0 | u8::try_from(unit >> 12).unwrap_or(0));
                bytes.push(0x80 | u8::try_from((unit >> 6) & 0x3f).unwrap_or(0));
                bytes.push(0x80 | u8::try_from(unit & 0x3f).unwrap_or(0));
            }
        }
    }
    // ponytail: strings over 65535 encoded bytes are cut, as they cannot be
    // sent; vanilla throws instead. Upgrade to a bounded NBT string type if a
    // caller ever needs to know.
    bytes.truncate(usize::from(u16::MAX));
    u16::try_from(bytes.len()).unwrap_or(u16::MAX).encode(out);
    out.extend_from_slice(&bytes);
}

/// Reads Java's modified UTF-8 with a u16 length. Only the canonical form
/// is accepted, so every string re-encodes to the same bytes.
pub(super) fn read_mutf8(input: &mut &[u8]) -> DecodeResult<String> {
    let len = usize::from(u16::decode(input)?);
    let bytes = take(input, len)?;
    let mut units = Vec::with_capacity(len);
    let bad = || DecodeError::new(DecodeErrorKind::InvalidUtf8);
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        let cont = |k: usize| -> DecodeResult<u16> {
            match bytes.get(i.saturating_add(k)) {
                Some(&c) if c & 0xc0 == 0x80 => Ok(u16::from(c & 0x3f)),
                _ => Err(bad()),
            }
        };
        let unit = match b {
            0x01..=0x7f => {
                i = i.saturating_add(1);
                u16::from(b)
            }
            0xc0..=0xdf => {
                let u = (u16::from(b & 0x1f) << 6) | cont(1)?;
                if u != 0 && u < 0x80 {
                    return Err(bad());
                }
                i = i.saturating_add(2);
                u
            }
            0xe0..=0xef => {
                let u = (u16::from(b & 0x0f) << 12) | (cont(1)? << 6) | cont(2)?;
                if u < 0x800 {
                    return Err(bad());
                }
                i = i.saturating_add(3);
                u
            }
            _ => return Err(bad()),
        };
        units.push(unit);
    }
    String::from_utf16(&units).map_err(|_| bad())
}
