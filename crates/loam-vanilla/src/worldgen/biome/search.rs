//! `RTree.search`: the nearest entry of a [`BiomeSource`] to a climate.

use std::sync::Arc;

use super::parameters::TargetPoint;
use super::tree::{BiomeSource, Node};

/// The last leaf a search found. Vanilla keeps it per thread and starts the next search
/// from it, which only matters for exact ties.
// ponytail: the caller owns the memory, so a chunk's biomes do not depend on which
// thread ran before. Upgrade path: none needed; vanilla's tie behaviour depends on thread
// order, so reference chunks that hit it are in the load-order exclusion list.
#[derive(Clone, Copy, Debug, Default)]
pub struct SearchMemory(Option<usize>);

impl BiomeSource {
    /// `findValue(target)`: the biome nearest to `target`. The leaf in `memory` wins an
    /// exact tie, as vanilla's last result does.
    pub fn find(&self, target: TargetPoint, memory: &mut SearchMemory) -> &str {
        let target = target.array();
        let bound = self.bound_of(memory, &target);
        self.search(&target, bound, memory)
    }

    /// The biome of [`Self::nearest`]: [`Self::find`] with an empty memory, and faster when
    /// `hint` is near the answer.
    pub fn find_near(&self, target: TargetPoint, hint: &mut SearchMemory) -> &Arc<str> {
        self.biome_of(self.nearest(target, hint).0)
    }

    /// The first of the nearest leaves in tree order, and its distance. It is faster when
    /// `hint` is near the answer, as the previous position of a grid is: the hint only
    /// prunes the search, so it never changes the leaf.
    pub(super) fn nearest(&self, target: TargetPoint, hint: &mut SearchMemory) -> (usize, i64) {
        let target = target.array();
        let bound = self.bound_of(hint, &target).saturating_add(1);
        hint.0 = None;
        self.search(&target, bound, hint);
        (hint.0.unwrap_or(self.root), self.bound_of(hint, &target))
    }

    /// `leaf`, or `last` when it is as near to `target` as `distance`, which is that of
    /// `leaf`: vanilla starts each search from the leaf of the search before, which then
    /// wins an exact tie.
    pub(super) fn prefer(
        &self,
        last: Option<usize>,
        (leaf, distance): (usize, i64),
        target: TargetPoint,
    ) -> usize {
        let near = |l: usize| {
            let space = &self.nodes[l];
            space.distance_below(&target.array(), distance.saturating_add(1))
        };
        match last {
            Some(last) if last != leaf && near(last).is_some() => last,
            _ => leaf,
        }
    }

    fn bound_of(&self, memory: &SearchMemory, target: &[i64; 7]) -> i64 {
        memory
            .0
            .and_then(|leaf| self.nodes[leaf].distance_below(target, i64::MAX))
            .unwrap_or(i64::MAX)
    }

    /// Finds the first leaf in tree order that is nearest, if it is nearer than `bound`,
    /// and leaves it in `memory`.
    fn search(&self, target: &[i64; 7], mut bound: i64, memory: &mut SearchMemory) -> &Arc<str> {
        self.visit(self.root, target, &mut bound, &mut memory.0);
        self.biome_of(memory.0.unwrap_or(self.root))
    }

    /// The biome of a leaf.
    pub(super) fn biome_of(&self, leaf: usize) -> &Arc<str> {
        match &self.nodes[leaf] {
            Node::Leaf { value, .. } => &self.biomes[*value],
            // A source has at least one entry, so a search always ends at a leaf.
            Node::Sub { .. } => &self.biomes[0],
        }
    }

    fn visit(&self, node: usize, target: &[i64; 7], bound: &mut i64, best: &mut Option<usize>) {
        let Node::Sub { children, .. } = &self.nodes[node] else {
            // The root of a source with one entry.
            *best = Some(node);
            return;
        };
        for &child in children {
            let Some(distance) = self.nodes[child].distance_below(target, *bound) else {
                continue;
            };
            if matches!(self.nodes[child], Node::Leaf { .. }) {
                *bound = distance;
                *best = Some(child);
            } else {
                self.visit(child, target, bound, best);
            }
        }
    }
}
