//! Mobs in the vehicles that are no entities, such as boats. A mob keeps its vehicle as it
//! keeps one that is an entity, so that nothing else moves it.
//!
//! `ponytail:` they are not saved as riders: a mob comes back where it sat and gets in again.

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::DismountReason;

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

    /// Puts the mob `new` where `old` rides, and what rides `old` on `new`: as vanilla does
    /// for a mob that turns into another.
    pub(crate) fn hand_over_rides(&mut self, old: EntityId, new: EntityId) {
        self.entities.riding.succeed(old, new);
        let Some(e) = self.entities.all.get_mut(&old) else {
            return;
        };
        let vehicle = e.vehicle.take();
        let riders = std::mem::take(&mut e.riders);
        let dormant = e.kept.as_mut().map(|k| std::mem::take(&mut k.passengers));
        for rider in &riders {
            if let Some(r) = self.entities.all.get_mut(rider) {
                r.vehicle = Some(new);
            }
        }
        // A boat or cart is no entity, and has its seats in `riding` alone.
        if let Some(v) = vehicle.and_then(|v| self.entities.all.get_mut(&v)) {
            for seat in v.riders.iter_mut().filter(|r| **r == old) {
                *seat = new;
            }
        }
        if let Some(e) = self.entities.all.get_mut(&new) {
            e.vehicle = vehicle;
            e.riders = riders;
            if let Some(passengers) = dormant.filter(|p| !p.is_empty()) {
                e.kept.get_or_insert_default().passengers = passengers;
            }
        }
        self.entities.rides_changed.extend(vehicle);
        self.entities.rides_changed.push(new);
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
        if let Some(at) = self.activity.positions.get(&rider).copied() {
            self.set_position(rider, at.moved(Some(seat), None));
        } else if let Some(e) = self.entities.all.get_mut(&rider) {
            e.position = seat;
            e.velocity = [0.0; 3];
        } else {
            self.move_chunked(rider, seat, None);
        }
    }

    /// Whether `rider` can still sit on `vehicle` of `world`.
    pub(crate) fn still_sits(&self, rider: EntityId, vehicle: EntityId, world: &str) -> bool {
        match self.entities.all.get(&rider) {
            Some(e) => e.vehicle == Some(vehicle) && e.world() == world && !e.wounds.is_dying(),
            None => match self.members.get(&rider) {
                Some(own) => {
                    own == world
                        && !self.deaths.is_dead(rider)
                        && self.mode_of(rider) != crate::model::GameMode::Spectator
                }
                None => self.chunked(rider).is_some_and(|c| c.world == world),
            },
        }
    }

    /// Takes a rider out of a vehicle that is gone for it, without moving it.
    pub(crate) fn strand(&mut self, rider: EntityId) {
        if self.entities.all.contains_key(&rider) {
            self.unseat_mob(rider, None);
        } else if self.players.values().any(|&p| p == rider) {
            let why = self.why_stranded(rider);
            self.unseat_player(rider, why);
        } else {
            self.entities.riding.dismount(rider);
        }
    }

    /// Why a player that can not stay in its seat left it.
    fn why_stranded(&self, rider: EntityId) -> DismountReason {
        let vehicle = self.entities.riding.vehicle_of(rider);
        let boat = vehicle.and_then(|v| self.tracking.boat_world(v));
        let there = boat.as_ref().filter(|(world, number)| {
            self.chunks
                .get(world)
                .is_some_and(|c| c.boats.get(*number).is_some())
        });
        if self.deaths.is_dead(rider) {
            DismountReason::Death
        } else if self.mode_of(rider) == crate::model::GameMode::Spectator {
            DismountReason::Spectator
        } else if there.is_some_and(|(world, _)| self.members.get(&rider) != Some(world)) {
            DismountReason::WorldChange
        } else {
            DismountReason::VehicleGone
        }
    }

    /// Everyone gets off the boat `number` of `world`.
    pub(crate) fn eject(&mut self, world: &str, number: u64) {
        if let Some(id) = self.tracking.boat_id(world, number) {
            for rider in self.entities.riding.riders(id).to_vec() {
                self.get_off(rider, DismountReason::Thrown);
            }
        }
    }
}
