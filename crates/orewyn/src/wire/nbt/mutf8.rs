//! Reading Java's modified UTF-8, as NBT strings use it. The writer is shared with plugins:
//! `orewyn_shared::world::tag::binary::write_string`.

use crate::wire::codec::{Decode, take};
use crate::wire::error::{DecodeError, DecodeErrorKind, DecodeResult};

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

#[cfg(test)]
mod tests {
    use super::*;
    use orewyn_shared::world::tag::binary::write_string;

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
