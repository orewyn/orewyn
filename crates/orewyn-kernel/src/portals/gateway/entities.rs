//! Entities that are no player go through end gateways. Ender pearls go with the shots.

use std::collections::BTreeSet;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::physics::Aabb;

use super::{Opened, Traveller};
use crate::kernel::entities::{Entity, sizes};
use crate::kernel::portals::travel::Travel;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The entities that no portal takes.
const STAYS: [&str; 9] = [
    "ender_dragon",
    "wither",
    "end_crystal",
    "item_frame",
    "glow_item_frame",
    "painting",
    "leash_knot",
    "lightning_bolt",
    "fishing_bobber",
];

impl State {
    /// Starts the way through an end gateway of `world` to `exit`.
    pub(super) fn cross(&mut self, traveller: EntityId, world: String, exit: Pos, exact: bool) {
        let travel = Travel::through_gateway(world, exit, exact, self.tick);
        self.portals.travels.insert(traveller, travel);
    }

    /// Sends the entities that are in an open gateway on their way through it.
    pub(super) fn enter_entities(&mut self) {
        // By the name of the world, then by ID.
        let mut near: BTreeSet<(&String, EntityId)> = BTreeSet::new();
        for (world, chunks) in &self.chunks {
            for &pos in chunks.live.gateways.keys() {
                let gate = Aabb::of_block(pos.into());
                let around = self.entities.all.close(world, &gate);
                near.extend(around.into_iter().map(|id| (world, id)));
            }
        }
        if near.is_empty() && self.portals.rested.is_empty() {
            return;
        }
        let inside: Vec<(EntityId, String, Pos)> = near
            .into_iter()
            .filter_map(|(world, id)| {
                let e = self.entities.all.get(&id)?;
                Some((id, world.clone(), self.gateway_around(id, e)?))
            })
            .collect();
        self.portals.tick_rested(&inside);
        for (id, world, pos) in inside {
            if self.portals.travels.contains_key(&id) || self.portals.rested.contains_key(&id) {
                continue;
            }
            match self.open_gateway(&world, pos) {
                Opened::Exit(exit, exact) => {
                    self.portals.rest_entity(id);
                    self.cross(id, world, exit, exact);
                }
                Opened::Unlinked => {
                    self.wait_at_gateway(&world, pos, Traveller::Entity(id));
                }
                Opened::Shut => {}
            }
        }
    }

    /// Sets an entity down at the exit of a gateway, at rest.
    pub(in crate::portals) fn land_entity(&mut self, id: EntityId, position: [f64; 3]) {
        if let Some(e) = self.entities.all.get_mut(&id) {
            e.position = position;
            e.velocity = [0.0; 3];
            // It may be in another region now, which queries see.
            self.store.touch_layout();
        }
    }

    /// The gateway that the box of an entity is in, if it is one that can travel.
    fn gateway_around(&self, id: EntityId, e: &Entity) -> Option<Pos> {
        let kind = e.kind.info()?.name;
        let kind = kind.strip_prefix("minecraft:").unwrap_or(kind);
        // ponytail: what rides or carries a rider stays. Upgrade path: move the whole ride.
        let riding = !e.riders.is_empty() || self.entities.riding.vehicle_of(id).is_some();
        if e.shot.is_some() || riding || STAYS.contains(&kind) {
            return None;
        }
        let gateways = &self.chunks.get(e.world())?.live.gateways;
        let (width, height) = sizes::target_size(kind, e)?;
        let [x, y, z] = e.position;
        let half = width / 2.0;
        #[expect(clippy::cast_possible_truncation, reason = "positions are bounded")]
        let span =
            |low: f64, high: f64| (low + 1.0e-5).floor() as i32..=(high - 1.0e-5).floor() as i32;
        let mut blocks = span(y, y + height).flat_map(|by| {
            span(z - half, z + half)
                .flat_map(move |bz| span(x - half, x + half).map(move |bx| [bx, by, bz]))
        });
        blocks.find(|pos| gateways.contains_key(pos))
    }
}
