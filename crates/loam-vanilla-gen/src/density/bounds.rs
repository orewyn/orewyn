//! Bounds of a function over one box of blocks, so that a caller can skip a box where the
//! function cannot matter. The answer may be wider than the values, never narrower: an
//! operator without a rule here is unbounded.

use std::collections::BTreeMap;

use super::graph::Graph;
use super::interval::Interval;
use super::node::{Binary, Id, Node, Unary};
use super::sampler::Sampler;
use super::upscale::Upscale;
use super::volume_eval::{Values, VolumeEval};
use crate::volume::Volume;

/// The bounds of one [`Sampler`] over the boxes of one volume.
pub struct Bounds {
    sampler: Sampler,
    volume: Volume,
    /// The corner samples of each `upscale` over the whole volume, computed when first asked.
    corners: BTreeMap<Id, (Volume, Values)>,
}

impl Bounds {
    /// Bounds of `sampler` for boxes inside `volume`, which has one block between points.
    #[must_use]
    pub fn new(sampler: Sampler, volume: Volume) -> Self {
        Self {
            sampler,
            volume,
            corners: BTreeMap::new(),
        }
    }

    /// A number that no value in `cell` exceeds.
    pub fn upper(&mut self, cell: &Volume) -> f32 {
        let (graph, root) = (
            std::sync::Arc::clone(&self.sampler.graph),
            self.sampler.root,
        );
        self.of(&graph, root, cell).hi
    }

    fn of(&mut self, graph: &Graph, id: Id, cell: &Volume) -> Interval {
        match graph.node(id) {
            Node::Constant(v) => Interval::point(*v),
            Node::Gradient(g) => g.bounds(cell),
            Node::Upscale(u) => self.upscale(graph, id, u, cell),
            Node::ConstAdd(i, c) => self.of(graph, *i, cell).add(Interval::point(*c)),
            Node::ConstSub(c, i) => Interval::point(*c).sub(self.of(graph, *i, cell)),
            Node::ConstMul(i, c) => self.of(graph, *i, cell).mul(Interval::point(*c)),
            Node::ConstMin(i, c) => self.of(graph, *i, cell).min(Interval::point(*c)),
            Node::ConstMax(i, c) => self.of(graph, *i, cell).max(Interval::point(*c)),
            Node::Unary(Unary::Abs, i) => self.of(graph, *i, cell).abs(),
            Node::Unary(Unary::Negate, i) => Interval::point(0.0).sub(self.of(graph, *i, cell)),
            Node::Clamp(i, lo, hi) => self
                .of(graph, *i, cell)
                .max(Interval::point(*lo))
                .min(Interval::point(*hi)),
            Node::Binary(op, l, r) => {
                let (l, r) = (self.of(graph, *l, cell), self.of(graph, *r, cell));
                match op {
                    Binary::Add => l.add(r),
                    Binary::Sub => l.sub(r),
                    Binary::Mul => l.mul(r),
                    Binary::Min => l.min(r),
                    Binary::Max => l.max(r),
                    Binary::Div => Interval::ALL,
                }
            }
            Node::RangeChoice {
                input,
                min,
                max,
                inside,
                outside,
            } => {
                let chooser = self.of(graph, *input, cell);
                if chooser.lo >= *min && chooser.hi < *max {
                    self.of(graph, *inside, cell)
                } else if chooser.hi < *min || chooser.lo >= *max {
                    self.of(graph, *outside, cell)
                } else {
                    let inside = self.of(graph, *inside, cell);
                    inside.union(self.of(graph, *outside, cell))
                }
            }
            _ => Interval::ALL,
        }
    }

    /// An interpolation stays between the samples around it.
    fn upscale(&mut self, graph: &Graph, id: Id, u: &Upscale, cell: &Volume) -> Interval {
        let volume = self.volume;
        let (grid, values) = self.corners.entry(id).or_insert_with(|| {
            let grid = u.corner_grid(&volume);
            let values = VolumeEval::new(graph).get(u.input, &grid);
            (grid, values)
        });
        let span = |min: i32, step: i32, lo: i32, size: usize, count: usize| {
            let first = (lo - min).div_euclid(step).max(0) as usize;
            let last = (lo + size as i32 - 1 - min).div_euclid(step).max(0) as usize + 1;
            first.min(count - 1)..=last.min(count - 1)
        };
        let xs = span(
            grid.min_x,
            grid.step_x,
            cell.min_x,
            cell.size_x,
            grid.size_x,
        );
        let ys = span(
            grid.min_y,
            grid.step_y,
            cell.min_y,
            cell.size_y,
            grid.size_y,
        );
        let zs = span(
            grid.min_z,
            grid.step_z,
            cell.min_z,
            cell.size_z,
            grid.size_z,
        );
        let mut out = Interval::EMPTY;
        for x in xs {
            for z in zs.clone() {
                for y in ys.clone() {
                    out = out.union(Interval::point(values[grid.index(x, y, z)]));
                }
            }
        }
        out.widened()
    }
}
