//! Text components, reduced to what the server list and messages need.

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

/// A command that a click on a span puts into the chat field, for the player to send or change.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Suggestion {
    /// The command, with its `/`.
    pub command: String,
    /// The translation key of what the client shows while the mouse is over the span.
    pub hint: String,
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
    /// What a click suggests. Only the kernel's own messages set it: a plugin contract does
    /// not carry it.
    pub suggests: Option<Suggestion>,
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

    /// Reads the bytes that carry a text across a host contract (the SDK
    /// writes them): for each span its style bits, the colour's length (one
    /// byte, 0 for none) and bytes, then the text's length (four bytes,
    /// little-endian) and bytes.
    ///
    /// # Errors
    ///
    /// Bytes that end inside a span, or that are not UTF-8.
    pub fn from_wire(mut bytes: &[u8]) -> Result<Self, String> {
        fn take<'a>(b: &mut &'a [u8], n: usize) -> Result<&'a [u8], String> {
            let (head, rest) = b.split_at_checked(n).ok_or("the text ends inside a span")?;
            *b = rest;
            Ok(head)
        }
        fn utf8(b: &[u8]) -> Result<String, String> {
            String::from_utf8(b.to_vec()).map_err(|_| "the text is not UTF-8".to_owned())
        }
        let mut spans = Vec::new();
        while !bytes.is_empty() {
            let head = take(&mut bytes, 2)?;
            let (style, color_len) = (head[0], usize::from(head[1]));
            let color = utf8(take(&mut bytes, color_len)?)?;
            let len = take(&mut bytes, 4)?;
            let len = u32::from_le_bytes([len[0], len[1], len[2], len[3]]) as usize;
            let text = utf8(take(&mut bytes, len)?)?;
            spans.push(Span {
                text,
                color: (!color.is_empty()).then_some(color),
                style: Style(style),
                suggests: None,
            });
        }
        Ok(Self { spans })
    }

    /// The text without styles.
    #[must_use]
    pub fn to_plain(&self) -> String {
        self.spans.iter().map(|s| s.text.as_str()).collect()
    }
}
