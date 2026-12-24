//! Resource identifiers.

use std::fmt;

use crate::protocol::codec::{Decode, Encode};
use crate::protocol::error::{DecodeError, DecodeResult};

use super::string::{read_str, write_str};

/// A resource identifier: `namespace:path`.
///
/// Decoding accepts a bare path (namespace `minecraft`), like vanilla.
/// Encoding always writes both parts, like vanilla.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Identifier {
    text: String,
    colon: usize,
}

impl Identifier {
    /// The longest identifier, in characters.
    pub const MAX_LEN: usize = 32767;

    /// Parses `namespace:path` or a bare path.
    ///
    /// # Errors
    ///
    /// Fails if a character is not allowed.
    pub fn new(s: &str) -> Result<Self, DecodeError> {
        let (ns, path) = s.split_once(':').unwrap_or(("minecraft", s));
        let ns = if ns.is_empty() { "minecraft" } else { ns };
        let ns_ok = ns
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.'));
        let path_ok = path
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.' | b'/'));
        if !ns_ok || !path_ok {
            return Err(DecodeError::malformed(
                "identifier",
                "character not allowed",
            ));
        }
        Ok(Self {
            text: format!("{ns}:{path}"),
            colon: ns.len(),
        })
    }

    /// An identifier in the `minecraft` namespace.
    ///
    /// # Errors
    ///
    /// Fails if a character of `path` is not allowed.
    pub fn minecraft(path: &str) -> Result<Self, DecodeError> {
        Self::new(&format!("minecraft:{path}"))
    }

    /// The namespace.
    #[must_use]
    pub fn namespace(&self) -> &str {
        self.text.get(..self.colon).unwrap_or_default()
    }

    /// The path.
    #[must_use]
    pub fn path(&self) -> &str {
        self.text
            .get(self.colon.saturating_add(1)..)
            .unwrap_or_default()
    }

    /// The full `namespace:path` text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }
}

impl fmt::Debug for Identifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.text, f)
    }
}

impl fmt::Display for Identifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl Encode for Identifier {
    fn encode(&self, out: &mut Vec<u8>) {
        write_str(out, &self.text);
    }
}

impl Decode for Identifier {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        let s = read_str(input, Self::MAX_LEN)?;
        Self::new(&s)
    }
}
