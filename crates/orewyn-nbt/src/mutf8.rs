//! Java's modified UTF-8, as NBT strings use it.

use alloc::string::String;
use alloc::vec::Vec;

use crate::error::{DecodeError, DecodeErrorKind, DecodeResult};
use crate::{take, take_array};

/// Reads Java's modified UTF-8 with a u16 length. Only the canonical form
/// is accepted, so every string re-encodes to the same bytes.
pub(super) fn read_mutf8(input: &mut &[u8]) -> DecodeResult<String> {
    let len = usize::from(u16::from_be_bytes(take_array(input)?));
    let bytes = take(input, len)?;
    decode_string(bytes, true).ok_or_else(|| DecodeError::new(DecodeErrorKind::InvalidUtf8))
}

/// The text of Java's modified UTF-8, without its length. `canonical` refuses a zero byte and
/// a longer form than needed, which [`write_string`] never writes. Without it, the four-byte
/// UTF-8 also reads, which orewyn wrote into files before. An unpaired surrogate never reads.
#[must_use]
pub fn decode_string(bytes: &[u8], canonical: bool) -> Option<String> {
    // Most names and strings are plain, and read the same as UTF-8.
    if is_plain(bytes) {
        return core::str::from_utf8(bytes).ok().map(String::from);
    }
    let mut units = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        let cont = |k: usize| match bytes.get(i.saturating_add(k)) {
            Some(&c) if c & 0xc0 == 0x80 => Some(u16::from(c & 0x3f)),
            _ => None,
        };
        let (unit, width) = match b {
            0x00 if canonical => return None,
            0x00..=0x7f => (u16::from(b), 1),
            0xc0..=0xdf => {
                let u = (u16::from(b & 0x1f) << 6) | cont(1)?;
                if canonical && u != 0 && u < 0x80 {
                    return None;
                }
                (u, 2)
            }
            0xe0..=0xef => {
                let u = (u16::from(b & 0x0f) << 12) | (cont(1)? << 6) | cont(2)?;
                if canonical && u < 0x800 {
                    return None;
                }
                (u, 3)
            }
            0xf0..=0xf7 if !canonical => {
                let high = u32::from(b & 0x07) << 18 | u32::from(cont(1)?) << 12;
                let code = high | u32::from(cont(2)? << 6 | cont(3)?);
                let c = char::from_u32(code).filter(|_| code > 0xffff)?;
                let mut pair = [0; 2];
                let &mut [first, second] = c.encode_utf16(&mut pair) else {
                    return None;
                };
                units.push(first);
                (second, 4)
            }
            _ => return None,
        };
        units.push(unit);
        i = i.saturating_add(width);
    }
    String::from_utf16(&units).ok()
}

/// Appends a string as NBT holds it: a u16 length and Java's modified UTF-8. A string of more than
/// 65535 encoded bytes is cut after the last character that fits whole. This is because a client
/// cannot decode a part of one.
// ponytail: vanilla throws instead of cutting. Upgrade to a bounded NBT string type if
// a caller ever needs to know.
#[allow(clippy::indexing_slicing, reason = "the two bytes are pushed first")]
pub fn write_string(s: &str, out: &mut Vec<u8>) {
    if is_plain(s.as_bytes())
        && let Ok(len) = u16::try_from(s.len())
    {
        out.extend(len.to_be_bytes());
        out.extend_from_slice(s.as_bytes());
        return;
    }
    let start = out.len();
    out.extend([0, 0]);
    let mut len = 0u16;
    for c in s.chars() {
        let whole = out.len();
        for &unit in c.encode_utf16(&mut [0; 2]).iter() {
            write_unit(unit, out);
        }
        let Ok(fits) = u16::try_from(out.len() - start - 2) else {
            out.truncate(whole);
            break;
        };
        len = fits;
    }
    out[start..start + 2].copy_from_slice(&len.to_be_bytes());
}

/// Whether the bytes are ASCII without a zero byte, which modified UTF-8 holds as they are.
fn is_plain(bytes: &[u8]) -> bool {
    // No early exit, so that the compiler checks many bytes at once.
    bytes
        .iter()
        .fold(true, |plain, &b| plain & matches!(b, 0x01..=0x7f))
}

/// One UTF-16 code unit in modified UTF-8.
fn write_unit(unit: u16, out: &mut Vec<u8>) {
    let [high, low] = unit.to_be_bytes();
    let six = |v: u16| 0x80 | (v.to_be_bytes()[1] & 0x3f);
    match unit {
        0x0001..=0x007f => out.push(low),
        0x0000 | 0x0080..=0x07ff => out.extend([0xc0 | (high << 2) | (low >> 6), six(unit)]),
        _ => out.extend([0xe0 | (high >> 4), six(unit >> 6), six(unit)]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cut inside a character makes a client disconnect (#657).
    #[test]
    fn a_string_too_long_to_send_is_cut_between_characters() {
        for (pad, c) in [("", "😀"), ("a", "😀"), ("", "é"), ("aaa", "€")] {
            let long = format!("{pad}{}", c.repeat(40_000));
            let mut out = Vec::new();
            write_string(&long, &mut out);
            let read = read_mutf8(&mut out.as_slice()).unwrap();
            assert!(long.starts_with(&read));
            assert!(out.len() - 2 > usize::from(u16::MAX) - 6);
        }
    }
}
