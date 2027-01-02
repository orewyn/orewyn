//! What a player sits on, who gets on beside them and how far it takes them through lava.

use orewyn_shared::world::behaviour::BlockView as _;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::block_of;
use crate::model::{Deed, DeedVehicle};

/// How much of its block a lava source fills.
const LAVA_HEIGHT: f64 = 8.0 / 9.0;
/// How much smaller than its box a vehicle is where fluid is looked for, as vanilla.
const INSET: f64 = 0.001;

impl State {
    /// The type of a player or an entity, chunked or not, with its namespace.
    fn rider_type(&self, id: EntityId) -> Option<String> {
        if self.members.contains_key(&id) {
            return Some("minecraft:player".to_owned());
        }
        let entity = self.entities.all.get(&id);
        let name = match entity {
            Some(e) => e.kind.info()?.name,
            None => self.chunked(id)?.kind,
        };
        Some(format!("minecraft:{name}"))
    }

    /// What the player sits on, as advancements look at it.
    pub(super) fn deed_vehicle(&self, player: EntityId) -> Option<DeedVehicle> {
        let vehicle = self.entities.riding.vehicle_of(player)?;
        let passengers = self.passengers(vehicle);
        Some(DeedVehicle {
            kind: self.rider_type(vehicle)?,
            passengers: passengers.filter_map(|p| self.rider_type(p)).collect(),
        })
    }

    /// Tells of a player who got on something, or whom someone got on beside, and of each
    /// tick of a ride through lava. Looked for each tick, so that every way onto a seat
    /// counts: a click, a plugin and a mob that boards by itself.
    ///
    /// `ponytail:` one who is seated at the first look, as after a join, did not get on.
    pub(super) fn watch_riding(&mut self, player: EntityId) {
        let vehicle = self.entities.riding.vehicle_of(player);
        let aboard: Vec<EntityId> = vehicle.map_or_else(Vec::new, |v| self.passengers(v).collect());
        let in_lava = vehicle.is_some_and(|v| self.stands_in_lava(player, v));
        let at = self.activity.positions.get(&player);
        let here = at
            .filter(|_| in_lava)
            .and_then(|at| self.whereabouts(player, at.block()));
        let Some(watched) = self.advancements.get_mut(&player) else {
            return;
        };
        let boarded = watched.seats.as_ref().is_some_and(|(before, sat)| {
            vehicle.is_some() && (*before != vehicle || aboard.iter().any(|r| !sat.contains(r)))
        });
        watched.seats = Some((vehicle, aboard));
        let start = match here {
            Some(_) if watched.entered_lava.is_some() => watched.entered_lava.clone(),
            here => {
                watched.entered_lava = here;
                None
            }
        };
        if boarded {
            self.deed(player, || Deed::StartedRiding);
        }
        if let Some(start) = start {
            self.deed(player, || Deed::RodeInLava { start });
        }
    }

    /// Whether the foot of a vehicle is in lava.
    ///
    /// `ponytail:` all lava is as high as a source, also where it flows. Upgrade path: the
    /// height of each fluid from physics, as for water.
    fn stands_in_lava(&self, player: EntityId, vehicle: EntityId) -> bool {
        let Some(hull) = self.entities.riding.hull(vehicle) else {
            return false;
        };
        // A vehicle is in the world of its rider.
        let world = self.members.get(&player);
        let Some(chunks) = world.and_then(|w| self.chunks.get(w)) else {
            return false;
        };
        let Some(registry) = chunks.registry() else {
            return false;
        };
        let [x, y, z] = hull.position;
        let half = hull.width / 2.0 - INSET;
        let [x0, y0, z0] = block_of([x - half, y + INSET, z - half]);
        let [x1, _, z1] = block_of([x + half, y, z + half]);
        let below_surface = y + INSET < f64::from(y0) + LAVA_HEIGHT;
        below_surface
            && (x0..=x1).any(|x| {
                (z0..=z1).any(|z| {
                    let state = chunks.state([x, y0, z]);
                    state.and_then(|s| registry.block_name(s)) == Some("minecraft:lava")
                })
            })
    }
}
