//! The calls of `host:scoreboard` about teams.

use alloc::string::String;
use alloc::vec::Vec;

use super::calls::{bytes, entry};
use super::{Team, TeamInfo, Who};
use crate::ctx::Ctx;
use crate::error::Error;
use crate::text::Text;
use crate::text::wire::read_text;
use crate::world::host::scoreboard::{read, write};

impl Ctx {
    /// Adds a team to the instance, or changes it and keeps its members. A name is one word
    /// of at most 128 bytes. The instance holds at most 256.
    ///
    /// # Errors
    ///
    /// The name, the colour or a text is not allowed.
    pub fn set_instance_team(&mut self, name: &str, team: &Team) -> Result<(), Error> {
        let title = team.title.clone().unwrap_or_else(|| Text::plain(name));
        write::set_team(
            name,
            &title.to_wire(),
            &team.prefix.to_wire(),
            &team.suffix.to_wire(),
            &team.color,
            team.name_tags.wire(),
            team.collision.wire(),
            team.friendly_fire,
            team.see_invisible,
        )
        .map_err(Error::new)?;
        write::set_death_messages(name, team.death_messages.wire()).map_err(Error::new)
    }

    /// Removes a team of the instance.
    ///
    /// # Errors
    ///
    /// The name is not allowed.
    pub fn remove_instance_team(&mut self, name: &str) -> Result<(), Error> {
        write::remove_team(name).map_err(Error::new)
    }

    /// Puts a holder, which is a player's name or the UUID of an entity, in a team, and
    /// takes it out of its old one. The selector option `team` reads it.
    ///
    /// # Errors
    ///
    /// The holder or the team's name is not allowed.
    pub fn add_team_member(&mut self, team: &str, holder: &str) -> Result<(), Error> {
        write::join_team(team, holder).map_err(Error::new)
    }

    /// Takes a holder out of its team.
    ///
    /// # Errors
    ///
    /// The holder is not allowed.
    pub fn remove_team_member(&mut self, holder: &str) -> Result<(), Error> {
        write::leave_team(holder).map_err(Error::new)
    }

    /// The teams of the instance, sorted by name.
    ///
    /// # Errors
    ///
    /// The read fails.
    pub fn instance_teams(&self) -> Result<Vec<TeamInfo>, Error> {
        let packed = read::styled_teams().map_err(Error::new)?;
        let mut list = packed.as_slice();
        core::iter::from_fn(|| team(&mut list))
            .map(|mut team| {
                let who = read::death_messages(&team.name).map_err(Error::new)?;
                team.death_messages = Who::from_wire(&who);
                Ok(team)
            })
            .collect()
    }

    /// The team of a holder, `None` when it is in none.
    ///
    /// # Errors
    ///
    /// The read fails.
    pub fn team_of(&self, holder: &str) -> Result<Option<String>, Error> {
        let name = read::team_of(holder).map_err(Error::new)?;
        Ok(Some(name).filter(|n| !n.is_empty()))
    }

    /// The holders in a team, sorted.
    ///
    /// # Errors
    ///
    /// The read fails.
    pub fn team_members(&self, team: &str) -> Result<Vec<String>, Error> {
        let packed = read::team_members(team).map_err(Error::new)?;
        let mut list = packed.as_slice();
        let members = core::iter::from_fn(|| entry(&mut list, 0));
        Ok(members.map(|(member, _)| member).collect())
    }

    /// Says something to the players of a team who are online on this instance. Needs
    /// `host:players/state` and `host:display/write` too.
    ///
    /// # Errors
    ///
    /// A read fails or a permission is missing.
    pub fn send_team_message(&mut self, team: &str, text: impl Into<Text>) -> Result<(), Error> {
        let members = self.team_members(team)?;
        let text = text.into();
        for player in self.online_players()? {
            if members.binary_search(&self.player_name(player)?).is_ok() {
                self.tell_styled(player, &text)?;
            }
        }
        Ok(())
    }
}

/// Takes one team off the packed list of teams.
fn team(list: &mut &[u8]) -> Option<TeamInfo> {
    let (name, _) = entry(list, 0)?;
    let title = styled(list)?;
    let prefix = styled(list)?;
    let suffix = styled(list)?;
    let mut text = |rest| entry(list, rest);
    let (color, _) = text(0)?;
    let (name_tags, _) = text(0)?;
    let (collision, flags) = text(1)?;
    let flags = flags.first().copied().unwrap_or_default();
    Some(TeamInfo {
        name,
        title,
        prefix,
        suffix,
        color,
        friendly_fire: flags & 1 != 0,
        see_invisible: flags & 2 != 0,
        name_tags: Who::from_wire(&name_tags),
        collision: Who::from_wire(&collision),
        // Read apart: the packed list does not hold it.
        death_messages: Who::Everyone,
    })
}

/// Takes one styled text off a packed list.
fn styled(list: &mut &[u8]) -> Option<Text> {
    read_text(bytes(list, 0)?.0)
}
