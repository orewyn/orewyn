//! Each tick: a leash without a holder or stretched too far drops as a lead, a taut one pulls,
//! and a knot without a mob or a fence goes.

use orewyn_shared::world::game_rules::ENTITY_DROPS;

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
                at.is_none_or(|k| self.fence_gone(k.world(), block_of(k.position)))
            })
            .collect();
        for knot in loose {
            self.entities.knots.remove(&knot);
            self.remove_entity(knot);
        }
        self.find_awaited();
        for (mob, holder) in self.leashed() {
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
        let Some(t) = self.tether(mob).filter(|t| t.holder.is_some()) else {
            return;
        };
        let world = t.world.into_owned();
        self.set_leash(mob, None);
        if self.rules_of(&world).bool(ENTITY_DROPS) {
            self.drop_lead(mob);
        }
    }

    /// Forgets the leash of a mob whose world or chunk goes: nothing is left to drop a lead
    /// into, and a chunk that is saved keeps the fence.
    pub(crate) fn forget_leash(&mut self, mob: EntityId) {
        self.entities.awaited.remove(&mob);
        if let Some(e) = self.entities.all.get_mut(&mob) {
            e.leash = None;
        }
    }

    fn tick_leash(&mut self, mob: EntityId, holder: EntityId) {
        let Some(t) = self.tether(mob) else {
            return;
        };
        let (world, position, width) = (t.world.into_owned(), t.position, t.width);
        let (snap, slack) = self.leash_limits(mob);
        let end = self.holder(holder, &world);
        let length = self.leash_length(mob, holder);
        let (Some(end), Some(length)) = (end, length.filter(|&d| d <= snap)) else {
            if end.is_some() {
                self.lead_sound(&world, position, "break");
            }
            self.release(mob);
            return;
        };
        let stretch = length - (slack - end.width - width);
        if stretch <= 0.0 {
            return;
        }
        if self.hangs(mob, holder) {
            if let Some(speed) = self.spring_pull(mob, holder, slack) {
                self.tug(mob, speed);
            }
            return;
        }
        let toward: [f64; 3] =
            std::array::from_fn(|a| (end.feet[a] - position[a]) / length * stretch * PULL);
        self.tug(mob, toward);
    }

    /// Adds `speed` to what a leash pulls, if that can move at all.
    fn tug(&mut self, id: EntityId, speed: [f64; 3]) {
        // Nothing moves a rider or a mob far from every player, so no speed may pile up.
        let still = self.entities.all.get(&id);
        if still.is_some_and(|e| e.vehicle.is_some() || !self.simulates(e)) {
            return;
        }
        if let Some(e) = self.entities.all.get_mut(&id) {
            e.velocity = std::array::from_fn(|a| e.velocity[a] + speed[a]);
            return;
        }
        // The client of a player who steers moves their boat.
        let riders = self.entities.riding.riders(id);
        if riders.first().is_some_and(|r| self.members.contains_key(r)) {
            return;
        }
        if let Some((world, number)) = self.tracking.boat_world(id)
            && let Some(chunks) = self.chunks.get_mut(&world)
            && let Some(boat) = chunks.boats.get_mut(number)
        {
            boat.velocity = std::array::from_fn(|a| boat.velocity[a] + speed[a]);
        }
    }
}
