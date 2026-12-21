//! Text components: runs of text with a colour and a style, and parsers
//! for the formats that plugin authors write them in: [`mini`] for
//! MiniMessage-style tags, [`legacy`] for `&` codes, and [`gradient`].
//!
//! ```
//! use loam::prelude::*;
//!
//! let line = text!("Ping number {}", 3).color("gold").bold();
//! assert_eq!(line.plain_text(), "Ping number 3");
//! ```

use alloc::string::{String, ToString};
use alloc::vec::Vec;

mod color;
mod legacy;
mod mini;

pub use color::{Rgb, gradient};
pub use legacy::legacy;
pub use mini::mini;

/// The style bits of a [`Span`]: 1 bold, 2 italic, 4 underlined,
/// 8 strikethrough, 16 obfuscated.
pub mod style {
    /// Bold.
    pub const BOLD: u8 = 1;
    /// Italic.
    pub const ITALIC: u8 = 2;
    /// Underlined.
    pub const UNDERLINED: u8 = 4;
    /// Strikethrough.
    pub const STRIKETHROUGH: u8 = 8;
    /// Obfuscated.
    pub const OBFUSCATED: u8 = 16;
}

/// A run of text with one style.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Span {
    /// The words.
    pub text: String,
    /// A colour name such as `gold`, or `None` for the default.
    pub color: Option<String>,
    /// Style bits, see [`style`].
    pub style: u8,
}

/// A text: spans, one after another.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Text(pub Vec<Span>);

impl Text {
    /// A text of one plain span.
    #[must_use]
    pub fn plain(text: impl Into<String>) -> Self {
        Self(alloc::vec![Span {
            text: text.into(),
            color: None,
            style: 0,
        }])
    }

    /// Sets the colour of every span that has none.
    #[must_use]
    pub fn color(mut self, color: &str) -> Self {
        for span in self.0.iter_mut().filter(|s| s.color.is_none()) {
            span.color = Some(color.to_string());
        }
        self
    }

    /// Adds the style bits to every span.
    #[must_use]
    pub fn styled(mut self, bits: u8) -> Self {
        for span in &mut self.0 {
            span.style |= bits;
        }
        self
    }

    /// Makes every span bold.
    #[must_use]
    pub fn bold(self) -> Self {
        self.styled(style::BOLD)
    }

    /// Makes every span italic.
    #[must_use]
    pub fn italic(self) -> Self {
        self.styled(style::ITALIC)
    }

    /// Appends the spans of another text.
    #[must_use]
    pub fn then(mut self, other: Self) -> Self {
        self.0.extend(other.0);
        self
    }

    /// The words without colour and style.
    #[must_use]
    pub fn plain_text(&self) -> String {
        self.0.iter().map(|s| s.text.as_str()).collect()
    }

    /// The bytes that carry a text across a host contract: for each span its
    /// style bits, the colour's length (one byte, 0 for none) and bytes, then
    /// the text's length (four bytes, little-endian) and bytes.
    #[cfg_attr(
        not(loam_worlds),
        allow(dead_code, reason = "used by the display and menu calls")
    )]
    pub(crate) fn to_wire(&self) -> alloc::vec::Vec<u8> {
        let mut out = alloc::vec::Vec::new();
        for span in &self.0 {
            out.push(span.style);
            let color = span.color.as_deref().unwrap_or_default().as_bytes();
            let color = &color[..color.len().min(255)];
            out.push(u8::try_from(color.len()).unwrap_or(0));
            out.extend_from_slice(color);
            let text = span.text.as_bytes();
            out.extend_from_slice(&u32::try_from(text.len()).unwrap_or(0).to_le_bytes());
            out.extend_from_slice(text);
        }
        out
    }
}

impl From<&str> for Text {
    fn from(s: &str) -> Self {
        Self::plain(s)
    }
}

impl From<String> for Text {
    fn from(s: String) -> Self {
        Self::plain(s)
    }
}

/// Appends a span, or grows the last one when colour and style are the same.
fn push_span(out: &mut Text, text: String, color: Option<String>, style: u8) {
    if text.is_empty() {
        return;
    }
    match out.0.last_mut() {
        Some(last) if last.color == color && last.style == style => last.text.push_str(&text),
        _ => out.0.push(Span { text, color, style }),
    }
}

/// Builds a [`Text`] from a format string, like `format!`.
#[macro_export]
macro_rules! text {
    ($($arg:tt)*) => {
        $crate::text::Text::plain($crate::__private::format!($($arg)*))
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_keeps_an_existing_colour() {
        let t = Text::plain("a")
            .color("red")
            .then(Text::plain("b"))
            .color("blue");
        assert_eq!(t.0[0].color.as_deref(), Some("red"));
        assert_eq!(t.0[1].color.as_deref(), Some("blue"));
    }
}
