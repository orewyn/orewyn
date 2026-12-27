//! Players on the backs of the mobs of plugins that have a body
//! ([ADR-0560](../../../../../docs/adr/ADR-0560-mob-bodies.md)). The mob stays where its plugin
//! and the physics put it; its rider goes along.

use super::Hull;
use crate::kernel::entities::sizes::living_size;
use crate::kernel::events::wire::Change;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{DismountReason, GameMode, Hand};
use orewyn_shared::world::physics::Aabb;

/// Where a rider's feet are below the top of the mob.
const SEAT_DROP: f64 = 0.6;

impl State {
    /// The box of a mob that players ride: one with a body that a plugin spawned, or a mount of
    /// the provider of mobs.
    pub(crate) fn hull_of(&self, mob: EntityId) -> Option<Hull> {
        let e = self.entities.all.get(&mob)?;
        if e.wounds.is_dying() || (e.body.is_none() && self.mount_of(mob).is_none()) {
            return None;
        }
        let (width, height, _) = living_size(e.kind.info()?.name)?;
        let scale = if e.life.is_baby() { 0.5 } else { 1.0 };
        Some(Hull {
            position: e.position,
            width: f64::from(width) * scale,
            height: f64::from(height) * scale,
        })
    }

    /// An empty hand on a plugin's mob with a body gets on it. Returns whether it did.
    pub(crate) fn mount_body(
        &mut self,
        player: EntityId,
        mob: EntityId,
        hand: Hand,
        queued: Option<u8>,
    ) -> bool {
        // A mount of the provider is got on by its own rules, with its saddle.
        let Some(hull) = self.hull_of(mob).filter(|_| self.mount_of(mob).is_none()) else {
            return false;
        };
        let same = self
            .entities
            .all
            .get(&mob)
            .map(crate::kernel::entities::Entity::world)
            == self.members.get(&player);
        let may = same
            && self.mode_of(player) != GameMode::Spectator
            && !self.body(player).stance.sneaking
            && self.used_item(player, hand, queued).is_none()
            && self.use_reaches(
                player,
                Aabb::of_entity(hull.position, hull.width, hull.height),
            );
        may && self.sit_on(player, mob, hull, 1)
    }

    /// Seats a player on a mob of `seats` places. Returns whether it had room.
    pub(crate) fn sit_on(
        &mut self,
        player: EntityId,
        mob: EntityId,
        hull: Hull,
        seats: usize,
    ) -> bool {
        let sat = self.entities.riding.mount(player, mob, seats);
        if sat {
            self.entities.riding.moored(mob, hull);
            self.forget_fall(player);
            if let Some(ride) = self.ride_of(player) {
                self.report(player, Change::Mount(ride));
            }
        }
        sat
    }

    /// Takes the players who ride mobs along, and off those that can not carry them.
    pub(crate) fn carry_on_bodies(&mut self) {
        let mounts: Vec<EntityId> = self
            .entities
            .riding
            .vehicles()
            .filter(|v| self.entities.all.contains_key(v))
            .collect();
        for mob in mounts {
            let hull = self.hull_of(mob);
            let world = self.entities.all.get(&mob).map(|e| e.world().clone());
            for rider in self.entities.riding.riders(mob).to_vec() {
                let sits = world.as_ref().is_some_and(|w| {
                    self.members.get(&rider) == Some(w) && self.still_sits(rider, mob, w)
                });
                match hull.filter(|_| sits) {
                    Some(hull) => {
                        self.entities.riding.moored(mob, hull);
                        let [x, y, z] = hull.position;
                        self.carry(rider, [x, y + hull.height - SEAT_DROP, z]);
                    }
                    None => self.strand(rider),
                }
            }
        }
    }

    /// Takes the players off a mob that goes.
    pub(crate) fn throw_riders(&mut self, mob: EntityId) {
        for rider in self.entities.riding.riders(mob).to_vec() {
            self.get_off(rider, DismountReason::VehicleGone);
        }
    }
}
