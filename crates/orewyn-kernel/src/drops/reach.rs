//! Which players are near which loose entities. Each player asks the entity index once, so
//! that the cost is what lies near players, not entities times players.

use std::collections::BTreeMap;

use orewyn_shared::world::physics::Aabb;

use crate::kernel::entities::Entity;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GameMode;

use super::{Content, EYES};

/// How far from the middle of a player something is taken, sideways and up and down:
/// vanilla's player box grown by 1 and 0.5.
const SIDE: f64 = 0.3 + 1.0 + 0.125;
const BELOW: f64 = 0.5 + 0.25;
const ABOVE: f64 = 1.8 + 0.5;
/// How far an orb is drawn to a player.
const DRAW: f64 = 8.0;

/// A player who can pick things up, and where they stand.
pub(super) struct Collector {
    pub uuid: uuid::Uuid,
    pub entity: EntityId,
    world: String,
    at: [f64; 3],
}

impl Collector {
    /// Whether they can take `e` where it lies.
    pub(super) fn reaches(&self, e: &Entity) -> bool {
        let owner = e.loose.as_ref().and_then(|l| l.owner);
        let [x, y, z] = self.at;
        let [dx, dy, dz] = [e.position[0] - x, e.position[1] - y, e.position[2] - z];
        let within = dx.abs() < SIDE && dz.abs() < SIDE && dy > -BELOW && dy < ABOVE;
        *e.world() == self.world && owner.is_none_or(|owner| owner == self.uuid) && within
    }
}

impl State {
    /// The players who can pick things up, in the order in which they are served.
    pub(super) fn collectors(&self) -> Vec<Collector> {
        let players = self.players.iter().filter_map(|(&uuid, &entity)| {
            let world = self.members.get(&entity)?;
            let mode = self.worlds.with_row(entity, |c| c.mode);
            let at = self.activity.positions.get(&entity)?.block();
            let takes = mode != Some(GameMode::Spectator) && !self.deaths.is_dead(entity);
            takes.then(|| Collector {
                uuid,
                entity,
                world: world.clone(),
                at,
            })
        });
        players.collect()
    }

    /// For each loose entity that a player can take this tick where it lies, those players.
    pub(super) fn within_reach(&mut self) -> BTreeMap<EntityId, Vec<(uuid::Uuid, EntityId)>> {
        let mut found = BTreeMap::<_, Vec<_>>::new();
        for player in self.collectors() {
            let [x, y, z] = player.at;
            let area = Aabb {
                min: [x - SIDE, y - BELOW, z - SIDE].into(),
                max: [x + SIDE, y + ABOVE, z + SIDE].into(),
            };
            for id in self.entities.all.near(&player.world, &area) {
                let e = self.entities.all.get(&id);
                let takes = |e: &Entity| {
                    e.loose.as_ref().is_some_and(|l| l.delay == 0) && player.reaches(e)
                };
                if e.is_some_and(takes) {
                    found
                        .entry(id)
                        .or_default()
                        .push((player.uuid, player.entity));
                }
            }
        }
        found
    }

    /// Pulls each orb of `active` towards the nearest player within reach of it.
    pub(super) fn draw_orbs(&mut self, active: &[EntityId]) {
        let orb =
            |e: &Entity| matches!(e.loose.as_ref().map(|l| &l.content), Some(Content::Orb(_)));
        if !active
            .iter()
            .any(|id| self.entities.all.get(id).is_some_and(orb))
        {
            return;
        }
        // The distance to the nearest player so far, and the way to them.
        let mut nearest = BTreeMap::<EntityId, (f64, [f64; 3])>::new();
        for player in self.collectors() {
            let [x, y, z] = player.at;
            let middle = y + EYES / 2.0;
            let area = Aabb {
                min: [x - DRAW, middle - DRAW, z - DRAW].into(),
                max: [x + DRAW, middle + DRAW, z + DRAW].into(),
            };
            for id in self.entities.all.near(&player.world, &area) {
                let Some(e) = self.entities.all.get(&id).filter(|e| orb(e)) else {
                    continue;
                };
                let way = [x - e.position[0], middle - e.position[1], z - e.position[2]];
                let far = way.iter().map(|v| v * v).sum::<f64>().sqrt();
                let nearer = nearest.get(&id).is_none_or(|&(best, _)| far < best);
                if far < DRAW && far > 0.0 && nearer {
                    nearest.insert(id, (far, way));
                }
            }
        }
        for &id in active {
            let Some(&(far, way)) = nearest.get(&id) else {
                continue;
            };
            let pull = (1.0 - far / DRAW).powi(2) * 0.1 / far;
            if let Some(e) = self.entities.all.get_mut(&id) {
                for (v, d) in e.velocity.iter_mut().zip(way) {
                    *v += d * pull;
                }
            }
        }
    }
}
