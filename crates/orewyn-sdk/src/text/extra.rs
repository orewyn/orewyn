//! What a span does or shows besides its words, colour and style: clicks,
//! hovers, translations, key bindings, fonts and shadows.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::time::Duration;

use super::{Rgb, Span, Text};

/// What a click on a span does.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Click {
    /// Sends this command as the player.
    Run(String),
    /// Puts this command into the chat field, for the player to send or change.
    Suggest(String),
    /// Asks the player to open this `http` or `https` address.
    Url(String),
    /// Copies this to the clipboard.
    Copy(String),
    /// Raises `orewyn:player/message-click` for the plugin that sent the message.
    Plugin {
        /// The plugin's number for the click.
        id: u32,
        /// The plugin's own data, at most 256 bytes. The client never sees it.
        data: String,
        /// How often the player can click, at least 1.
        uses: u16,
        /// For how long, at most a day.
        lasts: Duration,
    },
}

/// What the client shows while the mouse is over a span.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Hover {
    /// A text.
    Text(Text),
    /// The tooltip of an item.
    Item {
        /// The item, such as `diamond`.
        id: String,
        /// How many, 1 to 99.
        count: u8,
    },
}

/// What the words of a span are.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Content {
    /// The characters as they are.
    #[default]
    Literal,
    /// A translation key that the client puts into its own language, with these arguments.
    Translate(Vec<Text>),
    /// A key binding such as `key.jump`, shown as the key that the player uses for it.
    Keybind,
}

/// The parts of a [`Span`] that few spans have. The host refuses a part that
/// the client cannot read, such as an address that is not `http`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
// twin type: `Click`, `Hover` and `Content` are the SDK's own types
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

impl Span {
    pub(super) fn extra_mut(&mut self) -> &mut Extra {
        self.extra.get_or_insert_with(Box::default)
    }
}

impl Text {
    /// A text that the client translates from a key into its own language,
    /// with these arguments.
    ///
    /// ```
    /// use orewyn::text::Text;
    ///
    /// let died = Text::translate("death.attack.lava", [Text::plain("Ann")]);
    /// let jump = Text::plain("Press ").then(Text::keybind("key.jump"));
    /// ```
    #[must_use]
    pub fn translate(key: impl Into<String>, with: impl IntoIterator<Item = Self>) -> Self {
        let mut text = Self::plain(key);
        let with: Vec<Self> = with.into_iter().collect();
        for span in &mut text.0 {
            span.extra_mut().content = Content::Translate(with.clone());
        }
        text
    }

    /// The key that the player uses for a binding, such as `key.jump`.
    #[must_use]
    pub fn keybind(binding: impl Into<String>) -> Self {
        let mut text = Self::plain(binding);
        for span in &mut text.0 {
            span.extra_mut().content = Content::Keybind;
        }
        text
    }

    /// Sets a part of every span that has none.
    fn fill<T: Clone>(mut self, value: &T, part: fn(&mut Extra) -> &mut Option<T>) -> Self {
        for span in &mut self.0 {
            part(span.extra_mut()).get_or_insert_with(|| value.clone());
        }
        self
    }

    fn click(self, click: &Click) -> Self {
        self.fill(click, |e| &mut e.click)
    }

    /// A click sends this command as the player, for example `/spawn`.
    #[must_use]
    pub fn run_command(self, command: impl Into<String>) -> Self {
        self.click(&Click::Run(command.into()))
    }

    /// A click puts this command into the chat field.
    #[must_use]
    pub fn suggest_command(self, command: impl Into<String>) -> Self {
        self.click(&Click::Suggest(command.into()))
    }

    /// A click asks the player to open this `http` or `https` address.
    #[must_use]
    pub fn open_url(self, url: impl Into<String>) -> Self {
        self.click(&Click::Url(url.into()))
    }

    /// A click copies this to the clipboard.
    #[must_use]
    pub fn copy_to_clipboard(self, words: impl Into<String>) -> Self {
        self.click(&Click::Copy(words.into()))
    }

    /// A click raises `orewyn:player/message-click` with `id` and `data`, at most
    /// `uses` times within `lasts`. Only in a message that you send with
    /// [`Ctx::tell_styled`](crate::Ctx::tell_styled), and only for its receiver.
    ///
    /// ```
    /// use core::time::Duration;
    /// use orewyn::text::Text;
    ///
    /// let accept = Text::plain("[Accept]").on_click(1, "duel:Bob", 1, Duration::from_secs(30));
    /// ```
    #[must_use]
    pub fn on_click(self, id: u32, data: impl Into<String>, uses: u16, lasts: Duration) -> Self {
        self.click(&Click::Plugin {
            id,
            data: data.into(),
            uses,
            lasts,
        })
    }

    /// The mouse over the words shows this text.
    #[must_use]
    pub fn hover(self, shown: impl Into<Self>) -> Self {
        self.fill(&Hover::Text(shown.into()), |e| &mut e.hover)
    }

    /// The mouse over the words shows the tooltip of `count` of an item.
    #[must_use]
    pub fn hover_item(self, id: impl Into<String>, count: u8) -> Self {
        let id = id.into();
        self.fill(&Hover::Item { id, count }, |e| &mut e.hover)
    }

    /// A shift-click puts these words into the chat field.
    #[must_use]
    pub fn insertion(self, words: impl Into<String>) -> Self {
        self.fill(&words.into(), |e| &mut e.insertion)
    }

    /// The font, such as `uniform` or one of a resource pack.
    #[must_use]
    pub fn font(self, font: impl Into<String>) -> Self {
        self.fill(&font.into(), |e| &mut e.font)
    }

    /// The colour of the shadow, `alpha` 255 for a solid one.
    #[must_use]
    pub fn shadow(self, Rgb(red, green, blue): Rgb, alpha: u8) -> Self {
        let argb = u32::from_be_bytes([alpha, red, green, blue]);
        self.fill(&argb, |e| &mut e.shadow)
    }
}
