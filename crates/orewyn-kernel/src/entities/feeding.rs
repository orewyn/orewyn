//! Feeding animals. What an animal eats is the mob's
//! ([`orewyn_shared::world::mobs::NativeMobs`]), and what food does for it beside love and
//! growth are its rules ([`orewyn_shared::world::mobs::MobRules`]).

use super::breeding::HEARTS;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{GameMode, Hand};

impl State {
    /// Returns whether `target` is an animal that took the food in the hand.
    pub(super) fn feed(
        &mut self,
        player: EntityId,
        target: EntityId,
        hand: Hand,
        queued: Option<u8>,
    ) -> bool {
        let Some(used) = self.used_on_mob(player, target, hand, queued) else {
            return false;
        };
        let Some((slot, item)) = used.held else {
            return false;
        };
        let mobs = self
            .chunks
            .get(&used.world)
            .and_then(|c| c.providers.mobs.as_ref());
        let eats = mobs.is_some_and(|m| m.eats(used.kind, &item));
        let rules = self.mob_rules(&used.world, used.kind);
        let healing = rules.healing.iter().find(|h| h.item == item);
        // What tames a wild one is not food to it yet.
        let tames = rules.taming.is_some_and(|t| t.items.contains(&item));
        let Some(e) = self.entities.all.get(&target) else {
            return false;
        };
        // A rolled up armadillo eats nothing.
        if e.is_curled() || (e.tame.is_none() && (tames || rules.tamed_food)) {
            return false;
        }
        let healed = e.tame.is_some()
            && healing.is_some_and(|h| self.heal_hurt(target, f32::from(h.health)));
        let love = rules.breeding.map(|b| b.love);
        if !healed && !(eats && self.food_for_young(player, target, love)) {
            return false;
        }
        self.goat_eats(target);
        if self.mode_of(player) != GameMode::Creative {
            self.use_up(player, slot, &item);
        }
        true
    }

    /// Heals a hurt mob, and returns whether it was hurt.
    fn heal_hurt(&mut self, id: EntityId, health: f32) -> bool {
        let hurt = self
            .mob_at(id)
            .is_some_and(|m| m.living.health < m.living.max_health());
        if hurt {
            self.heal_mob(id, health);
        }
        hurt
    }

    /// Food makes a grown one fall in love for `love` ticks and a baby grow. Returns whether
    /// it did either.
    fn food_for_young(&mut self, player: EntityId, id: EntityId, love: Option<u16>) -> bool {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return false;
        };
        let mut life = e.life;
        if !life.feed(love) {
            return false;
        }
        e.life = life;
        if !life.is_baby() {
            e.lover = Some(player);
            let world = e.world().clone();
            self.tracking.status(world, id, HEARTS);
        }
        true
    }
}
