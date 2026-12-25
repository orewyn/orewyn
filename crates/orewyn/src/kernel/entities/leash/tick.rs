//! Each tick: a leash without a holder or stretched too far drops as a lead, a taut one pulls,
//! and a knot without a mob or a fence goes.

use orewyn_shared::world::game_rules::ENTITY_DROPS;

use super::{ELASTIC, SNAP};
use crate::kernel::drops::block_of;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The speed that a block of stretch adds in a tick.
const PULL: f64 = 0.04;

impl State {
    pub(crate) fn tick_leashes(&mut self) {
        let loose: Vec<EntityId> = self
            .entities
            .knots
            .iter()
            .copied()
            .filter(|&knot| {
                let at = self.entities.all.get(&knot);
                at.is_none_or(|k| self.fence_gone(&k.world, block_of(k.position)))
            })
            .collect();
        for knot in loose {
            self.entities.knots.remove(&knot);
            self.remove_entity(knot);
        }
        let leashed: Vec<(EntityId, EntityId)> = self
            .entities
            .all
            .iter()
            .filter_map(|(&id, e)| Some((id, e.leash?)))
            .collect();
        for (mob, holder) in leashed {
            self.tick_leash(mob, holder);
        }
        let empty: Vec<EntityId> = self
            .entities
            .knots
            .iter()
            .copied()
            .filter(|&knot| self.led_by(knot).is_empty())
            .collect();
        for knot in empty {
            self.entities.knots.remove(&knot);
            self.remove_entity(knot);
        }
    }

    /// Takes the leash off a mob that cannot keep it, and drops the lead where it is.
    pub(crate) fn release(&mut self, mob: EntityId) {
        let Some(e) = self.entities.all.get(&mob).filter(|e| e.leash.is_some()) else {
            return;
        };
        let world = e.world.clone();
        self.set_leash(mob, None);
        if self.rules_of(&world).bool(ENTITY_DROPS) {
            self.drop_lead(mob);
        }
    }

    /// Forgets the leash of a mob whose world or chunk goes: nothing is left to drop a lead
    /// into, and a chunk that is saved keeps the fence.
    pub(crate) fn forget_leash(&mut self, mob: EntityId) {
        if let Some(e) = self.entities.all.get_mut(&mob) {
            e.leash = None;
        }
    }

    fn tick_leash(&mut self, mob: EntityId, holder: EntityId) {
        let Some(e) = self.entities.all.get(&mob) else {
            return;
        };
        let (world, position) = (e.world.clone(), e.position);
        let width = e.living.as_ref().map_or(0.0, |m| f64::from(m.build.width));
        let end = self.holder(holder, &world);
        let length = self.leash_length(mob, holder);
        let (Some(end), Some(length)) = (end, length.filter(|&d| d <= SNAP)) else {
            if end.is_some() {
                self.lead_sound(&world, position, "break");
            }
            self.release(mob);
            return;
        };
        let stretch = length - (ELASTIC - end.width - width);
        // Nothing moves a rider or a mob far from every player, so no speed may pile up.
        let held_still = self
            .entities
            .all
            .get(&mob)
            .is_none_or(|e| e.vehicle.is_some() || !self.simulates(e));
        if stretch <= 0.0 || held_still {
            return;
        }
        if let Some(e) = self.entities.all.get_mut(&mob) {
            let toward = end.feet.iter().zip(position);
            for (speed, (to, from)) in e.velocity.iter_mut().zip(toward) {
                *speed += (to - from) / length * stretch * PULL;
            }
        }
    }
}
