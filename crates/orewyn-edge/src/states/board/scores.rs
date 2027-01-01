//! The numbers under names and in the tab list.

use std::collections::BTreeMap;

use crate::model::Text;
use crate::model::board::ScoreSlot;
use crate::model::scoreboard::Slot;
use crate::protocol::generated::play::clientbound::{ResetScore, SetScore};
use crate::protocol::generated::types::{ObjectiveDisplay, ObjectiveRenderType};
use crate::protocol::{VarInt, marker};

use super::{Board, name, objective, remove_objective};
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world::component;

/// The objective of a place and the number of its display slot.
pub(super) fn place(slot: ScoreSlot) -> (&'static str, i32) {
    match slot {
        ScoreSlot::List => ("orewyn_list", 0),
        ScoreSlot::BelowName => ("orewyn_below", 2),
    }
}

impl Board {
    /// Shows numbers in a place; names that are gone lose theirs.
    pub(super) async fn scores(
        &mut self,
        io: &mut Io<marker::Play>,
        slot: ScoreSlot,
        title: &Text,
        scores: &[(String, i32)],
    ) -> Result<(), EdgeError> {
        let (holder, number) = place(slot);
        let display = ObjectiveDisplay {
            display_name: component(title)?,
            render_type: ObjectiveRenderType::Integer,
            number_format: None,
        };
        let now: BTreeMap<String, i32> = scores.iter().cloned().collect();
        let old = self.scores.insert(slot, now.clone());
        objective(io, holder, number, display, old.is_some()).await?;
        for (owner, score) in scores {
            self.set_score(io, slot, owner, *score).await?;
        }
        let old = old.unwrap_or_default().into_keys();
        for gone in old.filter(|name| !now.contains_key(name)) {
            let Some(gone) = self.wire(&gone) else {
                continue;
            };
            io.send(&ResetScore {
                owner: name(gone),
                objective_name: Some(name(holder)),
            })
            .await?;
        }
        Ok(())
    }

    /// Sends one number of a place, under the name that the client has.
    pub(super) async fn set_score(
        &self,
        io: &mut Io<marker::Play>,
        slot: ScoreSlot,
        owner: &str,
        score: i32,
    ) -> Result<(), EdgeError> {
        let Some(owner) = self.wire(owner) else {
            return Ok(());
        };
        io.send(&SetScore {
            owner: name(owner),
            objective: name(place(slot).0),
            score: VarInt(score),
            display: None,
            number_format: None,
        })
        .await
    }

    /// Takes the numbers of a place away, if the client shows them.
    pub(super) async fn clear_scores(
        &mut self,
        io: &mut Io<marker::Play>,
        slot: ScoreSlot,
    ) -> Result<(), EdgeError> {
        if self.scores.remove(&slot).is_none() {
            return Ok(());
        }
        remove_objective(io, place(slot).0).await?;
        let shared = match slot {
            ScoreSlot::List => Slot::LIST,
            ScoreSlot::BelowName => Slot::BELOW_NAME,
        };
        self.give_back(io, shared).await
    }
}
