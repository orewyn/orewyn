//! Mobs in the vehicles that are no entities, such as boats. A mob keeps its vehicle as it
//! keeps one that is an entity, so that nothing else moves it.
//!
//! `ponytail:` they are not saved as riders: a mob comes back where it sat and gets in again.

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Seats a mob, if the vehicle has one of its `seats` free.
    pub(crate) fn seat_mob(&mut self, mob: EntityId, vehicle: EntityId, seats: usize) -> bool {
        let Some(e) = self
            .entities
            .all
            .get_mut(&mob)
            .filter(|e| e.vehicle.is_none())
        else {
            return false;
        };
        if !self.entities.riding.mount(mob, vehicle, seats) {
            return false;
        }
        e.vehicle = Some(vehicle);
        e.velocity = [0.0; 3];
        self.entities.rides_changed.push(vehicle);
        true
    }

    /// Takes a mob out of its seat, and puts it at `spot` if one is given.
    pub(super) fn unseat_mob(&mut self, mob: EntityId, spot: Option<[f64; 3]>) {
        let Some(vehicle) = self.entities.riding.dismount(mob) else {
            return;
        };
        if let Some(e) = self
            .entities
            .all
            .get_mut(&mob)
            .filter(|e| e.vehicle == Some(vehicle))
        {
            e.vehicle = None;
            e.position = spot.unwrap_or(e.position);
        }
    }

    /// Takes a rider along with its vehicle.
    pub(crate) fn carry(&mut self, rider: EntityId, seat: [f64; 3]) {
        if let Some(at) = self.parts.positions.get(&rider).copied() {
            self.set_position(rider, at.moved(Some(seat), None));
        } else if let Some(e) = self.entities.all.get_mut(&rider) {
            e.position = seat;
            e.velocity = [0.0; 3];
        }
    }

    /// Whether `rider` can still sit on `vehicle` of `world`.
    pub(crate) fn still_sits(&self, rider: EntityId, vehicle: EntityId, world: &str) -> bool {
        match self.entities.all.get(&rider) {
            Some(e) => e.vehicle == Some(vehicle) && e.world == world && !e.wounds.is_dying(),
            None => {
                self.members.get(&rider).is_some_and(|w| w == world)
                    && !self.deaths.is_dead(rider)
                    && self.mode_of(rider) != crate::model::GameMode::Spectator
            }
        }
    }

    /// Takes a rider out of a vehicle that is gone for it, without moving it.
    pub(crate) fn strand(&mut self, rider: EntityId) {
        if self.entities.all.contains_key(&rider) {
            self.unseat_mob(rider, None);
        } else {
            self.entities.riding.dismount(rider);
        }
    }

    /// Everyone gets off the boat `number` of `world`.
    pub(crate) fn eject(&mut self, world: &str, number: u64) {
        if let Some(id) = self.tracking.boat_id(world, number) {
            for rider in self.entities.riding.riders(id).to_vec() {
                self.get_off(rider);
            }
        }
    }
}
