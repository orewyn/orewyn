//! Strings on the wire.

use crate::wire::codec::{read_len, take, write_len};
use crate::wire::error::{DecodeError, DecodeErrorKind, DecodeResult};

/// Writes a string with a VarInt byte-length prefix.
pub fn write_str(out: &mut Vec<u8>, s: &str) {
    write_len(out, s.len());
    out.extend_from_slice(s.as_bytes());
}

/// Reads a string of at most `max` UTF-16 code units.
///
/// # Errors
///
/// Fails if the byte length is over `3 * max`, the bytes are not UTF-8, or
/// the string has more than `max` UTF-16 code units.
pub fn read_str(input: &mut &[u8], max: usize) -> DecodeResult<String> {
    let len = read_len(input, max.saturating_mul(3), 1, "string bytes")?;
    let bytes = take(input, len)?;
    let s =
        std::str::from_utf8(bytes).map_err(|_| DecodeError::new(DecodeErrorKind::InvalidUtf8))?;
    let units = s.encode_utf16().count();
    if units > max {
        return Err(DecodeError::too_long("string", units, max));
    }
    Ok(s.to_owned())
}
