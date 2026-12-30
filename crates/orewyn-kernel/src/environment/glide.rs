//! What a glide costs: the durability of what a player glides with, as vanilla.

use crate::kernel::events::wire::Change;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GameMode;

/// The ticks of a glide that cost one point of durability.
const TICKS_PER_WEAR: u32 = 20;

impl State {
    /// One tick of a player's glide. It ends once nothing worn can be glided with, which is
    /// when one point of durability is left.
    pub(super) fn tick_glide(&mut self, player: EntityId) {
        let body = self.body(player);
        if !body.stance.gliding || self.deaths.is_dead(player) {
            self.body(player).glided = 0;
            return;
        }
        let Some(at) = self.glider_place(player) else {
            self.body(player).stance.gliding = false;
            self.resend_stance(player);
            self.report(player, Change::Glide(false));
            return;
        };
        let body = self.body(player);
        body.glided += 1;
        if body.glided.is_multiple_of(TICKS_PER_WEAR)
            && self.game_mode(player) != GameMode::Creative
        {
            self.wear_shown(player, at, 1);
        }
    }
}
