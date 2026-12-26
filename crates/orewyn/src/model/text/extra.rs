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
    /// Tells a plugin that the player clicked.
    Plugin(Box<PluginClick>),
}

/// A click that a plugin hears
/// ([ADR-0357](../../../../../docs/adr/ADR-0357-message-clicks.md)). Only the edge
/// sends it to the client, as a number that says nothing else.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginClick {
    /// The plugin that sent the message; empty until the host stamps it.
    pub plugin: String,
    /// The plugin's number for the click.
    pub id: u32,
    /// The plugin's own data.
    pub data: String,
    /// How often the player can click.
    pub uses: u16,
    /// For how long, in milliseconds.
    pub millis: u32,
    /// The number that the client sends back; 0 until the edge offers the click.
    pub token: i64,
}

#[cfg(feature = "instance")]
impl Text {
    /// Calls `f` on each plugin click that the client can click: hover texts
    /// cannot be clicked.
    pub(crate) fn each_plugin_click(&mut self, f: &mut dyn FnMut(&mut PluginClick)) {
        for extra in self.spans.iter_mut().filter_map(|s| s.extra.as_deref_mut()) {
            if let Some(Click::Plugin(click)) = &mut extra.click {
                f(click);
            }
            if let Content::Translate(args) = &mut extra.content {
                for arg in args {
                    arg.each_plugin_click(f);
                }
            }
        }
    }

    /// Says which plugin hears the clicks of this message. A hover text cannot
    /// be clicked, so it loses its clicks.
    pub(crate) fn stamp_clicks(&mut self, plugin: &str) {
        self.each_plugin_click(&mut |click| plugin.clone_into(&mut click.plugin));
        for extra in self.spans.iter_mut().filter_map(|s| s.extra.as_deref_mut()) {
            if let Some(Hover::Text(shown)) = &mut extra.hover {
                shown.drop_plugin_clicks();
            }
        }
    }

    /// Takes the plugin clicks out: only a sent message offers them, so no
    /// other text carries one over the link.
    pub(crate) fn drop_plugin_clicks(&mut self) {
        for extra in self.spans.iter_mut().filter_map(|s| s.extra.as_deref_mut()) {
            if matches!(extra.click, Some(Click::Plugin(_))) {
                extra.click = None;
            }
            if let Some(Hover::Text(shown)) = &mut extra.hover {
                shown.drop_plugin_clicks();
            }
            if let Content::Translate(args) = &mut extra.content {
                args.iter_mut().for_each(Self::drop_plugin_clicks);
            }
        }
    }

    /// Whether a click in this text tells a plugin.
    pub(crate) fn has_plugin_click(&self) -> bool {
        self.spans.iter().filter_map(|s| s.extra.as_deref()).any(|e| {
            matches!(e.click, Some(Click::Plugin(_)))
                || matches!(&e.content, Content::Translate(args) if args.iter().any(Self::has_plugin_click))
        })
    }
}

/// A plugin click that the player used, once.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MessageClick {
    /// The plugin that sent the message.
    pub plugin: String,
    /// The plugin's number for the click.
    pub id: u32,
    /// The plugin's own data.
    pub data: String,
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
