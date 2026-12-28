//! The memory of one search.

use orewyn_shared::world::BlockPos;

use super::nodes::Nodes;
use super::table::PosMap;

/// The memory of a search, reused from one request to the next.
#[derive(Debug, Default)]
pub struct Scratch {
    pub(super) nodes: Nodes,
    pub(super) kinds: PosMap,
    pub(super) neighbours: Vec<u32>,
    pub(super) targets: Vec<Target>,
    /// The corners of the box of blocks read.
    pub(super) bounds: Option<(BlockPos, BlockPos)>,
    /// Nodes visited by the last search.
    pub(super) visited: u32,
}

impl Scratch {
    pub(super) fn clear(&mut self) {
        self.nodes.clear();
        self.kinds.clear();
        self.targets.clear();
        self.bounds = None;
        self.visited = 0;
    }

    pub(super) fn read(&mut self, p: BlockPos) {
        let (min, max) = self.bounds.get_or_insert((p, p));
        *min = BlockPos {
            x: min.x.min(p.x),
            y: min.y.min(p.y),
            z: min.z.min(p.z),
        };
        *max = BlockPos {
            x: max.x.max(p.x),
            y: max.y.max(p.y),
            z: max.z.max(p.z),
        };
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Target {
    pub pos: BlockPos,
    pub best: u32,
    pub best_distance: f32,
    pub reached: bool,
}
