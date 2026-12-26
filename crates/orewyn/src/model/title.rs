//! One part of what `/title` sends
//! ([ADR-0496](../../../../docs/adr/ADR-0496-message-and-sound-commands.md)).

use crate::model::text::Text;

/// A change to a client's title, one part at a time as vanilla sends it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum TitlePart {
    /// Shows the title, with the subtitle that the client holds.
    Title(Text),
    /// The line below the next title.
    Subtitle(Text),
    /// Fade in, stay and fade out of the titles to come, in ticks.
    Times([i32; 3]),
    /// Takes the title off the screen.
    Clear,
    /// Takes the title off the screen and restores the default times.
    Reset,
}
