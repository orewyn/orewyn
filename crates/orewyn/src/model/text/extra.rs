//! What a span does or shows besides its words, colour and style.

use super::Text;

/// What a click on a span does.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Click {
    /// Sends this command as the player.
    Run(String),
    /// Puts this command into the chat field, for the player to send or change.
    Suggest(String),
    /// Asks the player to open this web address.
    Url(String),
    /// Copies this to the clipboard.
    Copy(String),
}

/// What the client shows while the mouse is over a span.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Hover {
    /// A text.
    Text(Text),
    /// The tooltip of an item.
    Item {
        /// The item's `namespace:path`.
        id: String,
        /// How many.
        count: u8,
    },
}

/// What the words of a span are.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Content {
    /// The characters as they are.
    #[default]
    Literal,
    /// A translation key that the client puts into its own language, with these arguments.
    Translate(Vec<Text>),
    /// A key binding such as `key.jump`, shown as the key that the player uses for it.
    Keybind,
}

/// The parts of a span that few spans have.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Extra {
    /// What a click does.
    pub click: Option<Click>,
    /// What the mouse shows.
    pub hover: Option<Hover>,
    /// What the words are.
    pub content: Content,
    /// What a shift-click puts into the chat field.
    pub insertion: Option<String>,
    /// The font, such as `minecraft:uniform`.
    pub font: Option<String>,
    /// The shadow colour, as `0xAARRGGBB`.
    pub shadow: Option<u32>,
}
