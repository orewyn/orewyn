//! The scoreboard of the instance on a client. A sidebar or numbers that a plugin shows one
//! player take the slot until the plugin clears them.

use crate::model::board::ScoreSlot;
use crate::model::scoreboard::{Objective, ScoreboardUpdate, Slot};
use crate::protocol::generated::play::clientbound::{ResetScore, SetDisplayObjective, SetScore};
use crate::protocol::generated::types::{ObjectiveDisplay, ObjectiveRenderType};
use crate::protocol::{VarInt, marker};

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
            } => {
                io.send(&SetScore {
                    owner: name(&holder),
                    objective: name(&objective),
                    score: VarInt(value),
                    display: None,
                    number_format: None,
                })
                .await
            }
            ScoreboardUpdate::Score {
                holder,
                objective,
                value: None,
            } => {
                io.send(&ResetScore {
                    owner: name(&holder),
                    objective_name: Some(name(&objective)),
                })
                .await
            }
        }
    }

    /// Whether what a plugin shows this player is in the slot.
    fn takes(&self, slot: Slot) -> bool {
        let beside = |s| self.scores.contains_key(&s);
        (slot == Slot::SIDEBAR && self.sidebar.is_some())
            || (slot == Slot::LIST && beside(ScoreSlot::List))
            || (slot == Slot::BELOW_NAME && beside(ScoreSlot::BelowName))
    }

    /// Points a slot at the shared objective, or empties it.
    pub(super) async fn restore(
        &self,
        io: &mut Io<marker::Play>,
        slot: Slot,
    ) -> Result<(), EdgeError> {
        let objective = self.shared.get(&slot).map_or("", String::as_str);
        io.send(&SetDisplayObjective {
            slot: VarInt(slot.number()),
            objective_name: name(objective),
        })
        .await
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

fn display(objective: &Objective) -> Result<ObjectiveDisplay, EdgeError> {
    Ok(ObjectiveDisplay {
        display_name: component(&objective.title)?,
        render_type: if objective.hearts {
            ObjectiveRenderType::Hearts
        } else {
            ObjectiveRenderType::Integer
        },
        number_format: None,
    })
}
