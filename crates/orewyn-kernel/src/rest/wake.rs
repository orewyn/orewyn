//! Getting out of a bed.

use orewyn_shared::world::behaviour::Pos;

use super::bed::{STRAW, in_reach};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Where a sleeper is saved: beside its bed, as it would get up.
    pub(crate) fn bedside(&self, player: EntityId) -> Option<[f64; 3]> {
        let asleep = self.rest.asleep.get(&player)?;
        Some(self.beside(&asleep.world, asleep.bed, Some(asleep.facing)))
    }

    /// Marks both halves of a bed.
    pub(super) fn set_occupied(&mut self, world: &str, head: Pos, occupied: bool) {
        let Some(facing) = self.facing_at(world, head) else {
            return;
        };
        let value = if occupied { "true" } else { "false" };
        for pos in [head, facing.opposite().from(head)] {
            if self.is_bed(world, pos) {
                self.set_property(world, pos, "occupied", value);
            }
        }
    }

    /// Gets a sleeper up and, if it is still at its bed, puts it beside the bed.
    pub(crate) fn leave_bed(&mut self, player: EntityId) {
        let Some(asleep) = self.rest.asleep.remove(&player) else {
            return;
        };
        self.set_occupied(&asleep.world, asleep.bed, false);
        let straw = self.name_of_block(&asleep.world, asleep.bed) == Some(STRAW);
        self.body(player).stance.sleeping = None;
        self.resend_stance(player);
        let at = self.activity.positions.get(&player).copied();
        let here = self.members.get(&player) == Some(&asleep.world)
            && at.is_some_and(|p| in_reach(p.block(), asleep.bed));
        if here && !self.deaths.is_dead(player) {
            let position = self.beside(&asleep.world, asleep.bed, Some(asleep.facing));
            let rotation = at.map_or([0.0, 0.0], |p| [p.yaw, p.pitch]);
            let op = crate::kernel::worlds::ClientOp::Teleport { position, rotation };
            self.apply_client(player, op);
        }
        if straw {
            let foot = asleep.facing.opposite().from(asleep.bed);
            self.remove_block(&asleep.world, asleep.bed);
            self.remove_block(&asleep.world, foot);
        }
    }
}
