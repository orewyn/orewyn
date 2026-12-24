//! `orewyn:player/message-click`.

use alloc::string::String;

use super::{Event, Raised};
use crate::handles::PlayerHandle;

/// `orewyn:player/message-click`: a click in a message, on a text made with
/// [`Text::on_click`](crate::text::Text::on_click). React to it. The host takes
/// only clicks that it offered to this player, as often and as long as the text says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerMessageClick {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The ID of the plugin that sent the message: compare it with your own.
    pub plugin: String,
    /// The plugin's number for the click.
    pub id: u32,
    /// The plugin's own data.
    pub data: String,
}

impl Event for PlayerMessageClick {
    const NAME: &'static str = "orewyn:player/message-click";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerMessageClick(p) => Some(p),
            _ => None,
        }
    }
}
