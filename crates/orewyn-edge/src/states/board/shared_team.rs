//! The teams of the instance on a client. A client has a name on one team, so a team that a
//! plugin shows this player, or one of an outline or a hidden name, holds the name until it
//! ends ([ADR-0739](../../../../../docs/adr/ADR-0739-the-instance-keeps-the-teams.md)).

use crate::model::scoreboard::{Team, TeamUpdate};
use crate::protocol::generated::play::clientbound::SetPlayerTeam;
use crate::protocol::generated::types::TeamChange;
use crate::protocol::marker;

use super::team::{self, parameters, players};
use super::{Board, name};
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world::component;

/// The client's name of a team of the instance. A plugin's team for one player begins with
/// eight hex digits, so the two never meet.
fn client_name(team: &str) -> String {
    format!("team_{team}")
}

async fn send(io: &mut Io<marker::Play>, team: &str, change: TeamChange) -> Result<(), EdgeError> {
    let name = name(team);
    io.send(&SetPlayerTeam { name, change }).await
}

impl Board {
    pub(super) async fn instance_team(
        &mut self,
        io: &mut Io<marker::Play>,
        update: TeamUpdate,
    ) -> Result<(), EdgeError> {
        match update {
            TeamUpdate::Set(team, settings) => {
                self.set_instance_team(io, &client_name(&team), &team, &settings)
                    .await
            }
            TeamUpdate::Remove(team) => {
                let team = client_name(&team);
                let Some(gone) = self.instance_teams.remove(&team) else {
                    return Ok(());
                };
                send(io, &team, TeamChange::Remove).await?;
                for member in &gone.members {
                    self.reglow(io, member).await?;
                }
                Ok(())
            }
            TeamUpdate::Join(team, members) => {
                self.join_instance_team(io, &client_name(&team), members)
                    .await
            }
            TeamUpdate::Leave(team, member) => {
                self.leave_instance_team(io, &client_name(&team), &member)
                    .await
            }
        }
    }

    async fn set_instance_team(
        &mut self,
        io: &mut Io<marker::Play>,
        key: &str,
        team: &str,
        settings: &Team,
    ) -> Result<(), EdgeError> {
        let texts = [&settings.prefix, &settings.suffix];
        let mut parameters = parameters(team, texts, &settings.color, settings.rules)?;
        parameters.display_name = component(&settings.title)?;
        parameters.options |= i8::from(settings.friendly_fire);
        let Some(known) = self.instance_teams.get_mut(key) else {
            let new = team::Team {
                parameters: parameters.clone(),
                members: Vec::new(),
            };
            self.instance_teams.insert(key.to_owned(), new);
            let players = players(&[])?;
            let change = TeamChange::Add {
                parameters,
                players,
            };
            return send(io, key, change).await;
        };
        known.parameters = parameters.clone();
        let members = known.members.clone();
        send(io, key, TeamChange::Change { parameters }).await?;
        // A team of an outline or a hidden name has the settings of this one.
        for member in &members {
            self.reglow(io, member).await?;
        }
        Ok(())
    }

    async fn join_instance_team(
        &mut self,
        io: &mut Io<marker::Play>,
        key: &str,
        members: Vec<String>,
    ) -> Result<(), EdgeError> {
        let Some(known) = self.instance_teams.get_mut(key) else {
            return Ok(());
        };
        known.members.extend(members.iter().cloned());
        let free: Vec<String> = members
            .iter()
            .filter(|m| !self.owns(m) && !self.shown_team(m))
            .cloned()
            .collect();
        if !free.is_empty() {
            let players = players(&free)?;
            send(io, key, TeamChange::Join { players }).await?;
        }
        for member in &members {
            self.reglow(io, member).await?;
        }
        Ok(())
    }

    async fn leave_instance_team(
        &mut self,
        io: &mut Io<marker::Play>,
        key: &str,
        member: &str,
    ) -> Result<(), EdgeError> {
        let Some(known) = self.instance_teams.get_mut(key) else {
            return Ok(());
        };
        let before = known.members.len();
        known.members.retain(|m| m != member);
        if known.members.len() == before {
            return Ok(());
        }
        // A client that is told of a name that left a team it is not on disconnects.
        if !self.owns(member) && !self.shown_team(member) {
            let players = players(&[member.to_owned()])?;
            send(io, key, TeamChange::Leave { players }).await?;
        }
        self.reglow(io, member).await
    }

    /// Whether a team that a plugin shows this player holds the name.
    fn shown_team(&self, member: &str) -> bool {
        self.teams
            .values()
            .any(|t| t.members.iter().any(|m| m == member))
    }

    /// Puts a name that a plugin's team for this player let go back on its team of the
    /// instance.
    pub(super) async fn rejoin(
        &self,
        io: &mut Io<marker::Play>,
        member: &str,
    ) -> Result<(), EdgeError> {
        if self.shown_team(member) {
            return Ok(());
        }
        let mut teams = self.instance_teams.iter();
        let Some((key, _)) = teams.find(|(_, t)| t.members.iter().any(|m| m == member)) else {
            return Ok(());
        };
        let players = players(&[member.to_owned()])?;
        send(io, key, TeamChange::Join { players }).await
    }
}
