//! Text components: runs of text with a colour and a style.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! let line = text!("Ping number {}", 3).color("gold").bold();
//! assert_eq!(line.plain_text(), "Ping number 3");
//! ```

use alloc::boxed::Box;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

mod color;
mod extra;
pub(crate) mod wire;

pub use color::Rgb;
pub use extra::{Click, Content, Extra, Hover};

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

/// The name of each style bit in a component.
pub(crate) const STYLES: [(&str, u8); 5] = [
    ("bold", style::BOLD),
    ("italic", style::ITALIC),
    ("underlined", style::UNDERLINED),
    ("strikethrough", style::STRIKETHROUGH),
    ("obfuscated", style::OBFUSCATED),
];

/// A run of text with one style.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Span {
    /// The words.
    pub text: String,
    /// A colour name such as `gold`, or `None` for the default.
    pub color: Option<String>,
    /// Style bits, see [`style`].
    pub style: u8,
    /// Clicks, hovers and other parts that few spans have.
    pub extra: Option<Box<Extra>>,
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
            extra: None,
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

impl From<&String> for Text {
    fn from(s: &String) -> Self {
        Self::plain(s.as_str())
    }
}

impl From<&Self> for Text {
    fn from(text: &Self) -> Self {
        text.clone()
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
