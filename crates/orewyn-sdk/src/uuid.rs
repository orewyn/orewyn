//! The UUID of a player or an entity.

use core::fmt;
use core::str::FromStr;

use crate::error::Error;

/// Where the hyphens of the written form are.
const HYPHENS: [usize; 4] = [8, 13, 18, 23];

/// A UUID, such as the one that names an entity.
///
/// ```
/// use orewyn::Uuid;
///
/// let id: Uuid = "069a79f4-44e9-4726-a5be-fca90e38aaf5".parse()?;
/// assert_eq!(id.to_string(), "069a79f4-44e9-4726-a5be-fca90e38aaf5");
/// # Ok::<(), orewyn::prelude::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
