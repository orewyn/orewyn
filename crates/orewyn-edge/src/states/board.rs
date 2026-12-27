//! The scoreboard of `host:display`: the sidebar, the teams and the numbers
//! beside names ([ADR-0094](../../../../docs/adr/ADR-0094-host-display.md)).

use std::collections::{BTreeMap, BTreeSet};

use crate::model::board::{BoardCommand, ScoreSlot};
use crate::protocol::generated::play::clientbound::{SetDisplayObjective, SetObjective};
use crate::protocol::generated::types::{ObjectiveChange, ObjectiveDisplay};
use crate::protocol::{BoundedString, VarInt, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;

mod glow;
mod scores;
mod sidebar;
mod team;

/// The scoreboard as the client shows it.
#[derive(Debug, Default)]
pub(crate) struct Board {
    /// The sidebar's line count, if the client shows it.
    sidebar: Option<usize>,
    /// The teams of plugins that the client knows: each name on one team.
    teams: BTreeMap<String, team::Team>,
    /// The colour, a place in the team colours, of each outlined name.
    glows: BTreeMap<String, u8>,
    /// The names whose name tags are hidden.
    nameless: BTreeSet<String>,
    /// The places that show numbers, with the names that have one.
    scores: BTreeMap<ScoreSlot, BTreeSet<String>>,
}

fn name<const N: usize>(s: &str) -> BoundedString<N> {
    BoundedString::truncated(s)
}

/// Adds an objective and shows it in `slot`, or changes it when `shown`.
async fn objective(
    io: &mut Io<marker::Play>,
    objective: &str,
    slot: i32,
    display: ObjectiveDisplay,
    shown: bool,
) -> Result<(), EdgeError> {
    let change = if shown {
        ObjectiveChange::Change { display }
    } else {
        ObjectiveChange::Add { display }
    };
    io.send(&SetObjective {
        name: name(objective),
        change,
    })
    .await?;
    if !shown {
        io.send(&SetDisplayObjective {
            slot: VarInt(slot),
            objective_name: name(objective),
        })
        .await?;
    }
    Ok(())
}

async fn remove_objective(io: &mut Io<marker::Play>, objective: &str) -> Result<(), EdgeError> {
    io.send(&SetObjective {
        name: name(objective),
        change: ObjectiveChange::Remove,
    })
    .await
}

impl Board {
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
        }
    }
}
