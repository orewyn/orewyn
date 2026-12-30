//! The riders of entities and of players: players on the backs of the mobs of plugins that
//! have a body ([ADR-0560](../../../../docs/adr/ADR-0560-mob-bodies.md)), and whoever a plugin
//! seated ([ADR-0768](../../../../docs/adr/ADR-0768-plugins-mount-and-dismount-entities.md)).
//! The vehicle stays where it is put; its rider goes along.

use super::Hull;
use crate::kernel::entities::Entity;
use crate::kernel::entities::sizes::living_size;
use crate::kernel::events::wire::Change;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{DismountReason, GameMode, Hand};
use orewyn_shared::world::physics::Aabb;

/// Where a rider's feet are below the top of the mob.
const SEAT_DROP: f64 = 0.6;

impl State {
    /// The box of an entity as its riders need it. An entity that does not live counts as a
    /// point.
    pub(crate) fn hull_of(&self, id: EntityId) -> Option<Hull> {
        let e = self.entities.all.get(&id)?;
        if e.wounds.is_dying() {
            return None;
        }
        let (width, height, _) = living_size(e.kind.info()?.name).unwrap_or_default();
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
        let body = self.entities.all.get(&mob).is_some_and(Entity::has_body);
        let hull = self.hull_of(mob);
        let Some(hull) = hull.filter(|_| body && self.mount_of(mob).is_none()) else {
            return false;
        };
        let same = self.entities.all.get(&mob).map(Entity::world) == self.members.get(&player);
        let may = same
            && self.mode_of(player) != GameMode::Spectator
            && !self.body(player).stance.sneaking
            && self.used_item(player, hand, queued).is_none()
            && self.use_reaches(
                player,
                Aabb::of_entity(hull.position.into(), hull.width, hull.height),
            );
        may && self.sit_on(player, mob, hull, 1)
    }

    /// Seats a player on a vehicle of `seats` places. Returns whether it had room.
    pub(crate) fn sit_on(
        &mut self,
        player: EntityId,
        mob: EntityId,
        hull: Hull,
        seats: usize,
    ) -> bool {
        let sat = self.entities.riding.mount(player, mob, seats);
        if sat {
            // As vanilla, a player steers a boat ahead of a mob that was there first.
            let first = self.entities.riding.riders(mob).first();
            let boat = self.tracking.boat_world(mob).is_some();
            if boat && first.is_some_and(|r| !self.members.contains_key(r)) {
                self.entities.riding.lead(player);
            }
            self.entities.riding.moored(mob, hull);
            self.forget_fall(player);
            if let Some(ride) = self.ride_of(player) {
                self.report(player, Change::Mount(ride));
            }
        }
        sat
    }

    /// Takes along whoever rides an entity, a player, a minecart or a placed entity, and takes
    /// off those that it can not carry. Boats take their riders along in their own tick.
    pub(crate) fn carry_on_bodies(&mut self) {
        let vehicles: Vec<EntityId> = self
            .entities
            .riding
            .vehicles()
            .filter(|&v| {
                self.entities.all.contains_key(&v)
                    || self.members.contains_key(&v)
                    || (self.tracking.boat_world(v).is_none() && self.chunked(v).is_some())
            })
            .collect();
        for vehicle in vehicles {
            let hull = self.carrier_hull(vehicle);
            let entity = self.entities.all.get(&vehicle);
            let world = entity
                .map(Entity::world)
                .or_else(|| self.members.get(&vehicle))
                .cloned()
                .or_else(|| self.chunked(vehicle).map(|c| c.world));
            for rider in self.entities.riding.riders(vehicle).to_vec() {
                let sits = world
                    .as_ref()
                    .is_some_and(|w| self.still_sits(rider, vehicle, w));
                match hull.filter(|_| sits) {
                    Some(hull) => {
                        self.entities.riding.moored(vehicle, hull);
                        let [x, y, z] = hull.position;
                        let mob = self.entities.all.contains_key(&rider);
                        let drop = if mob { 0.0 } else { SEAT_DROP };
                        let seat = self.seat_height(vehicle, hull);
                        self.carry(rider, [x, y + seat - drop, z]);
                    }
                    None => self.strand(rider),
                }
            }
        }
        self.hold_seated();
        self.tick_dashes();
    }

    /// Takes the players off a mob that goes.
    pub(crate) fn throw_riders(&mut self, mob: EntityId) {
        for rider in self.entities.riding.riders(mob).to_vec() {
            self.get_off(rider, DismountReason::VehicleGone);
        }
    }
}
