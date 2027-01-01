//! The flight and landing of falling blocks in one tick.

use std::collections::BTreeSet;
use std::sync::Arc;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::{BlockView, Fall, Landing, Pos};
use orewyn_shared::world::game_rules::ENTITY_DROPS;
use orewyn_shared::world::physics::{Aabb, BlockReader, Physics};
use orewyn_shared::world::ticks::TickRandom;

use super::{Faller, block_of, chunk_at};
use crate::kernel::blocks::write::Editor;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::entities::Gravity;

/// The width and height of a falling block.
pub(crate) const SIZE: f64 = 0.98;
/// Vanilla's gravity and air drag.
pub(super) const GRAVITY: f64 = 0.04;
pub(super) const DRAG: f64 = 0.98;
/// The least motion that the physics did not allow, which counts as a collision.
pub(super) const BLOCKED: f64 = 1.0e-5;
/// Ticks after which a block that left the world goes, and after which any block goes.
const OUTSIDE_LIFE: u32 = 100;
const LIFE: u32 = 600;
/// Keeps the random source of a landing apart from those of the ticks.
const SALT: u64 = 0xFA11;

pub(super) struct Blocks<'a>(pub(super) &'a WorldChunks);

impl BlockReader for Blocks<'_> {
    fn block(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        self.0.state([x, y, z])
    }
}

/// What the blocks that the box is in keep of its speed.
fn slowed(chunks: &WorldChunks, [x, y, z]: [f64; 3]) -> Option<f64> {
    let [x, low, z] = block_of([x, y + BLOCKED, z]);
    let [_, high, _] = block_of([0.0, y + SIZE - BLOCKED, 0.0]);
    (low..=high)
        .filter_map(|y| chunks.state([x, y, z]))
        .find_map(|s| chunks.behaviour(s)?.slows_fall(s))
}

impl Faller {
    /// Gravity and the move of one tick. Returns what the provider needs for the landing.
    fn fly(&mut self, chunks: &WorldChunks, physics: &dyn Physics) -> Fall {
        self.time = self.time.saturating_add(1);
        self.velocity[1] -= self.gravity.of(GRAVITY);
        let [x, mut motion, z] = self.velocity;
        if let Some(kept) = self.slowed.take() {
            motion *= kept;
            self.velocity[1] = 0.0;
        }
        let [_, from_y, _] = block_of(self.position);
        let body = Aabb::of_entity(self.position.into(), SIZE, SIZE);
        let way = [x, motion, z];
        let done = <[f64; 3]>::from(physics.collide(&Blocks(chunks), body, way.into(), 0.0, false));
        self.position = std::array::from_fn(|a| self.position[a] + done[a]);
        let moved = done[1];
        for a in [0, 2] {
            if (done[a] - way[a]).abs() > BLOCKED {
                self.velocity[a] = 0.0;
            }
        }
        let blocked = (moved - motion).abs() > BLOCKED;
        if blocked {
            self.velocity[1] = 0.0;
        }
        self.slowed = slowed(chunks, self.position);
        let pos = block_of(self.position);
        let wet = chunks.state(pos).is_some_and(|s| chunks.is_water(s));
        let fallen = self.distance - moved.min(0.0);
        self.distance = if wet || self.slowed.is_some() {
            0.0
        } else {
            fallen
        };
        Fall {
            pos,
            from_y,
            state: self.state,
            on_ground: blocked && motion < 0.0,
            distance: fallen,
        }
    }
}

impl Editor<'_> {
    /// Turns the block at `pos` into a falling one. It stays where the world has no physics.
    pub(crate) fn fall(&mut self, [x, y, z]: Pos) {
        let pos = [x, y, z];
        let Some(state) = self.chunks.state(pos) else {
            return;
        };
        if self.chunks.providers.physics.is_none() || state == self.chunks.air() {
            return;
        }
        let left = self.left_behind(state, self.chunks.air());
        let dry = self.chunks.dried(state);
        let column = self.column_of(pos, state);
        self.add_faller([x, y, z], dry, column);
        self.set(pos, left, true);
    }

    /// A falling `state` from the block position `pos`, where no such block need be. Nothing
    /// for air, a state that there is not, a chunk that is not loaded or a world without
    /// physics.
    pub(crate) fn spawn_falling(&mut self, pos: Pos, state: u32) {
        let registry = self.chunks.registry();
        let known = registry.is_some_and(|r| r.state(state).is_some());
        let loaded = self.chunks.state(pos).is_some();
        if known && loaded && state != self.chunks.air() && self.chunks.providers.physics.is_some()
        {
            let column = self.column_of(pos, state);
            self.add_faller(pos, state, column);
        }
    }

    fn add_faller(&mut self, [x, y, z]: Pos, state: u32, column: u32) {
        self.chunks.falls.add(Faller {
            state,
            position: [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5],
            velocity: [0.0; 3],
            fuse: None,
            owner: None,
            gravity: Gravity::Pulls,
            time: 0,
            column,
            distance: 0.0,
            slowed: None,
            nbt: Vec::new(),
        });
        self.chunks.touch(ChunkPos::of_block(x, z));
    }

    /// Moves the falling blocks in the `active` chunks by one tick and lands those that arrive.
    pub(crate) fn step_falls(&mut self, active: &BTreeSet<ChunkPos>) {
        let Some(physics) = self.chunks.providers.physics.as_ref().map(Arc::clone) else {
            return;
        };
        let ids: Vec<u64> = self.chunks.falls.all.keys().copied().collect();
        for id in ids {
            self.step_fall(id, active, &*physics);
        }
    }

    fn step_fall(&mut self, id: u64, active: &BTreeSet<ChunkPos>, physics: &dyn Physics) {
        let Some(mut faller) = self.chunks.falls.all.remove(&id) else {
            return;
        };
        let chunk = chunk_at(faller.position);
        if !active.contains(&chunk) || self.chunks.full(chunk).is_none() {
            self.chunks.falls.all.insert(id, faller);
            return;
        }
        if faller.fuse.is_some() {
            self.step_tnt(id, faller, physics);
            return;
        }
        let fall = faller.fly(self.chunks, physics);
        self.chunks.touch(chunk);
        let [x, y, z] = fall.pos.map(|v| i64::from(v).cast_unsigned());
        let seed = self.chunks.seed().cast_unsigned();
        let now = self.chunks.now().cast_unsigned();
        let mut random = TickRandom::new(&[seed, SALT, x, y, z, now]);
        let landing = self.chunks.behaviour(fall.state).map_or(
            Landing::Break {
                state: fall.state,
                event: None,
            },
            |b| b.land(&self.chunks.near(), &fall, &mut random),
        );
        let gone = faller.time > LIFE
            || (faller.time > OUTSIDE_LIFE && !self.chunks.inside_height(fall.pos[1]));
        // Back first: the blocks of a landing may start more blocks to fall.
        if fall.on_ground {
            self.weigh(&fall, &faller);
        }
        let nbt = faller.nbt.clone();
        self.chunks.falls.all.insert(id, faller.damped());
        if let Some(to) = self.chunks.falls.moved(id, chunk) {
            self.chunks.touch(to);
        }
        match landing {
            Landing::Fly if !gone => {}
            Landing::Fly => self.drop_fall(id, fall.pos, fall.state, None),
            Landing::Break { state, event } => self.drop_fall(id, fall.pos, state, event),
            Landing::Destroy { event } => {
                self.chunks.falls.remove(id);
                self.level_event(fall.pos, event);
            }
            Landing::Place(blocks) => {
                self.chunks.falls.remove(id);
                for (pos, state) in blocks {
                    let state = self.arriving(pos, fall.state, state);
                    self.set(pos, state, true);
                    if pos == fall.pos && !nbt.is_empty() {
                        let landed = (pos, state, nbt.clone());
                        self.chunks.falls.placed.push(landed);
                    }
                }
            }
        }
    }
}

impl Editor<'_> {
    /// Ends a falling block that leaves an item of `state`, unless entities drop nothing.
    fn drop_fall(&mut self, id: u64, pos: Pos, state: u32, event: Option<i32>) {
        let at = self.chunks.falls.all.get(&id).map(|f| f.position);
        self.chunks.falls.remove(id);
        if let Some(at) = at.filter(|_| self.chunks.game_rules().bool(ENTITY_DROPS)) {
            self.level_event(pos, event);
            self.chunks.falls.dropped.push((at, state));
        }
    }
}

impl Faller {
    fn damped(mut self) -> Self {
        self.velocity = self.velocity.map(|v| v * DRAG);
        self
    }
}
