//! Armour stands move as vanilla's living entities that nothing steers: they fall, currents
//! carry them, and what a piston or a minecart gives them of its speed takes them on.

use std::collections::BTreeMap;

use orewyn_shared::world::physics::{Aabb, Build, Drive, Mover, Physics};
use orewyn_shared::world::spawning::SpawnView as _;
use orewyn_shared::world::{PlacedBody, SavedPlaced, Stand, Vec3};

use crate::kernel::chunks::{WorldChunks, chunk_of};
use crate::kernel::entities::Gravity;
use crate::kernel::projectiles::Blocks;
use crate::kernel::structure_blocks::placed_size;
use crate::kernel::tick::State;
use crate::kernel::vehicle::block_of;

/// The highest step that a living entity walks up.
const STEP: f32 = 0.6;
/// How far under the world a stand is gone.
const VOID: i32 = 64;

/// What the kernel remembers of a stand between ticks. It is not saved.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct StandState {
    /// Its motion, in blocks per tick.
    pub(crate) velocity: [f64; 3],
    pub(crate) on_ground: bool,
    /// The tick of the last hit by hand.
    pub(super) hit: Option<u64>,
}

impl State {
    /// Moves the stands on by one tick.
    ///
    /// `ponytail:` every stand of the footprints runs its physics each tick. Upgrade path:
    /// let one at rest sleep until a block near it changes, once a profile shows them.
    pub(crate) fn tick_armor_stands(&mut self) {
        let mut moved = Vec::new();
        for (world, chunks) in &mut self.chunks {
            let Some(physics) = chunks.providers.physics.clone() else {
                continue;
            };
            let seen = |[x, _, z]: [i32; 3]| self.activity.in_footprint(world, x, z);
            let stands = move_stands(chunks, physics.as_ref(), seen);
            moved.extend(
                stands
                    .into_iter()
                    .map(|(from, to)| (world.clone(), from, to)),
            );
        }
        for (world, from, placed) in moved {
            self.keep_or_lose(&world, from, placed);
        }
    }

    /// Keeps a stand that moved, unless it left the world far below. One that rides is held by
    /// what it rides.
    pub(crate) fn keep_or_lose(&mut self, world: &str, from: Vec3, placed: SavedPlaced) {
        let rides = self.stand_rides(world, placed.uuid);
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        if rides {
            chunks.stands.remove(&placed.uuid);
            return;
        }
        if placed.position.y < f64::from(chunks.min_y() - VOID) {
            chunks.remove_placed(chunk_of(from.x, from.z), placed.uuid);
            chunks.stands.remove(&placed.uuid);
        } else {
            chunks.move_placed(from, placed);
        }
    }

    pub(crate) fn stand_rides(&self, world: &str, uuid: [u8; 16]) -> bool {
        let id = self.placed_number(world, uuid);
        id.is_some_and(|id| self.entities.riding.vehicle_of(id).is_some())
    }
}

/// One tick of the stands of a world in the blocks that `seen` names. Returns those that
/// moved: where each was, and what it is now.
fn move_stands(
    chunks: &mut WorldChunks,
    physics: &dyn Physics,
    seen: impl Fn([i32; 3]) -> bool,
) -> Vec<(Vec3, SavedPlaced)> {
    // Only what is seen now is remembered on: a stand that left takes nothing along.
    let mut states = BTreeMap::new();
    let mut moved = Vec::new();
    let mut resting = Vec::new();
    for chunk in chunks.placed_chunks() {
        for placed in chunk.placed.iter().flatten() {
            if !has_body(placed) || !seen(block_of(placed.position.into())) {
                continue;
            }
            let mut state = chunks.stands.get(&placed.uuid).copied().unwrap_or_default();
            // As vanilla, one without gravity does not move by itself.
            if matches!(Gravity::stored(&placed.nbt), Gravity::Pulls) {
                let at = live(chunks, physics, placed, &mut state);
                if at != placed.position {
                    let mut now = placed.clone();
                    now.position = at;
                    moved.push((placed.position, now));
                }
                resting.push((placed.uuid, at, body(placed, at)));
            }
            states.insert(placed.uuid, state);
        }
    }
    part_from_carts(chunks, &mut states, resting);
    chunks.stands = states;
    moved
}

/// As vanilla's `ArmorStand.pushEntities`: a stand and an empty minecart part.
fn part_from_carts(
    chunks: &mut WorldChunks,
    states: &mut BTreeMap<[u8; 16], StandState>,
    stands: Vec<([u8; 16], Vec3, Aabb)>,
) {
    for (uuid, at, body) in stands {
        let [x, z] = chunks.carts.push_stand(at.into(), body);
        if let Some(state) = states.get_mut(&uuid) {
            state.velocity[0] += x;
            state.velocity[2] += z;
        }
    }
}

/// Whether it is a stand that anything can move: no marker.
pub(crate) fn has_body(placed: &SavedPlaced) -> bool {
    matches!(&placed.body, PlacedBody::Stand(s) if s.flags & Stand::MARKER == 0)
}

fn body(placed: &SavedPlaced, at: Vec3) -> Aabb {
    let [width, height] = placed_size(placed, [1, 1]);
    Aabb::of_entity(at, width, height)
}

/// One tick of the physics of a stand. Returns where it is then.
fn live(
    chunks: &WorldChunks,
    physics: &dyn Physics,
    placed: &SavedPlaced,
    state: &mut StandState,
) -> Vec3 {
    let small = matches!(&placed.body, PlacedBody::Stand(s) if s.flags & Stand::SMALL != 0);
    // The sizes of `placed_size`, as the physics takes them.
    let (width, height) = if small { (0.25, 0.987_5) } else { (0.5, 1.975) };
    let build = Build {
        width,
        heights: [height; 3],
        eyes: [height * 0.9; 3],
        step: STEP,
        jump: Build::PLAYER.jump,
    };
    let mut body = Mover::at(build, placed.position);
    body.velocity = state.velocity.into();
    body.on_ground = state.on_ground;
    physics.live(&Blocks(chunks), &mut body, Drive::default());
    state.velocity = body.velocity.into();
    state.on_ground = body.on_ground;
    body.pos
}
