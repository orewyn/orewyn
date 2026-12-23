//! The sidebar and teams: lines at the side of the screen, and the prefix,
//! suffix and colour of player names.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn board(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     let lines = [text!("Kills: {}", 3), Text::plain("Arena 1")];
//!     ctx.sidebar(player, &text!("Arena").color("gold"), &lines)?;
//!     let red = Team::new().prefix(text!("[Red] ").color("red")).color("red").member("Steve");
//!     ctx.team(player, "red", &red)
//! }
//! # let _ = board;
//! ```

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec::Vec;

use crate::text::Text;

/// A team as one player's client shows it: the prefix, the suffix and the
/// colour of its members' names.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Team {
    prefix: Text,
    suffix: Text,
    color: String,
    members: Vec<String>,
}

impl Team {
    /// A team with no prefix, suffix, colour or members.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Text before each member's name.
    #[must_use]
    pub fn prefix(mut self, prefix: Text) -> Self {
        self.prefix = prefix;
        self
    }

    /// Text after each member's name.
    #[must_use]
    pub fn suffix(mut self, suffix: Text) -> Self {
        self.suffix = suffix;
        self
    }

    /// One of the 16 chat colours, such as `red` or `dark_blue`.
    #[must_use]
    pub fn color(mut self, color: &str) -> Self {
        color.clone_into(&mut self.color);
        self
    }

    /// Adds a member by player name.
    #[must_use]
    pub fn member(mut self, name: &str) -> Self {
        self.members.push(name.into());
        self
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::vec::Vec;

    use super::Team;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::text::Text;
    use crate::world::host::display::write;

    impl Ctx {
        /// Shows the sidebar, or changes it: a title and at most 15 lines,
        /// top first. The sidebar is one place: the last call wins.
        ///
        /// # Errors
        ///
        /// When the handle is stale or there are more than 15 lines.
        pub fn sidebar(
            &mut self,
            player: PlayerHandle,
            title: &Text,
            lines: &[Text],
        ) -> Result<(), Error> {
            let mut wire = Vec::new();
            for line in lines {
                let bytes = line.to_wire();
                let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
                wire.extend_from_slice(&len.to_le_bytes());
                wire.extend_from_slice(&bytes);
            }
            Ok(write::sidebar(player.to_wit(), &title.to_wire(), &wire)?)
        }

        /// Takes the sidebar away.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn clear_sidebar(&mut self, player: PlayerHandle) -> Result<(), Error> {
            Ok(write::clear_sidebar(player.to_wit())?)
        }

        /// Adds a team on this player's client, or changes it. Each plugin
        /// names its own teams.
        ///
        /// # Errors
        ///
        /// When the handle is stale, the name is empty or longer than 32
        /// bytes, or the colour is not a chat colour.
        pub fn team(&mut self, player: PlayerHandle, name: &str, team: &Team) -> Result<(), Error> {
            let members = team.members.join("\n");
            Ok(write::team(
                player.to_wit(),
                name,
                &team.prefix.to_wire(),
                &team.suffix.to_wire(),
                &team.color,
                &members,
            )?)
        }

        /// Removes a team of this plugin from this player's client.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn remove_team(&mut self, player: PlayerHandle, name: &str) -> Result<(), Error> {
            Ok(write::remove_team(player.to_wit(), name)?)
        }
    }
}
