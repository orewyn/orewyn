//! A build as data: an ordered list of filled boxes. A plugin that bakes its own
//! world into its package describes it once and stamps it into each chunk (see
//! `orewyn::baked` in the SDK).
//!
//! ```
//! use orewyn_kit::blueprint::Blueprint;
//! use orewyn_kit::geom::BlockPos;
//!
//! let mut hut = Blueprint::new();
//! hut.fill(BlockPos::new(0, 64, 0), BlockPos::new(4, 67, 4), "minecraft:oak_planks");
//! hut.fill(BlockPos::new(1, 65, 1), BlockPos::new(3, 66, 3), "minecraft:air");
//! assert_eq!(hut.block_at(BlockPos::new(2, 65, 2)), Some("minecraft:air"));
//! ```

use alloc::vec::Vec;

use crate::geom::BlockPos;

/// One box of one block state, both corners included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paint {
    /// The corner with the lowest coordinates.
    pub min: BlockPos,
    /// The corner with the highest coordinates.
    pub max: BlockPos,
    /// The block state, such as `minecraft:oak_log[axis=y]`: the name alone, or with
    /// every property of the block.
    pub block: &'static str,
}

impl Paint {
    /// True when `pos` is inside the box.
    #[must_use]
    pub const fn holds(&self, pos: BlockPos) -> bool {
        pos.x >= self.min.x
            && pos.x <= self.max.x
            && pos.y >= self.min.y
            && pos.y <= self.max.y
            && pos.z >= self.min.z
            && pos.z <= self.max.z
    }
}

/// Boxes in the order they are painted: a later box wins over an earlier one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Blueprint {
    paints: Vec<Paint>,
}

impl Blueprint {
    /// A blueprint with nothing in it.
    #[must_use]
    pub const fn new() -> Self {
        Self { paints: Vec::new() }
    }

    /// Fills the box between two corners, in any order, with `block`.
    pub fn fill(&mut self, a: BlockPos, b: BlockPos, block: &'static str) -> &mut Self {
        self.paints.push(Paint {
            min: BlockPos::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)),
            max: BlockPos::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)),
            block,
        });
        self
    }

    /// Sets one block.
    pub fn set(&mut self, pos: BlockPos, block: &'static str) -> &mut Self {
        self.fill(pos, pos, block)
    }

    /// The boxes, in painting order.
    #[must_use]
    pub fn paints(&self) -> &[Paint] {
        &self.paints
    }

    /// The block at `pos`, or `None` where the blueprint paints nothing.
    #[must_use]
    pub fn block_at(&self, pos: BlockPos) -> Option<&'static str> {
        self.paints
            .iter()
            .rev()
            .find(|p| p.holds(pos))
            .map(|p| p.block)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_later_box_wins_and_corners_come_in_any_order() {
        let mut b = Blueprint::new();
        b.fill(BlockPos::new(2, 2, 2), BlockPos::new(0, 0, 0), "a");
        b.set(BlockPos::new(1, 1, 1), "b");
        assert_eq!(b.block_at(BlockPos::new(1, 1, 1)), Some("b"));
        assert_eq!(b.block_at(BlockPos::new(0, 2, 0)), Some("a"));
        assert_eq!(b.block_at(BlockPos::new(3, 0, 0)), None);
    }
}
