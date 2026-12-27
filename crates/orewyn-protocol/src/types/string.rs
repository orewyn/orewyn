//! Strings with a length limit.

use std::fmt;
use std::ops::Deref;

use crate::wire::{Decode, DecodeResult, Encode, read_str, write_str};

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
