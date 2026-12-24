//! The teams of `host:display` and the outlines' colours, which are teams too: a client
//! takes the colour of an outline from the team of the entity, and has each name in one
//! team. An outlined name is therefore in a team of its own, with the prefix and suffix
//! of the plugin's team that it left
//! ([ADR i0544](../../../../../docs/adr/i0544-plugins-outline-entities-for-viewers.md)).

use std::collections::BTreeSet;

use crate::model::{TEAM_COLORS, Text};
use crate::protocol::generated::play::clientbound::SetPlayerTeam;
use crate::protocol::generated::types::{
    CollisionRule, NameTagVisibility, TeamChange, TeamColor, TeamParameters,
};
use crate::protocol::{BoundedString, PrefixedVec, marker};

use super::{Board, name};
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world::component;

/// What a plugin said of a team.
#[derive(Debug)]
pub(super) struct Team {
    prefix: Text,
    suffix: Text,
    members: Vec<String>,
}

fn players(members: &[String]) -> Result<PrefixedVec<BoundedString<32_767>, 1_048_576>, EdgeError> {
    PrefixedVec::new(members.iter().map(|m| name(m)).collect())
        .map_err(|_| EdgeError::Setup("too many team members".into()))
}

/// The team of an outlined name; no plugin's team begins like this.
fn glow_team(member: &str) -> String {
    format!("orewyn_glow_{member}")
}

fn parameters(
    team: &str,
    [prefix, suffix]: [&Text; 2],
    color: &str,
) -> Result<TeamParameters, EdgeError> {
    Ok(TeamParameters {
        display_name: component(&Text::plain(team))?,
        prefix: component(prefix)?,
        suffix: component(suffix)?,
        name_tag_visibility: NameTagVisibility::Always,
        collision_rule: CollisionRule::Always,
        color: team_color(color),
        options: 0,
    })
}

fn team_color(color: &str) -> Option<TeamColor> {
    use TeamColor as C;
    let all = [
        C::Black,
        C::DarkBlue,
        C::DarkGreen,
        C::DarkAqua,
        C::DarkRed,
        C::DarkPurple,
        C::Gold,
        C::Gray,
        C::DarkGray,
        C::Blue,
        C::Green,
        C::Aqua,
        C::Red,
        C::LightPurple,
        C::Yellow,
        C::White,
    ];
    TEAM_COLORS
        .into_iter()
        .zip(all)
        .find_map(|(name, c)| (name == color).then_some(c))
}

async fn send(io: &mut Io<marker::Play>, team: &str, change: TeamChange) -> Result<(), EdgeError> {
    let name = name(team);
    io.send(&SetPlayerTeam { name, change }).await
}

impl Board {
    /// Adds a team or changes it; members who left or joined are sent as such.
    pub(crate) async fn team(
        &mut self,
        io: &mut Io<marker::Play>,
        team: &str,
        [prefix, suffix]: [&Text; 2],
        color: &str,
        members: &[String],
    ) -> Result<(), EdgeError> {
        // A vanilla client that is told twice that a name left disconnects.
        let mut seen = BTreeSet::new();
        let mut members = members.to_vec();
        members.retain(|m| seen.insert(m.clone()));
        // The client keeps a name on one team and moves it to the newest, and
        // disconnects when told that it left a team it is not on.
        for (other, t) in &mut self.teams {
            if other != team {
                t.members.retain(|m| !seen.contains(m));
            }
        }
        let parameters = parameters(team, [prefix, suffix], color)?;
        let new = Team {
            prefix: prefix.clone(),
            suffix: suffix.clone(),
            members: members.clone(),
        };
        let old = self.teams.insert(team.to_owned(), new);
        let added = old.is_none();
        let old = old.map(|t| t.members).unwrap_or_default();
        let left: Vec<_> = old
            .iter()
            .filter(|m| !members.contains(m))
            .cloned()
            .collect();
        let joined: Vec<_> = members
            .iter()
            .filter(|m| !old.contains(m))
            .cloned()
            .collect();
        if added {
            let players = players(&members)?;
            let change = TeamChange::Add {
                parameters,
                players,
            };
            send(io, team, change).await?;
        } else {
            send(io, team, TeamChange::Change { parameters }).await?;
            // An outlined name is in the team of its outline, not in this one.
            let here: Vec<_> = left
                .into_iter()
                .filter(|m| !self.glows.contains_key(m))
                .collect();
            if !here.is_empty() {
                let players = players(&here)?;
                send(io, team, TeamChange::Leave { players }).await?;
            }
            if !joined.is_empty() {
                let players = players(&joined)?;
                send(io, team, TeamChange::Join { players }).await?;
            }
        }
        for m in old.iter().chain(&joined) {
            self.reglow(io, m).await?;
        }
        Ok(())
    }

    /// Removes a team, if the client knows it.
    pub(crate) async fn remove_team(
        &mut self,
        io: &mut Io<marker::Play>,
        team: &str,
    ) -> Result<(), EdgeError> {
        let Some(gone) = self.teams.remove(team) else {
            return Ok(());
        };
        send(io, team, TeamChange::Remove).await?;
        for m in &gone.members {
            self.reglow(io, m).await?;
        }
        Ok(())
    }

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
    async fn reglow(&mut self, io: &mut Io<marker::Play>, member: &str) -> Result<(), EdgeError> {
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
        let home = self.home(member).map(|(_, t)| t);
        let none = Text::plain("");
        let around = home.map_or([&none, &none], |t| [&t.prefix, &t.suffix]);
        let color = TEAM_COLORS
            .get(usize::from(color))
            .copied()
            .unwrap_or("white");
        let parameters = parameters(&team, around, color)?;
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
