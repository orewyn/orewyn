//! Bounds of a function over one box of blocks, so that a caller can skip a box where the
//! function cannot matter. The answer may be wider than the values, never narrower: an
//! operator without a rule here is unbounded.

use std::collections::BTreeMap;

use super::bounds_ops::{binary, unary};
use super::graph::Graph;
use super::interval::Interval;
use super::node::{Id, Node};
use super::sampler::Sampler;
use super::volume_eval::Values;
use crate::worldgen::noise::Noise;
use crate::worldgen::volume::Volume;

/// The bounds of one [`Sampler`] over the boxes of one volume.
pub struct Bounds {
    sampler: Sampler,
    pub(super) volume: Volume,
    /// The corner samples of each `upscale` over the whole volume, computed when first asked.
    pub(super) corners: BTreeMap<Id, (Volume, Values)>,
    /// Bound noise by its amplitudes instead of sampling it.
    pub(super) unsampled: bool,
    /// The exact values of each node that does not depend on Y, over one layer of a grid.
    pub(super) layers: BTreeMap<(Id, i32), (Volume, Values)>,
}

impl Bounds {
    /// Bounds of `sampler` for boxes inside `volume`, which has one block between points.
    #[must_use]
    pub fn new(sampler: Sampler, volume: Volume) -> Self {
        Self {
            sampler,
            volume,
            corners: BTreeMap::new(),
            unsampled: false,
            layers: BTreeMap::new(),
        }
    }

    /// Bounds that cost far less than the function: only what does not depend on Y is
    /// sampled, and noise is bounded by its amplitudes. Wider than [`Self::new`]'s.
    #[must_use]
    pub fn without_noise_samples(sampler: Sampler, volume: Volume) -> Self {
        Self {
            unsampled: true,
            ..Self::new(sampler, volume)
        }
    }

    /// A number that no value in `cell` exceeds.
    pub fn upper(&mut self, cell: &Volume) -> f32 {
        let (graph, root) = (
            std::sync::Arc::clone(&self.sampler.graph),
            self.sampler.root,
        );
        let grid = self.volume;
        self.of(&graph, root, cell, &grid).hi
    }

    /// The bounds of node `id` over `cell`, where `grid` is the lattice it is sampled on.
    pub(super) fn of(&mut self, graph: &Graph, id: Id, cell: &Volume, grid: &Volume) -> Interval {
        if self.unsampled && graph.y_free(id) {
            return self.layer(graph, id, cell, grid);
        }
        let unsampled = self.unsampled;
        let mut of = |id: &Id| self.of(graph, *id, cell, grid);
        match graph.node(id) {
            Node::Constant(v) => Interval::point(*v),
            Node::Gradient(g) => g.bounds(cell),
            Node::Upscale(u) if unsampled => self.unsampled_upscale(graph, u, cell),
            Node::Upscale(u) => self.upscale(graph, id, u, cell),
            Node::Noise { noise, .. } => {
                let bound = noise.0.bound();
                Interval {
                    lo: -bound,
                    hi: bound,
                }
                .widened()
            }
            Node::ConstAdd(i, c) => of(i).add(Interval::point(*c)),
            Node::ConstSub(c, i) => Interval::point(*c).sub(of(i)),
            Node::ConstMul(i, c) => of(i).mul(Interval::point(*c)),
            Node::ConstMin(i, c) => of(i).min(Interval::point(*c)),
            Node::ConstMax(i, c) => of(i).max(Interval::point(*c)),
            Node::Unary(op, i) => unary(*op, of(i)),
            Node::Clamp(i, lo, hi) => of(i).max(Interval::point(*lo)).min(Interval::point(*hi)),
            Node::Binary(op, l, r) => binary(*op, of(l), of(r)),
            Node::Lerp(alpha, first, second) => {
                let a = of(alpha);
                if a.lo >= 0.0 && a.hi <= 0.0 {
                    of(first)
                } else if a.lo >= 1.0 && a.hi <= 1.0 {
                    of(second)
                } else if a.lo >= 0.0 && a.hi <= 1.0 {
                    of(first).union(of(second)).widened()
                } else {
                    Interval::ALL
                }
            }
            Node::RangeChoice {
                input,
                min,
                max,
                inside,
                outside,
            } => {
                let chooser = of(input);
                if chooser.lo >= *min && chooser.hi < *max {
                    of(inside)
                } else if chooser.hi < *min || chooser.lo >= *max {
                    of(outside)
                } else {
                    of(inside).union(of(outside))
                }
            }
            _ => Interval::ALL,
        }
    }
}
