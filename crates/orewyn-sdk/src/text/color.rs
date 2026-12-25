//! Colours: the sixteen named colours and hex colours.

use alloc::format;
use alloc::string::String;

/// The sixteen named colours with their RGB value.
const NAMED: [(&str, Rgb); 16] = [
    ("black", Rgb(0x00, 0x00, 0x00)),
    ("dark_blue", Rgb(0x00, 0x00, 0xAA)),
    ("dark_green", Rgb(0x00, 0xAA, 0x00)),
    ("dark_aqua", Rgb(0x00, 0xAA, 0xAA)),
    ("dark_red", Rgb(0xAA, 0x00, 0x00)),
    ("dark_purple", Rgb(0xAA, 0x00, 0xAA)),
    ("gold", Rgb(0xFF, 0xAA, 0x00)),
    ("gray", Rgb(0xAA, 0xAA, 0xAA)),
    ("dark_gray", Rgb(0x55, 0x55, 0x55)),
    ("blue", Rgb(0x55, 0x55, 0xFF)),
    ("green", Rgb(0x55, 0xFF, 0x55)),
    ("aqua", Rgb(0x55, 0xFF, 0xFF)),
    ("red", Rgb(0xFF, 0x55, 0x55)),
    ("light_purple", Rgb(0xFF, 0x55, 0xFF)),
    ("yellow", Rgb(0xFF, 0xFF, 0x55)),
    ("white", Rgb(0xFF, 0xFF, 0xFF)),
];

/// A colour by its red, green and blue parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// A named colour such as `gold`, or a hex colour such as `#FFAA00`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        if let Some(hex) = name.strip_prefix('#') {
            let value = u32::from_str_radix(hex, 16)
                .ok()
                .filter(|_| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))?;
            let [_, red, green, blue] = value.to_be_bytes();
            return Some(Self(red, green, blue));
        }
        NAMED.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
    }

    /// The colour as the client reads it: `#rrggbb`.
    #[must_use]
    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }

    /// The colour `t` of the way to `to`, `t` from 0 to 1.
    #[must_use]
    pub fn mix(self, to: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        // The result lies between two u8 values, so the cast is exact after rounding.
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "see above"
        )]
        let part = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t + 0.5) as u8;
        Self(part(self.0, to.0), part(self.1, to.1), part(self.2, to.2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_names_and_hex() {
        assert_eq!(Rgb::parse("gold"), Some(Rgb(0xFF, 0xAA, 0x00)));
        assert_eq!(Rgb::parse("#0a0B0c"), Some(Rgb(10, 11, 12)));
        assert_eq!(Rgb::parse("#fff"), None);
        assert_eq!(Rgb::parse("#+12345"), None);
        assert_eq!(Rgb::parse("pink"), None);
    }
}
