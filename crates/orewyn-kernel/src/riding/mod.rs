//! Who sits on what ([ADR-0500](../../../../docs/adr/ADR-0500-boats-and-riding.md)). The seats
//! name no kind of vehicle: a vehicle says where it is each tick, and takes its riders along.
//! Players and mobs ride. A plugin may seat any player or entity on any other, also a minecart,
//! a boat or a placed entity.

mod asked;
mod bodies;
mod dash;
mod ground;
mod leave;
mod mobs;
mod mounts;
mod points;
mod reins;
mod rejoin;
mod seats;
mod spots;
#[cfg(test)]
mod tests;

mod split;
use std::collections::{BTreeMap, BTreeSet};

use uuid::Uuid;

use crate::kernel::store::EntityId;
use crate::model::RootVehicle;

/// Where a vehicle is, as its riders need it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Hull {
    pub position: [f64; 3],
    pub width: f64,
    pub height: f64,
}

/// The seats of every vehicle that someone sits on.
#[derive(Debug, Default)]
pub(crate) struct Riding {
    /// The riders of each vehicle, the one who steers first.
    riders: BTreeMap<EntityId, Vec<EntityId>>,
    seats: crate::kernel::tracked::Tracked<EntityId>,
    hulls: BTreeMap<EntityId, Hull>,
    /// The type ID and the UUID of each vehicle that a player got on.
    labels: BTreeMap<EntityId, (&'static str, Uuid)>,
    /// What each mount that was steered may still do.
    reins: BTreeMap<EntityId, reins::Reins>,
    /// The tick in which each mount that dashed did so, until it can again.
    dashes: BTreeMap<EntityId, u64>,
    /// The vehicles of players that could not be put back, which their files keep.
    unspawned: BTreeMap<EntityId, RootVehicle>,
    /// The vehicles whose riders changed since the last tracking.
    pub changed: BTreeSet<EntityId>,
}

impl Riding {
    /// The players whose row was handed out to be changed.
    pub(crate) fn take_touched(&mut self, into: &mut BTreeSet<EntityId>) {
        self.seats.take_touched(into);
    }

    /// Everyone who sits on something.
    pub(crate) fn seated(&self) -> impl Iterator<Item = EntityId> + '_ {
        self.seats.keys().copied()
    }

    /// The riders of a vehicle, in seat order.
    pub(crate) fn riders(&self, vehicle: EntityId) -> &[EntityId] {
        self.riders.get(&vehicle).map_or(&[], Vec::as_slice)
    }

    /// What `rider` sits on.
    pub(crate) fn vehicle_of(&self, rider: EntityId) -> Option<EntityId> {
        self.seats.get(&rider).copied()
    }

    /// Every vehicle with riders.
    pub(crate) fn vehicles(&self) -> impl Iterator<Item = EntityId> {
        self.riders.keys().copied()
    }

    pub(crate) fn hull(&self, vehicle: EntityId) -> Option<Hull> {
        self.hulls.get(&vehicle).copied()
    }

    /// Notes where a vehicle is now.
    pub(crate) fn moored(&mut self, vehicle: EntityId, hull: Hull) {
        self.hulls.insert(vehicle, hull);
    }

    pub(crate) fn label(&self, vehicle: EntityId) -> Option<(&'static str, Uuid)> {
        self.labels.get(&vehicle).copied()
    }

    /// Notes what a vehicle is.
    pub(crate) fn named(&mut self, vehicle: EntityId, kind: &'static str, uuid: Uuid) {
        self.labels.insert(vehicle, (kind, uuid));
    }

    /// Seats `rider` on a vehicle of `seats` places. Returns whether it had room; a rider
    /// that sits on another vehicle does not get on.
    pub(crate) fn mount(&mut self, rider: EntityId, vehicle: EntityId, seats: usize) -> bool {
        if self.seats.contains_key(&rider) || self.riders(vehicle).len() >= seats {
            return false;
        }
        self.seats.insert(rider, vehicle);
        self.riders.entry(vehicle).or_default().push(rider);
        self.changed.insert(vehicle);
        true
    }

    /// Gives the seat of `rider`, if it has one, and whoever sits on it to `successor`.
    pub(crate) fn succeed(&mut self, rider: EntityId, successor: EntityId) {
        if let Some(riders) = self.riders.remove(&rider) {
            self.seats.extend(riders.iter().map(|&r| (r, successor)));
            self.riders.insert(successor, riders);
            if let Some(hull) = self.hulls.remove(&rider) {
                self.hulls.insert(successor, hull);
            }
            // Those of the old type, which the next getting on notes anew.
            self.labels.remove(&rider);
            self.reins.remove(&rider);
            self.changed.extend([rider, successor]);
        }
        let Some(vehicle) = self.seats.remove(&rider) else {
            return;
        };
        self.seats.insert(successor, vehicle);
        for seat in self.riders.get_mut(&vehicle).into_iter().flatten() {
            if *seat == rider {
                *seat = successor;
            }
        }
        self.changed.insert(vehicle);
    }

    /// Moves `rider` to the first seat of its vehicle, which steers.
    pub(crate) fn lead(&mut self, rider: EntityId) {
        let riders = self.seats.get(&rider).and_then(|v| self.riders.get_mut(v));
        if let Some(riders) = riders {
            riders.sort_by_key(|&r| r != rider);
        }
    }

    /// Takes `rider` off what it sits on and returns that.
    pub(crate) fn dismount(&mut self, rider: EntityId) -> Option<EntityId> {
        let vehicle = self.seats.remove(&rider)?;
        if let Some(riders) = self.riders.get_mut(&vehicle) {
            riders.retain(|&r| r != rider);
            if riders.is_empty() {
                self.riders.remove(&vehicle);
                self.hulls.remove(&vehicle);
                self.labels.remove(&vehicle);
                self.reins.remove(&vehicle);
            }
        }
        self.changed.insert(vehicle);
        Some(vehicle)
    }
}
