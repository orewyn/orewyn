//! The batch search of a column of climates that differ in depth only.
//!
//! Temperature, humidity, continentalness, erosion and weirdness do not change with Y in the
//! dimensions that search a climate list, and the list has only a few depth ranges. So the
//! nearest entry of each depth range, by the other dimensions, is found once for a column,
//! and each height picks among those. The answer is the one of
//! [`BiomeSource::nearest`]: the first of the nearest leaves in tree order, and how near.

use super::parameters::Parameter;
use super::tree::{BiomeSource, Node};

/// The place of the depth in the search space.
const DEPTH: usize = 4;

/// Depth ranges that a source may have for its columns to be searched this way. The
/// overworld has four.
pub(super) const GROUPS: usize = 8;

/// The depth ranges of a source, and what each node of its tree holds of them.
pub(super) struct Depths {
    /// The distinct depth ranges of the leaves; empty when there are more than [`GROUPS`].
    ranges: Vec<Parameter>,
    /// For each node, a bit for each range that a leaf at or below it has.
    masks: Vec<u8>,
    /// For each node, its place in tree order, the order in which a search meets leaves.
    /// Four bytes each: a source has thousands of nodes, and the memory gate counts them.
    order: Vec<u32>,
}

impl Depths {
    /// `nodes` hold every node after the nodes below it, with the root last.
    pub(super) fn of(nodes: &[Node]) -> Self {
        let mut ranges: Vec<Parameter> = Vec::new();
        let mut masks = vec![0_u8; nodes.len()];
        for (at_node, node) in nodes.iter().enumerate() {
            match node {
                Node::Leaf { space, .. } => {
                    let at = ranges.iter().position(|r| *r == space[DEPTH]);
                    let at = at.unwrap_or_else(|| {
                        ranges.push(space[DEPTH]);
                        ranges.len() - 1
                    });
                    if at < GROUPS {
                        masks[at_node] = 1 << at;
                    }
                }
                Node::Sub { children, .. } => {
                    masks[at_node] = children.iter().fold(0, |all, &c| all | masks[c]);
                }
            }
        }
        if ranges.len() > GROUPS {
            ranges.clear();
        }
        let mut order = vec![0; nodes.len()];
        let mut open = vec![nodes.len().saturating_sub(1)];
        let mut next: u32 = 0;
        while let Some(at) = open.pop() {
            order[at] = next;
            next += 1;
            if let Some(Node::Sub { children, .. }) = nodes.get(at) {
                open.extend(children.iter().rev());
            }
        }
        Self {
            ranges,
            masks,
            order,
        }
    }
}

/// The nearest leaf of each depth range so far, by the other dimensions.
#[derive(Clone, Copy)]
struct Best {
    distance: i64,
    leaf: Option<usize>,
}

/// The nearest leaves of the column before, which bound the search of the next one.
#[derive(Clone, Copy, Debug, Default)]
pub struct ColumnMemory([Option<usize>; GROUPS]);

/// The squared distance to `target` without the depth, or `None` if it is not below `bound`.
fn flat_distance(space: &[Parameter; 7], target: &[i64; 7], bound: i64) -> Option<i64> {
    let mut total = 0;
    for (d, (p, t)) in space.iter().zip(target).enumerate() {
        if d != DEPTH {
            let d = p.distance(*t);
            total += d * d;
        }
    }
    (total < bound).then_some(total)
}

impl BiomeSource {
    /// The nearest leaf and its distance for each of `depths` (quantized) in the column whose
    /// other climate values are those of `target`, added to `out`. Returns `false`, having added nothing, when the
    /// source has too many depth ranges for this.
    pub(super) fn column(
        &self,
        target: [i64; 7],
        depths: impl Iterator<Item = i64>,
        memory: &mut ColumnMemory,
        out: &mut Vec<(usize, i64)>,
    ) -> bool {
        let ranges = &self.depths.ranges;
        if ranges.is_empty() {
            return false;
        }
        let mut best = [Best {
            distance: i64::MAX,
            leaf: None,
        }; GROUPS];
        for (slot, leaf) in best.iter_mut().zip(memory.0) {
            if let Some(leaf) = leaf {
                // One above, so that the search still finds the first leaf this near.
                let at = flat_distance(self.nodes[leaf].space(), &target, i64::MAX);
                slot.distance = at.unwrap_or(i64::MAX).saturating_add(1);
            }
        }
        self.visit_column(self.nodes.len() - 1, &target, &mut best);
        memory.0 = best.map(|b| b.leaf);
        for depth in depths {
            let mut nearest = (i64::MAX, u32::MAX, 0);
            for (range, found) in ranges.iter().zip(&best) {
                let Some(leaf) = found.leaf else { continue };
                let d = range.distance(depth);
                let candidate = (found.distance + d * d, self.depths.order[leaf], leaf);
                nearest = nearest.min(candidate);
            }
            out.push((nearest.2, nearest.0));
        }
        true
    }

    fn visit_column(&self, node: usize, target: &[i64; 7], best: &mut [Best; GROUPS]) {
        let Node::Sub { children, .. } = &self.nodes[node] else {
            // The root of a source with one entry.
            let at = flat_distance(self.nodes[node].space(), target, i64::MAX);
            best[0] = Best {
                distance: at.unwrap_or(i64::MAX),
                leaf: Some(node),
            };
            return;
        };
        for &child in children {
            // The worst answer so far among the ranges that the child holds.
            let mask = self.depths.masks[child];
            let mut bound = i64::MIN;
            for (group, found) in best.iter().enumerate() {
                if mask & (1 << group) != 0 {
                    bound = bound.max(found.distance);
                }
            }
            let Some(distance) = flat_distance(self.nodes[child].space(), target, bound) else {
                continue;
            };
            if matches!(self.nodes[child], Node::Leaf { .. }) {
                best[mask.trailing_zeros() as usize] = Best {
                    distance,
                    leaf: Some(child),
                };
            } else {
                self.visit_column(child, target, best);
            }
        }
    }
}
