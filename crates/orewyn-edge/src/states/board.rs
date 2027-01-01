//! The scoreboard of `host:display`: the sidebar, the teams and the numbers
//! beside names ([ADR-0094](../../../../docs/adr/ADR-0094-host-display.md)).

use std::collections::{BTreeMap, BTreeSet};

use crate::model::board::{BoardCommand, ScoreSlot};
use crate::model::scoreboard::Slot;
use crate::protocol::generated::play::clientbound::{
    SetDisplayObjective, SetObjective, SetPlayerTeam,
};
use crate::protocol::generated::types::{ObjectiveChange, ObjectiveDisplay, TeamChange};
use crate::protocol::{BoundedString, VarInt, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;

mod alias;
mod glow;
mod scores;
mod shared;
mod shared_team;
mod sidebar;
mod team;

/// The scoreboard as the client shows it.
#[derive(Debug, Default)]
pub(crate) struct Board {
    /// The sidebar's line count, if the client shows it.
    sidebar: Option<usize>,
    /// The teams of plugins that the client knows: each name on one team.
    teams: BTreeMap<String, team::Team>,
    /// The teams of the instance, with all their members: a name that a plugin's team or
    /// one of its own holds is not on them on the client until that ends.
    instance_teams: BTreeMap<String, team::Team>,
    /// The colour, a place in the team colours, of each outlined name.
    glows: BTreeMap<String, u8>,
    /// The names whose name tags are hidden.
    nameless: BTreeSet<String>,
    /// The places that show numbers, with the names that have one and their numbers.
    scores: BTreeMap<ScoreSlot, BTreeMap<String, i32>>,
    /// The account names that the client has under a nickname, which all else here is
    /// keyed by.
    aliases: BTreeMap<String, String>,
    /// The slots of the scoreboard of the instance, with the objective of each.
    shared: BTreeMap<Slot, String>,
}

fn name<const N: usize>(s: &str) -> BoundedString<N> {
    BoundedString::truncated(s)
}

/// Adds an objective, or changes it when the client has it.
async fn send_objective(
    io: &mut Io<marker::Play>,
    objective: &str,
    display: ObjectiveDisplay,
    known: bool,
) -> Result<(), EdgeError> {
    let change = if known {
        ObjectiveChange::Change { display }
    } else {
        ObjectiveChange::Add { display }
    };
    io.send(&SetObjective {
        name: name(objective),
        change,
    })
    .await
}

/// Adds an objective and shows it in `slot`, or changes it when `shown`.
async fn objective(
    io: &mut Io<marker::Play>,
    objective: &str,
    slot: i32,
    display: ObjectiveDisplay,
    shown: bool,
) -> Result<(), EdgeError> {
    send_objective(io, objective, display, shown).await?;
    if !shown {
        io.send(&SetDisplayObjective {
            slot: VarInt(slot),
            objective_name: name(objective),
        })
        .await?;
    }
    Ok(())
}

async fn send(io: &mut Io<marker::Play>, team: &str, change: TeamChange) -> Result<(), EdgeError> {
    let name = name(team);
    io.send(&SetPlayerTeam { name, change }).await
}

async fn remove_objective(io: &mut Io<marker::Play>, objective: &str) -> Result<(), EdgeError> {
    io.send(&SetObjective {
        name: name(objective),
        change: ObjectiveChange::Remove,
    })
    .await
}

impl Board {
    /// Takes away the sidebar, the teams and the objectives that the client has.
    pub(crate) async fn clear(&mut self, io: &mut Io<marker::Play>) -> Result<(), EdgeError> {
        self.clear_sidebar(io).await?;
        let teams = self.teams.keys().chain(self.instance_teams.keys());
        let teams: BTreeSet<_> = teams.cloned().collect();
        for team in teams {
            self.remove_team(io, &team).await?;
        }
        let slots: Vec<_> = self.scores.keys().copied().collect();
        for slot in slots {
            self.clear_scores(io, slot).await?;
        }
        for objective in std::mem::take(&mut self.shared).into_values() {
            remove_objective(io, &objective).await?;
        }
        *self = Self::default();
        Ok(())
    }

    /// Runs one change to the scoreboard.
    pub(crate) async fn run(
        &mut self,
        io: &mut Io<marker::Play>,
        command: BoardCommand,
    ) -> Result<(), EdgeError> {
        match command {
            BoardCommand::Sidebar { title, lines } => self.sidebar(io, &title, &lines).await,
            BoardCommand::ClearSidebar => self.clear_sidebar(io).await,
            BoardCommand::Team {
                name,
                prefix,
                suffix,
                color,
                members,
                rules,
            } => {
                let parameters = team::parameters(&name, [&prefix, &suffix], &color, rules)?;
                self.team(io, &name, parameters, &members).await
            }
            BoardCommand::RemoveTeam(name) => self.remove_team(io, &name).await,
            BoardCommand::Scores {
                slot,
                title,
                scores,
            } => self.scores(io, slot, &title, &scores).await,
            BoardCommand::ClearScores(slot) => self.clear_scores(io, slot).await,
            BoardCommand::Alias { account, nickname } => self.alias(io, account, nickname).await,
            BoardCommand::Shared(updates) => {
                for update in updates {
                    self.shared(io, update).await?;
                }
                Ok(())
            }
        }
    }
}
