//! Sneaking and using a mob or a boat passes on to it what the player leads, as in vanilla
//! (`Entity.interact`).

use orewyn_shared::world::physics::Aabb;

use super::use_leash::tied;
use super::{Moved, Tie};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{GameMode, Hand};

impl State {
    /// Returns whether `target` got a leash, so that the use does nothing else.
    pub(in crate::entities) fn pass_leashes(
        &mut self,
        player: EntityId,
        target: EntityId,
        hand: Hand,
    ) -> bool {
        if !self.body(player).stance.sneaking || self.mode_of(player) == GameMode::Spectator {
            return false;
        }
        let Some((width, height)) = self.leashable(target) else {
            return false;
        };
        let Some(t) = self.tether(target) else {
            return false;
        };
        let (world, position) = (t.world.into_owned(), t.position);
        let baby = self.entities.all.get(&target);
        if self.members.get(&player) != Some(&world)
            || baby.is_some_and(|e| e.life.is_baby())
            || !self.use_reaches(player, Aabb::of_entity(position.into(), width, height))
        {
            return false;
        }
        let mut near = self.led_by(player);
        near.retain(|&mob| {
            let (snap, _) = self.leash_limits(mob);
            mob != target && self.leash_length(mob, target).is_some_and(|d| d <= snap)
        });
        let asked: Vec<Moved> = near
            .into_iter()
            .map(|mob| self.leash(player, &tied(mob, player, Tie::Entity(target))))
            .collect();
        let now = asked.contains(&Moved::Now);
        if now {
            self.lead_sound(&world, position, "tied");
        }
        let taken = now || asked.contains(&Moved::Held);
        if taken {
            self.swing(player, hand);
        }
        taken
    }
}
