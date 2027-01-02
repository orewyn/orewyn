//! What a step asks of a player who may be in another world. The part of a world holds the
//! tables of its own players alone, so each question reads them and else what was seen of
//! the player before the steps
//! ([ADR-3982](../../../../docs/adr/ADR-3982-a-world-runs-until-plugins-must-hear-it.md)).

use std::sync::Arc;

use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::EquipmentSlot;
use crate::model::item::ItemStack;

#[cfg(test)]
pub(crate) mod tests;

/// One player as they stood before the steps.
#[derive(Debug, PartialEq)]
pub(super) struct Glance {
    held: Option<ItemStack>,
    sneaking: bool,
    at: Option<Position>,
}

impl State {
    /// Sees every player before the worlds run their steps. One world has no other to
    /// ask about.
    pub(crate) fn note_players(&mut self) {
        let many = self.chunks.len() > 1;
        // ponytail: every player is seen each tick. Upgrade path: see only those that a
        // shot, a blast or a mob of another world names.
        let players = self.players.values().filter(|_| many);
        let glances = players.map(|&player| {
            let glance = Glance {
                held: self.main_hand_of(player).cloned(),
                sneaking: self.sneaks(player),
                at: self.position_of(player),
            };
            (player, glance)
        });
        let glances = Arc::new(glances.collect());
        Arc::make_mut(&mut self.roster).glances = glances;
    }

    /// The world of this part, when `player` is online in a world that it does not hold.
    pub(crate) fn world_without(&self, player: EntityId) -> Option<String> {
        if self.members.contains_key(&player) || !self.roster.has(player) {
            return None;
        }
        self.chunks.keys().next().cloned()
    }

    /// What the player holds in the main hand.
    pub(crate) fn main_hand_of(&self, player: EntityId) -> Option<&ItemStack> {
        match self.inventories.players.get(&player) {
            Some(inventory) => inventory.shown(EquipmentSlot::MainHand),
            None => self.roster.glances.get(&player)?.held.as_ref(),
        }
    }

    pub(crate) fn sneaks(&self, player: EntityId) -> bool {
        match self.bodies.get(&player) {
            Some(body) => body.stance.sneaking,
            None => self.roster.glances.get(&player).is_some_and(|g| g.sneaking),
        }
    }

    /// Where the player is.
    pub(crate) fn position_of(&self, player: EntityId) -> Option<Position> {
        let here = self.activity.positions.get(&player).copied();
        here.or_else(|| self.roster.glances.get(&player)?.at)
    }
}
