//! Block queries and marks that several features share.

use crate::vanilla::worldgen::math::java;
use std::collections::BTreeSet;

use super::height::prime;
use super::{Region, index};
use crate::vanilla::worldgen::features::heightmap::Heightmap;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::registry::{State, flag};

impl Region {
    /// Whether the state at a position has a flag.
    #[must_use]
    pub fn has(&self, x: i32, y: i32, z: i32, flag: u64) -> bool {
        self.shared.registry.has(self.get(x, y, z), flag)
    }

    /// `isAir` at a position.
    #[must_use]
    pub fn is_air(&self, x: i32, y: i32, z: i32) -> bool {
        self.has(x, y, z, flag::AIR)
    }

    /// A heightmap of the chunk at `pos`, computed from its blocks as they are now: heights
    /// above the lowest block, `z * 16 + x`.
    #[must_use]
    pub fn fresh_heights(&self, pos: (i32, i32), map: Heightmap) -> Option<Vec<i16>> {
        let chunk = self.chunk(pos)?;
        Some(prime(&self.shared, &chunk.states, self.extent, map))
    }

    /// `isFaceSturdy(level, pos, face)`.
    #[must_use]
    pub fn is_sturdy(&self, pos: [i32; 3], face: Dir) -> bool {
        let at = java::count(Dir::ALL.iter().position(|d| *d == face).unwrap_or(0)).cast_unsigned();
        self.has(pos[0], pos[1], pos[2], 1 << (flag::STURDY_SHIFT + at))
    }

    /// `MultifaceBlock.canAttachTo`: the block at `pos + towards` covers the face it shows us.
    // ponytail: the collision shape's face counts only for full blocks, so a block with one full
    // collision face and no sturdy one is refused. Upgrade path: a flag per face in
    // `BlockReport.java`.
    #[must_use]
    pub fn can_attach(&self, pos: [i32; 3], towards: Dir) -> bool {
        let n = towards.from(pos);
        self.is_sturdy(n, towards.opposite()) || self.has(n[0], n[1], n[2], flag::FULL_COLLISION)
    }

    /// Makes structure pieces remember what they placed once, as vanilla does. Only for a
    /// world whose chunks are all decorated here, in one order: the blocks then depend on it.
    pub fn remember_placements(&mut self) {
        self.placed_once.get_or_insert_default();
    }

    /// The pieces' memory, when [`Self::remember_placements`] was called: whether the piece
    /// at `key` has placed its thing.
    pub(crate) fn placed_once(&mut self) -> Option<&mut BTreeSet<[i32; 3]>> {
        self.placed_once.as_mut()
    }

    /// `Feature.markAboveForPostProcessing`: up to two blocks above, until air.
    pub fn mark_above(&mut self, pos: [i32; 3]) {
        for dy in 1..=2 {
            if self.is_air(pos[0], pos[1] + dy, pos[2]) {
                return;
            }
            self.mark(pos[0], pos[1] + dy, pos[2]);
        }
    }
}

impl Region {
    /// `section.setBlockState(..., false)`: a write that skips the heightmaps, as ore placement does.
    pub fn set_raw(&mut self, x: i32, y: i32, z: i32, state: State) {
        if !self.in_height(y) {
            return;
        }
        let min_y = self.min_y();
        if let Some(chunk) = self.chunks.get_mut(&(x >> 4, z >> 4)) {
            chunk.states[index(min_y, x, y, z)] = state;
        }
    }

    /// Keeps the chunks for which `keep` is true.
    pub fn retain(&mut self, keep: impl Fn((i32, i32)) -> bool) {
        self.chunks.retain(|p, _| keep(*p));
    }
}
