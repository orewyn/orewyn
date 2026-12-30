//! Collision for plugins: how far boxes get in the chunks that plugins read, with the physics of
//! the world ([ADR-0149](../../../../docs/adr/ADR-0149-collision-shapes-and-vanilla-physics.md)).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use orewyn_shared::world::physics::{Aabb, BlockReader};
use orewyn_shared::world::{Chunk, ChunkPos};

use super::Worlds;
use super::blocks::Snapshot;

/// The most blocks that the boxes of one call may sweep together.
const MAX_SWEEP: f64 = 65_536.0;

/// A box that tries to move.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxMove {
    /// Where its feet are.
    pub feet: [f64; 3],
    /// How far it wants to go.
    pub motion: [f64; 3],
    /// The width.
    pub width: f32,
    /// The height.
    pub height: f32,
    /// The highest step it climbs.
    pub step: f32,
    /// Whether it stands on the ground.
    pub on_ground: bool,
}

impl BoxMove {
    /// The blocks that the box can touch, at most; `None` for numbers that no box has.
    fn sweep(&self) -> Option<f64> {
        let sizes = [self.width, self.height, self.step].map(f64::from);
        let sane = self.feet.iter().chain(&self.motion).all(|v| v.is_finite())
            && sizes.iter().all(|v| v.is_finite() && *v >= 0.0);
        let [width, height, step] = sizes;
        let [x, y, z] = self.motion.map(f64::abs);
        // A box between two blocks touches both, and a fence below it reaches up.
        sane.then_some((x + width + 2.0) * (y + height + step + 3.0) * (z + width + 2.0))
    }
}

/// The physics of each world that has one, by world ID.
#[derive(Clone, Default)]
pub(super) struct Physics(BTreeMap<String, Arc<dyn orewyn_shared::world::physics::Physics>>);

impl Physics {
    pub fn of(&self, world: &str) -> Option<Arc<dyn orewyn_shared::world::physics::Physics>> {
        self.0.get(world).map(Arc::clone)
    }
}

impl fmt::Debug for Physics {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.0.keys()).finish()
    }
}

/// The published chunks of one world. The last chunk is kept: the next block is mostly in it.
pub(super) struct Published<'a> {
    chunks: Option<&'a imbl::OrdMap<ChunkPos, Arc<Chunk>>>,
    last: RefCell<Option<(ChunkPos, Option<&'a Chunk>)>>,
}

impl<'a> Published<'a> {
    pub fn of(chunks: &'a Snapshot, world: &str) -> Self {
        Self {
            chunks: chunks.get(world),
            last: RefCell::new(None),
        }
    }
}

impl BlockReader for Published<'_> {
    fn block(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        let at = ChunkPos::of_block(x, z);
        let mut last = self.last.borrow_mut();
        let chunk = match *last {
            Some((pos, chunk)) if pos == at => chunk,
            _ => {
                let chunk = self.chunks?.get(&at).map(Arc::as_ref);
                *last = Some((at, chunk));
                chunk
            }
        };
        chunk?.block(x, y, z)
    }
}

impl Worlds {
    /// Sets the physics of the worlds that have one.
    pub fn set_physics(
        &self,
        physics: BTreeMap<String, Arc<dyn orewyn_shared::world::physics::Physics>>,
    ) {
        self.physics.set(Physics(physics));
    }

    /// Whether a state has a collision box in the physics of a world.
    ///
    /// # Errors
    ///
    /// A world without physics.
    pub fn has_collision(&self, world: &str, state: u32) -> Result<bool, String> {
        let physics = self
            .physics
            .read()
            .map_err(|_| super::lock_err())?
            .of(world);
        let physics = physics.ok_or_else(|| format!("world `{world}` has no physics"))?;
        Ok(!physics.boxes(state).is_empty())
    }

    /// The motion that is left of each move when the blocks of a world have stopped it.
    ///
    /// # Errors
    ///
    /// A world without physics, a number that is not finite, or boxes that sweep too many blocks.
    pub fn collide(&self, world: &str, moves: &[BoxMove]) -> Result<Vec<[f64; 3]>, String> {
        let physics = self
            .physics
            .read()
            .map_err(|_| super::lock_err())?
            .of(world)
            .ok_or_else(|| format!("world `{world}` has no physics"))?;
        let swept = moves
            .iter()
            .map(BoxMove::sweep)
            .sum::<Option<f64>>()
            .ok_or("a box needs finite numbers and sizes of at least 0")?;
        if swept > MAX_SWEEP {
            return Err(format!(
                "the boxes of one call sweep at most {MAX_SWEEP} blocks"
            ));
        }
        let chunks = self.chunks.read().map_err(|_| super::lock_err())?;
        let blocks = Published::of(&chunks, world);
        Ok(moves
            .iter()
            .map(|m| {
                let body = Aabb::of_entity(m.feet.into(), m.width.into(), m.height.into());
                let motion = m.motion.into();
                physics
                    .collide(&blocks, body, motion, m.step.into(), m.on_ground)
                    .into()
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(motion: [f64; 3]) -> BoxMove {
        BoxMove {
            feet: [0.5, 64.0, 0.5],
            motion,
            width: 0.6,
            height: 1.8,
            step: 0.6,
            on_ground: true,
        }
    }

    #[test]
    fn a_walk_is_cheap_and_a_box_that_sweeps_a_world_is_not() {
        assert!(walk([0.3, -0.1, 0.3]).sweep().unwrap() < 64.0);
        assert!(walk([1000.0, 0.0, 1000.0]).sweep().unwrap() > MAX_SWEEP);
    }

    #[test]
    fn numbers_that_no_box_has_are_refused() {
        assert_eq!(walk([f64::NAN, 0.0, 0.0]).sweep(), None);
        assert_eq!(
            BoxMove {
                height: -1.0,
                ..walk([0.0; 3])
            }
            .sweep(),
            None
        );
    }
}
