//! Text components, reduced to what the server list and messages need.

mod component;
mod extra;
mod inside;
mod resolve;
mod wire;

pub use extra::{Click, Content, Extra, Hover, MessageClick, PluginClick};
pub(crate) use resolve::pretty;
pub use resolve::{DataSource, Filled, MAX_PAGE, Reader, Shown, fill};
pub use wire::KnownItem;

/// The style flags of a span, as bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Style(pub u8);

impl Style {
    /// Bold.
    pub const BOLD: u8 = 1;
    /// Italic.
    pub const ITALIC: u8 = 2;
    /// Underlined.
    pub const UNDERLINED: u8 = 4;
    /// Struck through.
    pub const STRIKETHROUGH: u8 = 8;
    /// Obfuscated: the client scrambles the characters, which animates on its own.
    pub const OBFUSCATED: u8 = 16;

    /// Whether every bit of `flag` is set.
    #[must_use]
    pub const fn has(self, flag: u8) -> bool {
        self.0 & flag == flag
    }
}

/// A run of text with one style.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Span {
    /// The characters.
    pub text: String,
    /// A colour name (`red`) or a `#rrggbb` value; `None` keeps the client's default.
    pub color: Option<String>,
    /// Bold, italic, underlined, struck through, obfuscated.
    pub style: Style,
    /// What the span does or shows besides, which few spans do.
    pub extra: Option<Box<Extra>>,
}

/// A text component: spans one after another.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Text {
    /// The spans, in order.
    pub spans: Vec<Span>,
}

impl Text {
    /// One unstyled span.
    #[must_use]
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            spans: vec![Span {
                text: text.into(),
                ..Span::default()
            }],
        }
    }

    /// One span that the client translates from a key.
    #[must_use]
    pub fn translated(key: impl Into<String>) -> Self {
        let extra = Extra {
            content: Content::Translate(Vec::new()),
            ..Extra::default()
        };
        Self {
            spans: vec![Span {
                text: key.into(),
                extra: Some(Box::new(extra)),
                ..Span::default()
            }],
        }
    }

    /// The text without styles.
    #[must_use]
    pub fn to_plain(&self) -> String {
        self.spans.iter().map(|s| s.text.as_str()).collect()
    }
}
