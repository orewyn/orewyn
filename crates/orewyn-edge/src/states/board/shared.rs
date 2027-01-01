//! The scoreboard of the instance on a client. A sidebar or numbers that a plugin shows one
//! player take the slot until the plugin clears them.

use crate::model::board::ScoreSlot;
use crate::model::scoreboard::{NumberFormat, Objective, ScoreboardUpdate, Slot};
use crate::protocol::generated::play::clientbound::{ResetScore, SetDisplayObjective, SetScore};
use crate::protocol::generated::types::{
    NumberFormat as Format, ObjectiveDisplay, ObjectiveRenderType,
};
use crate::protocol::{Nbt, VarInt, marker};

use super::{Board, name, remove_objective, send_objective};
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world::component;

impl Board {
    pub(super) async fn shared(
        &mut self,
        io: &mut Io<marker::Play>,
        update: ScoreboardUpdate,
    ) -> Result<(), EdgeError> {
        match update {
            ScoreboardUpdate::Team(update) => self.instance_team(io, update).await,
            ScoreboardUpdate::Objective {
                name,
                objective,
                changed,
            } => send_objective(io, &name, display(&objective)?, changed).await,
            ScoreboardUpdate::Remove(objective) => {
                self.shared.retain(|_, o| *o != objective);
                remove_objective(io, &objective).await
            }
            ScoreboardUpdate::Display(slot, objective) => {
                match objective {
                    Some(o) => self.shared.insert(slot, o),
                    None => self.shared.remove(&slot),
                };
                if self.takes(slot) {
                    return Ok(());
                }
                self.restore(io, slot).await
            }
            ScoreboardUpdate::Score {
                holder,
                objective,
                value: Some(value),
                looks,
            } => {
                let Some(holder) = self.wire(&holder) else {
                    return Ok(());
                };
                io.send(&SetScore {
                    owner: name(holder),
                    objective: name(&objective),
                    score: VarInt(value),
                    display: looks.name.as_ref().map(component).transpose()?,
                    number_format: format(looks.number_format.as_ref())?,
                })
                .await
            }
            ScoreboardUpdate::Score {
                holder,
                objective,
                value: None,
                ..
            } => {
                let Some(holder) = self.wire(&holder) else {
                    return Ok(());
                };
                io.send(&ResetScore {
                    owner: name(holder),
                    objective_name: Some(name(&objective)),
                })
                .await
            }
        }
    }

    /// Whether what a plugin shows this player is in the slot.
    fn takes(&self, slot: Slot) -> bool {
        let beside = |s| self.scores.contains_key(&s);
        (slot.is_sidebar() && self.sidebar.is_some())
            || (slot == Slot::LIST && beside(ScoreSlot::List))
            || (slot == Slot::BELOW_NAME && beside(ScoreSlot::BelowName))
    }

    /// Empties the team sidebars, which a client draws over the plain one.
    pub(super) async fn hide_team_sidebars(
        &self,
        io: &mut Io<marker::Play>,
    ) -> Result<(), EdgeError> {
        let teams = self.shared.keys().copied();
        for slot in teams.filter(|s| s.is_sidebar() && *s != Slot::SIDEBAR) {
            show(io, slot, "").await?;
        }
        Ok(())
    }

    /// Gives the sidebars back once the player's own is gone.
    pub(super) async fn give_back_sidebars(
        &self,
        io: &mut Io<marker::Play>,
    ) -> Result<(), EdgeError> {
        for &slot in self.shared.keys().filter(|s| s.is_sidebar()) {
            self.restore(io, slot).await?;
        }
        Ok(())
    }

    /// Points a slot at the shared objective, or empties it.
    pub(super) async fn restore(
        &self,
        io: &mut Io<marker::Play>,
        slot: Slot,
    ) -> Result<(), EdgeError> {
        let objective = self.shared.get(&slot).map_or("", String::as_str);
        show(io, slot, objective).await
    }

    /// Gives a slot back once what the player alone was shown is gone.
    pub(super) async fn give_back(
        &self,
        io: &mut Io<marker::Play>,
        slot: Slot,
    ) -> Result<(), EdgeError> {
        if self.shared.contains_key(&slot) {
            self.restore(io, slot).await?;
        }
        Ok(())
    }
}

async fn show(io: &mut Io<marker::Play>, slot: Slot, objective: &str) -> Result<(), EdgeError> {
    io.send(&SetDisplayObjective {
        slot: VarInt(slot.number()),
        objective_name: name(objective),
    })
    .await
}

fn display(objective: &Objective) -> Result<ObjectiveDisplay, EdgeError> {
    Ok(ObjectiveDisplay {
        display_name: component(&objective.title)?,
        render_type: if objective.hearts {
            ObjectiveRenderType::Hearts
        } else {
            ObjectiveRenderType::Integer
        },
        number_format: format(objective.number_format.as_ref())?,
    })
}

fn format(format: Option<&NumberFormat>) -> Result<Option<Format>, EdgeError> {
    Ok(match format {
        None => None,
        Some(NumberFormat::Blank) => Some(Format::Blank),
        Some(NumberFormat::Styled(text)) => Some(Format::Styled {
            style: Nbt::Compound(NumberFormat::style(text)),
        }),
        Some(NumberFormat::Fixed(text)) => Some(Format::Fixed {
            value: component(text)?,
        }),
    })
}
