//! The UUID of a player or an entity.

use core::fmt;
use core::str::FromStr;

use alloc::string::String;

use serde::de::{Deserialize, Deserializer, Error as _};
use serde::ser::{Serialize, Serializer};

use crate::error::Error;

/// Where the hyphens of the written form are.
const HYPHENS: [usize; 4] = [8, 13, 18, 23];

/// A UUID, such as the one that names an entity.
///
/// It is written and serialized as 36 characters with four hyphens. The default is the nil
/// UUID, which is all zeros.
///
/// ```
/// use orewyn::Uuid;
///
/// let id: Uuid = "069a79f4-44e9-4726-a5be-fca90e38aaf5".parse()?;
/// assert_eq!(id.to_string(), "069a79f4-44e9-4726-a5be-fca90e38aaf5");
/// # Ok::<(), orewyn::prelude::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Uuid(pub u128);

impl fmt::Display for Uuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let v = self.0;
        write!(
            f,
            "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
            v >> 96,
            (v >> 80) & 0xffff,
            (v >> 64) & 0xffff,
            (v >> 48) & 0xffff,
            v & 0xffff_ffff_ffff
        )
    }
}

impl FromStr for Uuid {
    type Err = Error;

    /// Reads the 32 hex digits, with or without the four hyphens.
    fn from_str(text: &str) -> Result<Self, Error> {
        let wrong = || Error::new(alloc::format!("`{text}` is not a UUID"));
        let hyphened = text.len() == 36
            && text
                .bytes()
                .enumerate()
                .all(|(i, b)| (b == b'-') == HYPHENS.contains(&i));
        let digits = text.bytes().filter(|&b| !(hyphened && b == b'-'));
        let mut value = 0_u128;
        let mut count = 0;
        for byte in digits {
            let digit = char::from(byte).to_digit(16).ok_or_else(wrong)?;
            value = (value << 4) | u128::from(digit);
            count += 1;
        }
        if count == 32 {
            Ok(Self(value))
        } else {
            Err(wrong())
        }
    }
}

impl Uuid {
    /// A UUID that the instance sent as text. The instance writes only UUIDs, so the nil
    /// UUID stands for a text that does not read.
    pub(crate) fn sent(text: &str) -> Self {
        text.parse().unwrap_or_default()
    }

    /// A UUID that the instance sent as two halves.
    pub(crate) fn halves(high: u64, low: u64) -> Self {
        Self((u128::from(high) << 64) | u128::from(low))
    }
}

impl Serialize for Uuid {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Uuid {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use alloc::string::String;

    use super::Uuid;

    #[test]
    fn serde_writes_and_reads_the_form_with_hyphens() {
        let text = "\"069a79f4-44e9-4726-a5be-fca90e38aaf5\"";
        let uuid = Uuid(0x069a_79f4_44e9_4726_a5be_fca9_0e38_aaf5);
        let written: Result<String, _> = serde_json::to_string(&uuid);
        assert_eq!(written.ok().as_deref(), Some(text));
        assert_eq!(serde_json::from_str::<Uuid>(text).ok(), Some(uuid));
        assert!(serde_json::from_str::<Uuid>("\"Ann\"").is_err());
    }
}
