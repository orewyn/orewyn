//! The point path: one position at a time, lazy as vanilla's (a branch that is not taken is
//! not computed). Each node keeps its value at the last position, and a node that does not
//! depend on Y keeps it for the whole column.

use crate::vanilla::worldgen::math::java;
use std::ptr;

use super::blend;
use super::graph::Graph;
use super::java_float::{clamp, lerp, max, min};
use super::node::{Binary, Blend, Id, Node};
use super::ops::unary;
use super::volume_eval::VolumeEval;
use crate::vanilla::worldgen::noise::Noise;

/// The evaluator of one call. It caches values, so it serves one graph only.
pub(super) struct PointEval<'g> {
    graph: &'g Graph,
    last: Vec<Option<([i32; 3], f32)>>,
}

impl<'g> PointEval<'g> {
    pub(super) fn new(graph: &'g Graph) -> Self {
        Self {
            graph,
            last: vec![None; graph.len()],
        }
    }

    pub(super) fn is_of(&self, graph: &Graph) -> bool {
        ptr::eq(self.graph, graph)
    }

    pub(super) fn value(&mut self, id: Id, x: i32, y: i32, z: i32) -> f32 {
        let key = [x, if self.graph.y_free(id) { 0 } else { y }, z];
        if let Some((at, v)) = self.last[id]
            && at == key
        {
            return v;
        }
        let v = self.compute(id, x, y, z);
        self.last[id] = Some((key, v));
        v
    }

    fn compute(&mut self, id: Id, x: i32, y: i32, z: i32) -> f32 {
        let graph = self.graph;
        let mut at = |i: Id| self.value(i, x, y, z);
        match graph.node(id) {
            Node::Constant(v) => *v,
            Node::Noise {
                noise,
                xz_scale,
                y_scale,
                shifts,
            } => {
                let [sx, sy, sz] = shifts.map(|s| s.map_or(0.0, |s| f64::from(at(s))));
                let px = f64::from(x) * xz_scale + sx;
                let py = f64::from(y) * y_scale + sy;
                let pz = f64::from(z) * xz_scale + sz;
                noise.0.get3(px, py, pz)
            }
            Node::ShiftB(n) => n.0.get3(f64::from(z) * 0.25, f64::from(x) * 0.25, 0.0) * 4.0,
            Node::ConstMul(i, c) => at(*i) * c,
            Node::ConstAdd(i, c) => at(*i) + c,
            Node::ConstSub(c, i) => c - at(*i),
            Node::ConstDiv(c, i) => c / at(*i),
            Node::ConstMin(i, c) => min(at(*i), *c),
            Node::ConstMax(i, c) => max(at(*i), *c),
            Node::Binary(op, l, r) => {
                let left = at(*l);
                match op {
                    Binary::Add => left + at(*r),
                    Binary::Sub => left - at(*r),
                    Binary::Mul | Binary::Div if left == 0.0 => 0.0,
                    Binary::Mul => left * at(*r),
                    Binary::Div => left / at(*r),
                    Binary::Min => min(left, at(*r)),
                    Binary::Max => max(left, at(*r)),
                }
            }
            Node::Unary(op, i) => unary(*op, at(*i)),
            Node::Clamp(i, lo, hi) => clamp(at(*i), *lo, *hi),
            Node::RangeChoice {
                input,
                min,
                max,
                inside,
                outside,
            } => {
                let v = at(*input);
                at(if v >= *min && v < *max {
                    *inside
                } else {
                    *outside
                })
            }
            Node::Lerp(alpha, first, second) => self.lerp([*alpha, *first, *second], x, y, z),
            Node::Gradient(g) => g.sample(x, y, z),
            Node::EndIslands(e) => e.sample_value(x, z),
            Node::Blend(Blend::Alpha) => blend::alpha(x, z),
            Node::Blend(Blend::Offset) => blend::offset(x, z),
            Node::Blend(Blend::Density(i)) => blend::density(x, y, z, at(*i)),
            Node::DistanceToPoint([px, py, pz], metric) => {
                metric.compute(java::i2f(px - x), java::i2f(py - y), java::i2f(pz - z))
            }
            Node::Spline(s) => s.sample(&mut |i| at(s.coordinates()[i])),
            Node::IntervalSelect(s) => {
                let v = at(s.input);
                at(s.samplers[s.select(v)])
            }
            Node::FindTop(f) => {
                let upper = at(f.upper_bound);
                java::i2f(f.find_surface_from(upper, |probe| self.value(f.density, x, probe, z)))
            }
            Node::SliceY(i, y) => self.value(*i, x, *y, z),
            Node::Upscale(u) => match u.cell_of(x, y, z) {
                None => at(u.input),
                Some(cell) => u.interpolate(&VolumeEval::new(graph).get(u.input, &cell), x, y, z),
            },
        }
    }

    /// `lerp`, which computes only the ends that the alpha needs.
    fn lerp(&mut self, [alpha, first, second]: [Id; 3], x: i32, y: i32, z: i32) -> f32 {
        let mut at = |i: Id| self.value(i, x, y, z);
        let a = at(alpha);
        if a == 0.0 {
            at(first)
        } else if a == 1.0 {
            at(second)
        } else {
            lerp(a, at(first), at(second))
        }
    }
}
