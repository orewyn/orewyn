//! The colours of outlines and the hidden names of NPCs, which are teams too: a client
//! takes both from the team of the entity, and has each name in one team. An outlined or
//! hidden name is therefore in a team of its own, with the settings of the plugin's team
//! that it left
//! ([ADR-0383](../../../../../docs/adr/ADR-0383-plugins-outline-entities-for-viewers.md),
//! [ADR-0376](../../../../../docs/adr/ADR-0376-npcs-are-clicked-dressed-and-animated.md)).

use crate::model::board::TeamRules;
use crate::model::{TEAM_COLORS, Text};
use crate::protocol::generated::play::clientbound::SetPlayerTeam;
use crate::protocol::generated::types::{NameTagVisibility, TeamChange};
use crate::protocol::marker;

use super::team::{Team, parameters, players, team_color};
use super::{Board, name};
use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// The team of an outlined or hidden name; no plugin's team begins like this.
fn glow_team(member: &str) -> String {
    format!("orewyn_glow_{member}")
}

async fn send(io: &mut Io<marker::Play>, team: &str, change: TeamChange) -> Result<(), EdgeError> {
    let name = name(team);
    io.send(&SetPlayerTeam { name, change }).await
}

impl Board {
    /// Gives a name the colour of an outline, or takes it away.
    pub(crate) async fn glow(
        &mut self,
        io: &mut Io<marker::Play>,
        member: &str,
        color: Option<u8>,
    ) -> Result<(), EdgeError> {
        let owned = self.owns(member);
        match color {
            Some(color) => {
                self.glows.insert(member.to_owned(), color);
            }
            None if self.glows.remove(member).is_none() => return Ok(()),
            None => {}
        }
        self.own_team(io, member, owned).await
    }

    /// Hides the name tags of a name, or shows them again.
    pub(crate) async fn hide_name(
        &mut self,
        io: &mut Io<marker::Play>,
        member: &str,
        hidden: bool,
    ) -> Result<(), EdgeError> {
        let owned = self.owns(member);
        let changed = if hidden {
            self.nameless.insert(member.to_owned())
        } else {
            self.nameless.remove(member)
        };
        if !changed {
            return Ok(());
        }
        self.own_team(io, member, owned).await
    }

    /// Whether a name is in a team of its own.
    pub(super) fn owns(&self, member: &str) -> bool {
        self.glows.contains_key(member) || self.nameless.contains(member)
    }

    /// Sends the team of its own that a name needs now, or gives it its plugin's team
    /// back. `owned` is whether the client has that team.
    async fn own_team(
        &mut self,
        io: &mut Io<marker::Play>,
        member: &str,
        owned: bool,
    ) -> Result<(), EdgeError> {
        if self.owns(member) {
            return self.send_own_team(io, member, !owned).await;
        }
        send(io, &glow_team(member), TeamChange::Remove).await?;
        let Some((home, _)) = self.home(member) else {
            return Ok(());
        };
        let players = players(&[member.to_owned()])?;
        send(io, home, TeamChange::Join { players }).await
    }

    /// The team that a name is on, but for one of its own: a plugin's team for this
    /// player, or else its team of the instance.
    fn home(&self, member: &str) -> Option<(&String, &Team)> {
        let mut teams = self.teams.iter().chain(&self.instance_teams);
        teams.find(|(_, t)| t.members.iter().any(|m| m == member))
    }

    /// Takes a name with a team of its own back after a change of the plugins' teams.
    pub(super) async fn reglow(
        &mut self,
        io: &mut Io<marker::Play>,
        member: &str,
    ) -> Result<(), EdgeError> {
        if self.owns(member) {
            return self.send_own_team(io, member, false).await;
        }
        Ok(())
    }

    async fn send_own_team(
        &self,
        io: &mut Io<marker::Play>,
        member: &str,
        added: bool,
    ) -> Result<(), EdgeError> {
        let team = glow_team(member);
        let color = self
            .glows
            .get(member)
            .and_then(|&c| TEAM_COLORS.get(usize::from(c)))
            .copied();
        // The rules of the plugin's team hold on: an outline shows no hidden name tag.
        let mut parameters = if let Some((_, home)) = self.home(member) {
            home.parameters.clone()
        } else {
            let none = Text::plain("");
            parameters(&team, [&none, &none], "white", TeamRules::default())?
        };
        if let Some(color) = color {
            parameters.color = team_color(color);
        }
        if self.nameless.contains(member) {
            parameters.name_tag_visibility = NameTagVisibility::Never;
        }
        let players = players(&[member.to_owned()])?;
        if added {
            let change = TeamChange::Add {
                parameters,
                players,
            };
            return send(io, &team, change).await;
        }
        send(io, &team, TeamChange::Change { parameters }).await?;
        send(io, &team, TeamChange::Join { players }).await
    }
}
