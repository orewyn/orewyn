//! The sidebar, teams and numbers beside names. These are lines at the side of the
//! screen. They are also the prefix, suffix, colour and rules of player names, and numbers
//! under names and in the tab list.
//!
//! ```
//! use orewyn::display::Who;
//! use orewyn::prelude::*;
//!
//! fn board(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     let lines = [text!("Kills: {}", 3), Text::plain("Arena 1")];
//!     ctx.sidebar(player, &text!("Arena").color("gold"), &lines)?;
//!     let red = Team::new().prefix(text!("[Red] ").color("red")).color("red").member("Steve");
//!     ctx.team(player, "red", &red.collides_with(Who::OtherTeams))?;
//!     ctx.below_name(player, &text!("HP"), &[("Steve", 20)])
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
    name_tags: Who,
    collision: Who,
    see_invisible: bool,
}

/// Which players a team rule covers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Who {
    /// Every player.
    #[default]
    Everyone,
    /// No player.
    Nobody,
    /// The team's members.
    OwnTeam,
    /// Players who are not in the team.
    OtherTeams,
}

#[cfg(orewyn_worlds)]
impl Who {
    pub(crate) fn wire(self) -> &'static str {
        match self {
            Self::Everyone => "always",
            Self::Nobody => "never",
            Self::OwnTeam => "own-team",
            Self::OtherTeams => "other-teams",
        }
    }

    pub(crate) fn from_wire(name: &str) -> Self {
        match name {
            "never" => Self::Nobody,
            "own-team" => Self::OwnTeam,
            "other-teams" => Self::OtherTeams,
            _ => Self::Everyone,
        }
    }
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

    /// Who sees the members' name tags. It is everyone unless set.
    #[must_use]
    pub fn name_tags(mut self, seen_by: Who) -> Self {
        self.name_tags = seen_by;
        self
    }

    /// Whom the members push and are pushed by. It is everyone unless set.
    #[must_use]
    pub fn collides_with(mut self, who: Who) -> Self {
        self.collision = who;
        self
    }

    /// Lets members see each other when invisible.
    #[must_use]
    pub fn see_invisible(mut self) -> Self {
        self.see_invisible = true;
        self
    }
}

#[cfg(orewyn_worlds)]
mod scores;

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::vec::Vec;

    use super::{Team, Who};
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
            let wire = texts(lines.iter());
            Ok(write::sidebar(player.to_wit(), &title.to_wire(), &wire)?)
        }

        /// The same as [`Ctx::sidebar`], with a text of its own at the right
        /// of each line, where a score shows. An empty text shows nothing.
        ///
        /// # Errors
        ///
        /// When the handle is stale or there are more than 15 lines.
        pub fn scored_sidebar(
            &mut self,
            player: PlayerHandle,
            title: &Text,
            lines: &[(Text, Text)],
        ) -> Result<(), Error> {
            let left = texts(lines.iter().map(|l| &l.0));
            let right = texts(lines.iter().map(|l| &l.1));
            Ok(write::scored_sidebar(
                player.to_wit(),
                &title.to_wire(),
                &left,
                &right,
            )?)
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
            let (prefix, suffix) = (team.prefix.to_wire(), team.suffix.to_wire());
            let player = player.to_wit();
            if (team.name_tags, team.collision) == (Who::Everyone, Who::Everyone)
                && !team.see_invisible
            {
                return Ok(write::team(
                    player,
                    name,
                    &prefix,
                    &suffix,
                    &team.color,
                    &members,
                )?);
            }
            Ok(write::ruled_team(
                player,
                name,
                &prefix,
                &suffix,
                &team.color,
                &members,
                team.name_tags.wire(),
                team.collision.wire(),
                team.see_invisible,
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

    /// Texts as `host:display` takes a list of them.
    fn texts<'a>(texts: impl Iterator<Item = &'a Text>) -> Vec<u8> {
        let mut wire = Vec::new();
        for text in texts {
            let bytes = text.to_wire();
            let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
            wire.extend_from_slice(&len.to_le_bytes());
            wire.extend_from_slice(&bytes);
        }
        wire
    }
}
