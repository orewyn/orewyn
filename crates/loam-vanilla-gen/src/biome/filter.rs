//! Whether a biome of a set can be the nearest anywhere in a column, from one climate sample.
//!
//! In a column only the depth changes when the other climate values do not depend on Y. The
//! squared distance of an entry is then a constant, its distance in the other dimensions,
//! plus the square of its depth distance. An entry whose depth interval holds that of
//! another is at every depth no farther in depth, so with a smaller constant it is nearer at
//! every depth: the other entry is never the nearest, whatever the height.

use std::collections::BTreeSet;

use super::parameters::{Parameter, TargetPoint};
use super::tree::{BiomeSource, Node};

/// The index of the depth among the dimensions of the search tree.
const DEPTH: usize = 4;

/// The wanted entries of one depth interval, and the entries that can rule them out. Each
/// list has one flag for each node of the tree: for an entry whether it is one of them, and
/// for an inner node whether one is below it.
struct Group {
    wanted: Vec<bool>,
    rivals: Vec<bool>,
}

/// The entries of one [`BiomeSource`] whose biome is in a set, by their depth interval.
#[derive(Default)]
pub struct BiomeFilter(Vec<Group>);

fn holds(outer: Parameter, inner: Parameter) -> bool {
    outer.min <= inner.min && outer.max >= inner.max
}

impl BiomeSource {
    /// The filter for the biomes that `accepts` holds for.
    #[must_use]
    pub fn filter(&self, accepts: impl Fn(&str) -> bool) -> BiomeFilter {
        let entries = || self.nodes.iter().filter_map(Node::entry);
        let depths: BTreeSet<(i64, i64)> = entries()
            .filter(|(_, value)| accepts(&self.biomes[*value]))
            .map(|(depth, _)| (depth.min, depth.max))
            .collect();
        let group = |(min, max): (i64, i64)| {
            let depth = Parameter { min, max };
            Group {
                wanted: self.flags(|d, biome| d == depth && accepts(biome)),
                // No farther in depth at any depth, and of another biome.
                rivals: self.flags(|d, biome| holds(d, depth) && !accepts(biome)),
            }
        };
        BiomeFilter(depths.into_iter().map(group).collect())
    }

    /// For each node, whether `take` holds for it or for an entry below it. A node comes
    /// after the nodes below it.
    fn flags(&self, take: impl Fn(Parameter, &str) -> bool) -> Vec<bool> {
        let mut flags = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            let flag = match node {
                Node::Leaf { space, value } => take(space[DEPTH], &self.biomes[*value]),
                Node::Sub { children, .. } => children.iter().any(|c| flags[*c]),
            };
            flags.push(flag);
        }
        flags
    }

    /// Whether a wanted entry can be the nearest to `target` at some depth, whatever the
    /// depth of `target` is. `false` is certain; `true` only means that no entry rules the
    /// wanted ones out.
    #[must_use]
    pub fn may_find(&self, filter: &BiomeFilter, target: TargetPoint) -> bool {
        let target = target.array();
        filter.0.iter().any(|group| {
            // A wanted entry is ruled out only by a rival that is nearer, depth aside.
            let rival = self.nearest_flat(&target, i64::MAX, &group.rivals);
            let bound = rival.map_or(i64::MAX, |r| r.saturating_add(1));
            self.nearest_flat(&target, bound, &group.wanted).is_some()
        })
    }

    /// The least squared distance, depth aside, of the entries flagged in `take`, if it is
    /// below `bound`.
    fn nearest_flat(&self, target: &[i64; 7], mut bound: i64, take: &[bool]) -> Option<i64> {
        let mut best = None;
        if take[self.root] {
            self.visit_flat(self.root, target, &mut bound, take, &mut best);
        }
        best
    }

    /// Children are visited nearest first: the first entry reached is then near the best,
    /// and its distance cuts most of the tree off. The order does not change the least
    /// distance.
    fn visit_flat(
        &self,
        node: usize,
        target: &[i64; 7],
        bound: &mut i64,
        take: &[bool],
        best: &mut Option<i64>,
    ) {
        let Node::Sub { children, .. } = &self.nodes[node] else {
            // The root of a source with one entry.
            if let Some(distance) = self.nodes[node].flat_distance_below(target, *bound) {
                (*bound, *best) = (distance, Some(distance));
            }
            return;
        };
        let near = |&child: &usize| {
            let distance = self.nodes[child].flat_distance_below(target, *bound)?;
            take[child].then_some((distance, child))
        };
        let mut order: Vec<(i64, usize)> = children.iter().filter_map(near).collect();
        order.sort_unstable();
        for (distance, child) in order {
            if distance >= *bound {
                break;
            }
            if matches!(self.nodes[child], Node::Leaf { .. }) {
                (*bound, *best) = (distance, Some(distance));
            } else {
                self.visit_flat(child, target, bound, take, best);
            }
        }
    }
}

impl Node {
    /// The depth interval and the entry index of a leaf.
    fn entry(&self) -> Option<(Parameter, usize)> {
        match self {
            Self::Leaf { space, value } => Some((space[DEPTH], *value)),
            Self::Sub { .. } => None,
        }
    }

    /// [`Self::distance_below`] without the depth.
    fn flat_distance_below(&self, target: &[i64; 7], bound: i64) -> Option<i64> {
        let mut total = 0;
        for (i, (p, t)) in self.space().iter().zip(target).enumerate() {
            if i != DEPTH {
                let d = p.distance(*t);
                total += d * d;
            }
            if total >= bound {
                return None;
            }
        }
        Some(total)
    }
}
