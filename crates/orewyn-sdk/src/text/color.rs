//! Colours: the sixteen named colours, hex colours, and gradients.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{Span, Text};

/// The sixteen named colours with their legacy code and their RGB value.
pub(super) const NAMED: [(&str, char, Rgb); 16] = [
    ("black", '0', Rgb(0x00, 0x00, 0x00)),
    ("dark_blue", '1', Rgb(0x00, 0x00, 0xAA)),
    ("dark_green", '2', Rgb(0x00, 0xAA, 0x00)),
    ("dark_aqua", '3', Rgb(0x00, 0xAA, 0xAA)),
    ("dark_red", '4', Rgb(0xAA, 0x00, 0x00)),
    ("dark_purple", '5', Rgb(0xAA, 0x00, 0xAA)),
    ("gold", '6', Rgb(0xFF, 0xAA, 0x00)),
    ("gray", '7', Rgb(0xAA, 0xAA, 0xAA)),
    ("dark_gray", '8', Rgb(0x55, 0x55, 0x55)),
    ("blue", '9', Rgb(0x55, 0x55, 0xFF)),
    ("green", 'a', Rgb(0x55, 0xFF, 0x55)),
    ("aqua", 'b', Rgb(0x55, 0xFF, 0xFF)),
    ("red", 'c', Rgb(0xFF, 0x55, 0x55)),
    ("light_purple", 'd', Rgb(0xFF, 0x55, 0xFF)),
    ("yellow", 'e', Rgb(0xFF, 0xFF, 0x55)),
    ("white", 'f', Rgb(0xFF, 0xFF, 0xFF)),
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
        NAMED
            .iter()
            .find(|(n, _, _)| *n == name)
            .map(|(_, _, c)| *c)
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

/// A colour name or hex colour that the client accepts, or `None`.
pub(super) fn color_name(s: &str) -> Option<String> {
    Rgb::parse(s).map(|c| {
        NAMED
            .iter()
            .find(|(n, _, _)| *n == s)
            .map_or_else(|| c.hex(), |(n, _, _)| String::from(*n))
    })
}

/// `words` with each character coloured along a gradient through `stops`,
/// in style `style`. One stop colours every character with it; no stops
/// leave the text uncoloured.
///
/// ```
/// use orewyn::text::{Rgb, gradient};
///
/// let t = gradient("orewyn", &[Rgb(0xFF, 0x00, 0x00), Rgb(0x00, 0x00, 0xFF)], 0);
/// assert_eq!(t.0.first().and_then(|s| s.color.as_deref()), Some("#ff0000"));
/// assert_eq!(t.0.last().and_then(|s| s.color.as_deref()), Some("#0000ff"));
/// ```
#[must_use]
pub fn gradient(words: &str, stops: &[Rgb], style: u8) -> Text {
    let chars: Vec<char> = words.chars().collect();
    let span = |text: String, color: Option<String>| Span {
        text,
        color,
        style,
        extra: None,
    };
    let Some(last) = chars.len().checked_sub(1).filter(|_| stops.len() > 1) else {
        let color = stops.first().map(|c| c.hex());
        return Text(alloc::vec![span(chars.into_iter().collect(), color)]);
    };
    let mut out = Vec::with_capacity(chars.len());
    for (i, ch) in chars.into_iter().enumerate() {
        let color = along(stops, i, last.max(1));
        out.push(span(String::from(ch), Some(color.hex())));
    }
    Text(out)
}

/// The colour at step `i` of `n` along the stops.
#[allow(clippy::cast_precision_loss, reason = "text lengths are small")]
fn along(stops: &[Rgb], i: usize, n: usize) -> Rgb {
    let pos = i as f32 / n as f32 * (stops.len() - 1) as f32;
    // pos is in 0..=stops.len()-1, so the cast is exact after floor.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "see above"
    )]
    let k = (pos as usize).min(stops.len() - 2);
    stops[k].mix(stops[k + 1], pos - k as f32)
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

    #[test]
    fn gradient_passes_through_the_middle_stop() {
        let stops = [Rgb(0, 0, 0), Rgb(200, 0, 0), Rgb(0, 0, 0)];
        let t = gradient("abcde", &stops, 1);
        assert_eq!(t.0[2].color.as_deref(), Some("#c80000"));
        assert!(t.0.iter().all(|s| s.style == 1));
        assert_eq!(t.plain_text(), "abcde");
    }

    #[test]
    fn short_gradients_do_not_divide_by_zero() {
        assert_eq!(
            gradient("", &[Rgb(1, 2, 3), Rgb(4, 5, 6)], 0).plain_text(),
            ""
        );
        let one = gradient("a", &[Rgb(1, 2, 3), Rgb(4, 5, 6)], 0);
        assert_eq!(one.0[0].color.as_deref(), Some("#010203"));
        assert_eq!(gradient("ab", &[], 0).0[0].color, None);
    }
}
