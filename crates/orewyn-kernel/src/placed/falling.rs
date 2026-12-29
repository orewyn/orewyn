//! Armour stands fall onto what is below them, as vanilla's living entities.

use std::collections::BTreeMap;

use orewyn_shared::world::behaviour::BlockView as _;
use orewyn_shared::world::physics::{Aabb, Physics};
use orewyn_shared::world::spawning::SpawnView as _;
use orewyn_shared::world::{PlacedBody, SavedPlaced, Stand};

use crate::kernel::chunks::WorldChunks;
use crate::kernel::entities::Gravity;
use crate::kernel::projectiles::Blocks;
use crate::kernel::structure_blocks::placed_size;
use crate::kernel::tick::State;
use crate::kernel::vehicle::block_of;

/// Vanilla's gravity and drag of a living entity.
const PULL: f64 = 0.08;
const DRAG: f64 = 0.98;
/// The least motion that the physics did not allow, which counts as a collision.
const BLOCKED: f64 = 1.0e-7;
/// How far under the world a stand is gone.
const VOID: i32 = 64;

/// What the kernel remembers of a stand between ticks. It is not saved.
#[derive(Debug, Default)]
pub(crate) struct StandState {
    /// How fast it falls, downwards negative.
    speed: f64,
    /// The tick of the last hit by hand.
    pub(super) hit: Option<u64>,
}

impl State {
    /// Moves the stands that nothing holds up.
    ///
    /// `ponytail:` every stand of the footprints is looked at each tick, and nothing but
    /// gravity moves one. Upgrade path: wake them on a block change, once a profile shows
    /// them; pushes of pistons and water with the physics of mobs.
    pub(crate) fn tick_armor_stands(&mut self) {
        let mut moved = Vec::new();
        for (world, chunks) in &mut self.chunks {
            let Some(physics) = chunks.providers.physics.clone() else {
                continue;
            };
            // Only what is seen now is remembered on: a stand that left takes nothing along.
            let mut states = BTreeMap::new();
            for chunk in chunks.placed_chunks() {
                for placed in chunk.placed.iter().flatten() {
                    let [x, _, z] = block_of(placed.position.into());
                    if !falls(placed) || !self.activity.in_footprint(world, x, z) {
                        continue;
                    }
                    let known = chunks.stands.get(&placed.uuid);
                    let (speed, hit) = known.map_or((0.0, None), |s| (s.speed, s.hit));
                    let (speed, way) = fall(chunks, physics.as_ref(), placed, speed);
                    states.insert(placed.uuid, StandState { speed, hit });
                    if way != 0.0 {
                        let mut placed = placed.clone();
                        placed.position.y += way;
                        moved.push((world.clone(), placed));
                    }
                }
            }
            chunks.stands = states;
        }
        for (world, placed) in moved {
            self.keep_or_lose(&world, placed);
        }
    }

    /// Keeps a stand that moved, unless it left the world far below. One that rides is held by
    /// what it rides.
    fn keep_or_lose(&mut self, world: &str, placed: SavedPlaced) {
        let id = self.placed_number(world, placed.uuid);
        let rides = id.is_some_and(|id| self.entities.riding.vehicle_of(id).is_some());
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        if rides {
            chunks.stands.remove(&placed.uuid);
            return;
        }
        let [x, y, z] = <[f64; 3]>::from(placed.position);
        if y < f64::from(chunks.min_y() - VOID) {
            chunks.remove_placed(crate::kernel::chunks::chunk_of(x, z), placed.uuid);
            chunks.stands.remove(&placed.uuid);
        } else {
            chunks.update_placed(placed);
        }
    }
}

/// Whether gravity is a matter for it: it is a stand, and no marker.
fn falls(placed: &SavedPlaced) -> bool {
    matches!(&placed.body, PlacedBody::Stand(s) if s.flags & Stand::MARKER == 0)
}

/// The speed after this tick and how far the stand goes in it.
fn fall(
    chunks: &WorldChunks,
    physics: &dyn Physics,
    placed: &SavedPlaced,
    speed: f64,
) -> (f64, f64) {
    if Gravity::stored(&placed.nbt).of(PULL) == 0.0 {
        return (0.0, 0.0);
    }
    let [width, height] = placed_size(placed, [1, 1]);
    let body = Aabb::of_entity(placed.position, width, height);
    let motion = [0.0, speed, 0.0].into();
    let [_, way, _] = <[f64; 3]>::from(physics.collide(&Blocks(chunks), body, motion, 0.0, false));
    let left = if (way - speed).abs() > BLOCKED {
        0.0
    } else {
        speed
    };
    let state = chunks.state(block_of(placed.position.into()));
    let next = if state.is_some_and(|s| physics.is_water(s)) {
        left * 0.8 - PULL / 16.0
    } else {
        (left - PULL) * DRAG
    };
    (next, way)
}
