//! The bodies of dead players as they go.

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Lets the effects of the dead act whose bodies have finished falling.
    pub(crate) fn take_bodies(&mut self) {
        let gone: Vec<EntityId> = self
            .deaths
            .lingering
            .keys()
            .copied()
            .filter(|&p| self.deaths.is_gone(p, self.tick))
            .collect();
        for player in gone {
            self.player_effects_go(player);
        }
    }

    /// What the effects of a dead player do as its body goes: at the end of its fall, or at
    /// its respawn if that is sooner, as vanilla does.
    pub(super) fn player_effects_go(&mut self, player: EntityId) {
        if let Some(effects) = self.deaths.lingering.remove(&player) {
            self.effects_go(player, &effects);
        }
    }
}
