//! The riders that plugins seat and take off (`host:entities/any`,
//! [ADR-0768](../../../../docs/adr/ADR-0768-plugins-mount-and-dismount-entities.md)). A rider and
//! its vehicle are each a player or an entity, whoever spawned it.

use uuid::Uuid;

use super::Hull;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{DismountReason, GameMode};

/// The width and height of a player that carries riders.
const PLAYER: [f64; 2] = [0.6, 1.8];

impl State {
    /// Seats `rider` on `vehicle`, however many sit there; each is a player or an entity,
    /// chunked or not. It gets off what it rides first. Nothing happens when one of them can not take part, or when the
    /// vehicle rides the rider.
    pub(crate) fn mount_any(&mut self, rider: EntityId, vehicle: Uuid) {
        let entity = self.any_by_uuid(vehicle);
        let Some(vehicle_id) = entity.or_else(|| self.chunked_id(vehicle)) else {
            return;
        };
        let chunked = self.chunked(vehicle_id);
        let there = chunked.as_ref().map(|c| c.world.clone());
        let there = there.or_else(|| self.seatable(vehicle_id));
        let world = self.seatable(rider);
        if world.is_none() || world != there || self.carries(rider, vehicle_id) {
            return;
        }
        let Some(hull) = self.carrier_hull(vehicle_id) else {
            return;
        };
        self.unmount(rider);
        if let Some(chunked) = &chunked {
            let riding = &mut self.entities.riding;
            riding.named(vehicle_id, chunked.kind, chunked.uuid);
        }
        if self.members.contains_key(&rider) {
            self.sit_on(rider, vehicle_id, hull, usize::MAX);
        } else if let Some(uuid) = self.entities.all.get(&rider).map(|e| e.uuid) {
            // An entity on an entity is saved with it, as vanilla's passengers are.
            if self.entities.all.contains_key(&vehicle_id) {
                self.entities.ride(uuid, Some(vehicle));
            } else if self.seat_mob(rider, vehicle_id, usize::MAX) {
                self.entities.riding.moored(vehicle_id, hull);
            }
        } else if self.entities.riding.mount(rider, vehicle_id, usize::MAX) {
            self.entities.riding.moored(vehicle_id, hull);
        }
    }

    /// Takes a player or an entity off what it rides.
    pub(crate) fn unmount(&mut self, rider: EntityId) {
        if self.entities.riding.vehicle_of(rider).is_some() {
            self.get_off(rider, DismountReason::Thrown);
        } else {
            self.entities.get_off(rider);
        }
    }

    /// The box of a player or an entity, chunked or not, that can carry riders.
    pub(super) fn carrier_hull(&self, id: EntityId) -> Option<Hull> {
        if self.entities.all.contains_key(&id) {
            return self.hull_of(id);
        }
        if let Some(chunked) = self.chunked(id) {
            let [width, height] = chunked.size;
            return Some(Hull {
                position: chunked.position,
                width,
                height,
            });
        }
        self.seatable(id)?;
        let at = self.activity.positions.get(&id)?;
        Some(Hull {
            position: at.block(),
            width: PLAYER[0],
            height: PLAYER[1],
        })
    }

    /// The world of a player or an entity that can ride and be ridden: not one that is dead,
    /// dies or watches as a spectator.
    fn seatable(&self, id: EntityId) -> Option<String> {
        if let Some(e) = self.entities.all.get(&id) {
            return (!e.wounds.is_dying()).then(|| e.world().clone());
        }
        if let Some(chunked) = self.chunked(id) {
            return Some(chunked.world);
        }
        let alive = !self.deaths.is_dead(id) && self.mode_of(id) != GameMode::Spectator;
        self.members.get(&id).filter(|_| alive).cloned()
    }

    /// Whether `other` is `rider`, or rides it at any depth.
    fn carries(&self, rider: EntityId, other: EntityId) -> bool {
        let mut under = Some(other);
        while let Some(id) = under {
            if id == rider {
                return true;
            }
            let entity = || self.entities.all.get(&id).and_then(|e| e.vehicle);
            under = self.entities.riding.vehicle_of(id).or_else(entity);
        }
        false
    }
}
