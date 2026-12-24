//! Bounds of a function over one box of blocks, so that a caller can skip a box where the
//! function cannot matter. The answer may be wider than the values, never narrower: an
//! operator without a rule here is unbounded.

use std::collections::BTreeMap;

use super::bounds_ops::combine;
use super::graph::Graph;
use super::interval::Interval;
use super::node::{Id, Node};
use super::sampler::Sampler;
use super::volume_eval::Values;
use crate::vanilla::worldgen::volume::Volume;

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
        match graph.node(id) {
            Node::Upscale(u) if self.unsampled => self.unsampled_upscale(graph, u, cell),
            Node::Upscale(u) => self.upscale(graph, id, u, cell),
            node => combine(node, cell, |id| self.of(graph, id, cell, grid)),
        }
    }
}
