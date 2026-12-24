//! The colours of outlines, which are teams too: a client takes the colour of an outline
//! from the team of the entity, and has each name in one team. An outlined name is
//! therefore in a team of its own, with the settings of the plugin's team that it left
//! ([ADR i0544](../../../../../docs/adr/i0544-plugins-outline-entities-for-viewers.md)).

use crate::model::board::TeamRules;
use crate::model::{TEAM_COLORS, Text};
use crate::protocol::generated::play::clientbound::SetPlayerTeam;
use crate::protocol::generated::types::{TeamChange, TeamParameters};
use crate::protocol::marker;

use super::team::{Team, parameters, players, team_color};
use super::{Board, name};
use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// The team of an outlined name; no plugin's team begins like this.
fn glow_team(member: &str) -> String {
    format!("orewyn_glow_{member}")
}

async fn send(io: &mut Io<marker::Play>, team: &str, change: TeamChange) -> Result<(), EdgeError> {
    let name = name(team);
    io.send(&SetPlayerTeam { name, change }).await
}

impl Board {
    /// Gives a name the colour of an outline, or its own team back.
    pub(crate) async fn glow(
        &mut self,
        io: &mut Io<marker::Play>,
        member: &str,
        color: Option<u8>,
    ) -> Result<(), EdgeError> {
        if let Some(color) = color {
            let added = self.glows.insert(member.to_owned(), color).is_none();
            return self.send_glow(io, member, color, added).await;
        }
        if self.glows.remove(member).is_none() {
            return Ok(());
        }
        send(io, &glow_team(member), TeamChange::Remove).await?;
        let Some((home, _)) = self.home(member) else {
            return Ok(());
        };
        let players = players(&[member.to_owned()])?;
        send(io, home, TeamChange::Join { players }).await
    }

    /// The plugin's team that a name is on, but for its outline.
    fn home(&self, member: &str) -> Option<(&String, &Team)> {
        let mut teams = self.teams.iter();
        teams.find(|(_, t)| t.members.iter().any(|m| m == member))
    }

    /// Takes an outlined name back after a change of the plugins' teams.
    pub(super) async fn reglow(
        &mut self,
        io: &mut Io<marker::Play>,
        member: &str,
    ) -> Result<(), EdgeError> {
        match self.glows.get(member) {
            Some(&color) => self.send_glow(io, member, color, false).await,
            None => Ok(()),
        }
    }

    async fn send_glow(
        &self,
        io: &mut Io<marker::Play>,
        member: &str,
        color: u8,
        added: bool,
    ) -> Result<(), EdgeError> {
        let team = glow_team(member);
        let color = TEAM_COLORS
            .get(usize::from(color))
            .copied()
            .unwrap_or("white");
        // The rules of the plugin's team hold on: an outline shows no hidden name tag.
        let parameters = match self.home(member) {
            Some((_, home)) => TeamParameters {
                color: team_color(color),
                ..home.parameters.clone()
            },
            None => {
                let none = Text::plain("");
                parameters(&team, [&none, &none], color, TeamRules::default())?
            }
        };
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
