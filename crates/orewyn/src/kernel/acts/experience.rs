//! Experience that a player gains or loses.

use crate::kernel::events::wire::{ExperienceCause, PlayerAct};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::PlayerCommand;

use super::Intent;

const EXPERIENCE: &str = "orewyn:player/experience";

impl State {
    /// The player gains `amount` points, or with `levels` whole levels; a negative amount
    /// takes them. A plugin that watches is asked first.
    pub(crate) fn change_experience(
        &mut self,
        player: EntityId,
        amount: i64,
        levels: bool,
        cause: ExperienceCause,
    ) {
        if amount == 0 {
            return;
        }
        if self.watched(EXPERIENCE) {
            let act = PlayerAct::Experience {
                amount,
                levels,
                cause,
            };
            self.acts.hold(player, act, Intent::Experience);
        } else {
            self.apply_experience(player, amount, levels);
        }
    }

    pub(super) fn apply_experience(&mut self, player: EntityId, amount: i64, levels: bool) {
        let size = u32::try_from(amount.unsigned_abs()).unwrap_or(u32::MAX);
        let experience = &mut self.inventory(player).experience;
        match (levels, amount < 0) {
            (true, true) => experience.pay_levels(size),
            (true, false) => experience.level = experience.level.saturating_add(size),
            (false, true) => experience.take(size),
            (false, false) => experience.give(size),
        }
        let experience = *experience;
        self.send_command(player, PlayerCommand::Experience(experience));
    }

    /// The levels that the player has to spend: those that it is about to pay are gone.
    pub(crate) fn spendable_levels(&mut self, player: EntityId) -> u32 {
        let level = self.inventory(player).experience.level;
        level.saturating_sub(self.acts.owed_levels(player))
    }
}
