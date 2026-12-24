//! Strings with a length limit.

use std::fmt;
use std::ops::Deref;

use crate::protocol::codec::{Decode, Encode, read_len, take, write_len};
use crate::protocol::error::{DecodeError, DecodeResult};

use super::BoundsError;

/// A UTF-8 string of at most `MAX` UTF-16 code units, as vanilla counts them.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct BoundedString<const MAX: usize>(String);

impl<const MAX: usize> BoundedString<MAX> {
    /// Makes a bounded string.
    ///
    /// # Errors
    ///
    /// Fails if `s` has more than `MAX` UTF-16 code units.
    pub fn new(s: impl Into<String>) -> Result<Self, BoundsError> {
        let s = s.into();
        let len = s.encode_utf16().count();
        if len > MAX {
            return Err(BoundsError {
                what: "string",
                len,
                max: MAX,
            });
        }
        Ok(Self(s))
    }

    /// Makes a bounded string, cutting `s` to fit.
    #[must_use]
    pub fn truncated(s: &str) -> Self {
        let mut units = 0usize;
        let mut end = 0;
        for (i, c) in s.char_indices() {
            units = units.saturating_add(c.len_utf16());
            if units > MAX {
                break;
            }
            end = i.saturating_add(c.len_utf8());
        }
        Self(s.get(..end).unwrap_or_default().to_owned())
    }

    /// The string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns the inner string.
    #[must_use]
    pub fn into_string(self) -> String {
        self.0
    }
}

impl<const MAX: usize> Deref for BoundedString<MAX> {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl<const MAX: usize> fmt::Debug for BoundedString<MAX> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

impl<const MAX: usize> fmt::Display for BoundedString<MAX> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl<const MAX: usize> TryFrom<&str> for BoundedString<MAX> {
    type Error = BoundsError;
    fn try_from(s: &str) -> Result<Self, BoundsError> {
        Self::new(s)
    }
}

impl<const MAX: usize> TryFrom<String> for BoundedString<MAX> {
    type Error = BoundsError;
    fn try_from(s: String) -> Result<Self, BoundsError> {
        Self::new(s)
    }
}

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
    let s = std::str::from_utf8(bytes)
        .map_err(|_| DecodeError::new(crate::protocol::error::DecodeErrorKind::InvalidUtf8))?;
    let units = s.encode_utf16().count();
    if units > max {
        return Err(DecodeError::too_long("string", units, max));
    }
    Ok(s.to_owned())
}

impl<const MAX: usize> Encode for BoundedString<MAX> {
    fn encode(&self, out: &mut Vec<u8>) {
        write_str(out, &self.0);
    }
}

impl<const MAX: usize> Decode for BoundedString<MAX> {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        read_str(input, MAX).map(Self)
    }
}
