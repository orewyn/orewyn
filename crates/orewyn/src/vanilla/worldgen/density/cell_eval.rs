//! The values and bounds of a function over one cell. The pointwise operators and the
//! interpolations run on the cell alone, and only in the branches that the cell's bounds
//! leave open. Everything else (noise, mostly) is sampled once over the whole volume, as
//! the volume path does, and read from there.

use super::bounds_boxes::around;
use super::bounds_ops::combine;
use super::cell_volume::{each_point, slice};
use super::graph::Graph;
use super::interval::Interval;
use super::java_float::clamp;
use super::node::{Binary, Id, Node};
use super::ops;
use super::volume_eval::{Values, VolumeEval};
use crate::vanilla::worldgen::volume::Volume;

pub(super) struct CellEval<'g> {
    graph: &'g Graph,
    volume: Volume,
    cell: Volume,
    /// The number of the cell, which `filled` refers to.
    number: usize,
    whole: VolumeEval<'g>,
    /// The samples that each `upscale` interpolates, over the whole volume.
    corners: Vec<Option<(Volume, Values)>>,
    bounds: Vec<Option<Interval>>,
    values: Vec<Vec<f32>>,
    filled: Vec<usize>,
}

impl<'g> CellEval<'g> {
    pub(super) fn new(graph: &'g Graph, volume: Volume) -> Self {
        Self {
            graph,
            volume,
            cell: volume,
            number: 0,
            whole: VolumeEval::new(graph),
            corners: vec![None; graph.len()],
            bounds: vec![None; graph.len()],
            values: vec![Vec::new(); graph.len()],
            filled: vec![0; graph.len()],
        }
    }

    /// Goes to the next cell.
    pub(super) fn start(&mut self, cell: Volume) {
        self.cell = cell;
        self.number += 1;
        self.bounds.fill(None);
    }

    fn corners(&mut self, id: Id) -> &(Volume, Values) {
        let (graph, volume, whole) = (self.graph, self.volume, &mut self.whole);
        self.corners[id].get_or_insert_with(|| match graph.node(id) {
            Node::Upscale(u) => {
                let grid = u.corner_grid(&volume);
                (grid, whole.get(u.input, &grid))
            }
            _ => (volume, whole.get(id, &volume)),
        })
    }

    /// No value of `id` in the cell is outside these.
    pub(super) fn bounds(&mut self, id: Id) -> Interval {
        if let Some(found) = self.bounds[id] {
            return found;
        }
        let (graph, cell) = (self.graph, self.cell);
        let found = match graph.node(id) {
            // The corner grid is found from a volume of single blocks.
            Node::Upscale(_) if cell.step_x * cell.step_y * cell.step_z == 1 => {
                let (grid, values) = self.corners(id);
                around(grid, values, &cell)
            }
            Node::Upscale(_) => Interval::ALL,
            node => combine(node, &cell, |child| self.bounds(child)),
        };
        self.bounds[id] = Some(found);
        found
    }

    /// The values of `id` over the cell, in the cell volume's index order.
    pub(super) fn values(&mut self, id: Id) -> &[f32] {
        self.fill(id);
        &self.values[id]
    }

    fn fill(&mut self, id: Id) {
        if self.filled[id] == self.number {
            return;
        }
        let mut out = std::mem::take(&mut self.values[id]);
        out.clear();
        out.resize(self.cell.size(), 0.0);
        self.compute(id, &mut out);
        self.values[id] = out;
        self.filled[id] = self.number;
    }

    fn map(&mut self, id: Id, out: &mut [f32], f: impl Fn(f32) -> f32) {
        self.fill(id);
        for (o, v) in out.iter_mut().zip(&self.values[id]) {
            *o = f(*v);
        }
    }

    fn compute(&mut self, id: Id, out: &mut [f32]) {
        let graph = self.graph;
        match graph.node(id) {
            Node::Constant(v) => out.fill(*v),
            Node::ConstMul(i, c) => self.map(*i, out, |v| v * c),
            Node::ConstAdd(i, c) => self.map(*i, out, |v| v + c),
            Node::ConstSub(c, i) => self.map(*i, out, |v| c - v),
            Node::ConstDiv(c, i) => self.map(*i, out, |v| c / v),
            Node::ConstMin(i, c) => self.map(*i, out, |v| if *c < v { *c } else { v }),
            Node::ConstMax(i, c) => self.map(*i, out, |v| if *c > v { *c } else { v }),
            Node::Unary(op, i) => self.map(*i, out, |v| ops::unary(*op, v)),
            Node::Clamp(i, lo, hi) => self.map(*i, out, |v| clamp(v, *lo, *hi)),
            Node::Binary(op, l, r) => self.binary(*op, *l, *r, out),
            Node::Lerp(alpha, first, second) => {
                for child in [*alpha, *first, *second] {
                    self.fill(child);
                }
                let [a, f, s] = [alpha, first, second].map(|c| &self.values[*c]);
                for (i, o) in out.iter_mut().enumerate() {
                    *o = ops::lerp_value(a[i], f[i], s[i]);
                }
            }
            Node::RangeChoice {
                input,
                min,
                max,
                inside,
                outside,
            } => {
                let bounds = self.bounds(*input);
                if bounds.lo >= *min && bounds.hi < *max {
                    self.map(*inside, out, |v| v);
                } else if bounds.hi < *min || bounds.lo >= *max {
                    self.map(*outside, out, |v| v);
                } else {
                    let pick = |v: f32| usize::from(!(v >= *min && v < *max));
                    self.choose(*input, pick, &[*inside, *outside], out);
                }
            }
            Node::IntervalSelect(s) => {
                self.choose(s.input, |v| s.select(v), &s.samplers, out);
            }
            Node::Gradient(g) => each_point(&self.cell, out, |x, y, z| g.sample(x, y, z)),
            Node::Upscale(u) => self.upscale(id, u, out),
            _ => {
                let (cell, volume) = (self.cell, self.volume);
                let (grid, values) = self.corners(id);
                debug_assert_eq!(*grid, volume);
                slice(values, &volume, &cell, out);
            }
        }
    }

    fn upscale(&mut self, id: Id, u: &super::upscale::Upscale, out: &mut [f32]) {
        let cell = self.cell;
        if u.fills_a_cell(&cell) {
            let (grid, values) = self.corners(id);
            u.interpolate_cell(grid, values, &cell, out);
        } else {
            let whole = &mut self.whole;
            let values = u.sample_volume(&cell, &mut |corners| whole.get(u.input, corners));
            out.copy_from_slice(&values);
        }
    }

    fn binary(&mut self, op: Binary, left: Id, right: Id, out: &mut [f32]) {
        if matches!(op, Binary::Min | Binary::Max) {
            let (l, r) = (self.bounds(left), self.bounds(right));
            // Strictly apart, so that not even the sign of a zero depends on the other.
            let (left_wins, right_wins) = match op {
                Binary::Min => (l.hi < r.lo, r.hi < l.lo),
                _ => (l.lo > r.hi, r.lo > l.hi),
            };
            if left_wins || right_wins {
                self.map(if left_wins { left } else { right }, out, |v| v);
                return;
            }
        }
        self.fill(left);
        self.fill(right);
        let (l, r) = (&self.values[left], &self.values[right]);
        for (i, o) in out.iter_mut().enumerate() {
            *o = ops::binary_value(op, l[i], r[i]);
        }
    }

    /// Takes each point from the branch that `pick` names; a branch is computed only if
    /// some point picks it.
    fn choose(&mut self, input: Id, pick: impl Fn(f32) -> usize, branches: &[Id], out: &mut [f32]) {
        self.fill(input);
        for (b, branch) in branches.iter().enumerate() {
            if self.values[input].iter().any(|v| pick(*v) == b) {
                self.fill(*branch);
                let (chooser, values) = (&self.values[input], &self.values[*branch]);
                for (i, o) in out.iter_mut().enumerate() {
                    if pick(chooser[i]) == b {
                        *o = values[i];
                    }
                }
            }
        }
    }
}
