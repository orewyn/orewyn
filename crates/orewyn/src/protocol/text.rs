//! Text components (network NBT) and JSON text.

use crate::protocol::types::{BoundedString, BoundsError};
use crate::wire::codec::{Decode, Encode};
use crate::wire::error::{DecodeError, DecodeResult};
use crate::wire::nbt::{Nbt, NbtCompound};

/// A chat text component, sent as network NBT.
///
/// The root is a string (plain text), a compound or a list, as vanilla
/// allows. ponytail: the component is kept as NBT, not as a typed tree;
/// upgrade to a typed model when chat formatting arrives (0.2.4).
#[derive(Debug, Clone, PartialEq)]
pub struct TextComponent(Nbt);

impl TextComponent {
    /// Plain text with no style.
    #[must_use]
    pub fn plain(text: impl Into<String>) -> Self {
        Self(Nbt::String(text.into()))
    }

    /// Text with a colour name, such as `red`.
    #[must_use]
    pub fn colored(text: impl Into<String>, color: &str) -> Self {
        Self(Nbt::Compound(
            NbtCompound::new()
                .with("text", Nbt::String(text.into()))
                .with("color", Nbt::String(color.to_owned())),
        ))
    }

    /// Text that the client translates, such as `multiplayer.disconnect.kicked`.
    #[must_use]
    pub fn translated(key: &str) -> Self {
        Self(Nbt::Compound(
            NbtCompound::new().with("translate", Nbt::String(key.to_owned())),
        ))
    }

    /// Wraps NBT as a component.
    ///
    /// # Errors
    ///
    /// Fails if the root is not a string, compound or list.
    pub fn from_nbt(nbt: Nbt) -> Result<Self, DecodeError> {
        match nbt {
            Nbt::String(_) | Nbt::Compound(_) | Nbt::List(_) => Ok(Self(nbt)),
            _ => Err(DecodeError::malformed(
                "text component",
                "root must be a string, compound or list",
            )),
        }
    }

    /// The NBT form.
    #[must_use]
    pub const fn as_nbt(&self) -> &Nbt {
        &self.0
    }

    /// The text of a plain or simple component, without style.
    #[must_use]
    pub fn plain_text(&self) -> Option<&str> {
        match &self.0 {
            Nbt::String(s) => Some(s),
            Nbt::Compound(c) => c.get("text").and_then(Nbt::as_str),
            _ => None,
        }
    }
}

impl Encode for TextComponent {
    fn encode(&self, out: &mut Vec<u8>) {
        self.0.encode(out);
    }
}

impl Decode for TextComponent {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        Self::from_nbt(Nbt::decode(input)?)
    }
}

/// A JSON document in a string of at most `MAX` UTF-16 code units, for the
/// places where the protocol still uses JSON (status response, login
/// disconnect). The text is kept as sent, so it re-encodes to the same bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonText<const MAX: usize>(BoundedString<MAX>);

impl<const MAX: usize> JsonText<MAX> {
    /// Serialises a JSON value.
    ///
    /// # Errors
    ///
    /// Fails if the JSON text is longer than `MAX`.
    pub fn from_value(value: &serde_json::Value) -> Result<Self, BoundsError> {
        BoundedString::new(value.to_string()).map(Self)
    }

    /// Parses the JSON. It is valid: decoding checked it.
    #[must_use]
    pub fn value(&self) -> serde_json::Value {
        serde_json::from_str(self.0.as_str()).unwrap_or(serde_json::Value::Null)
    }

    /// The JSON text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl<const MAX: usize> Encode for JsonText<MAX> {
    fn encode(&self, out: &mut Vec<u8>) {
        self.0.encode(out);
    }
}

impl<const MAX: usize> Decode for JsonText<MAX> {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        let s = BoundedString::<MAX>::decode(input)?;
        serde_json::from_str::<serde_json::Value>(s.as_str())
            .map_err(|_| DecodeError::malformed("JSON text", "not valid JSON"))?;
        Ok(Self(s))
    }
}
