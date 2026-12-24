//! The flat array of nodes that all functions of one [`compile_all`] share.
//!
//! Equal nodes are stored once, so a function that several others name (`continents`,
//! `offset`, a shift noise) is one node, and the evaluators compute it once for a position
//! or a volume. A node that does not depend on Y is marked, and the evaluators compute it
//! once for a column: vanilla's 2D caches.
//!
//! [`compile_all`]: super::compile_all

use std::collections::BTreeMap;

use super::node::{Blend, Id, Node};

#[derive(Default)]
pub(super) struct Graph {
    nodes: Vec<Node>,
    y_free: Vec<bool>,
    ids: BTreeMap<String, Id>,
}

impl Graph {
    /// The id of `node`, which is added unless an equal node is there.
    pub(super) fn add(&mut self, node: Node) -> Id {
        let key = format!("{node:?}");
        if let Some(id) = self.ids.get(&key) {
            return *id;
        }
        let id = self.nodes.len();
        self.y_free.push(self.is_y_free(&node));
        self.nodes.push(node);
        self.ids.insert(key, id);
        id
    }

    pub(super) fn node(&self, id: Id) -> &Node {
        &self.nodes[id]
    }

    pub(super) fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the value of the node is the same at every Y.
    pub(super) fn y_free(&self, id: Id) -> bool {
        self.y_free[id]
    }

    fn is_y_free(&self, node: &Node) -> bool {
        let free = |id: &Id| self.y_free[*id];
        match node {
            Node::Constant(_) | Node::ShiftB(_) | Node::SliceY(..) | Node::EndIslands(_) => true,
            Node::Blend(blend) => !matches!(blend, Blend::Density(_)),
            Node::Noise {
                y_scale, shifts, ..
            } => *y_scale == 0.0 && shifts[1].is_none() && shifts.iter().flatten().all(free),
            Node::ConstMul(i, _)
            | Node::ConstAdd(i, _)
            | Node::ConstSub(_, i)
            | Node::ConstDiv(_, i)
            | Node::ConstMin(i, _)
            | Node::ConstMax(i, _)
            | Node::Unary(_, i)
            | Node::Clamp(i, ..) => free(i),
            Node::Binary(_, l, r) => free(l) && free(r),
            Node::Lerp(a, f, s) => free(a) && free(f) && free(s),
            Node::RangeChoice {
                input,
                inside,
                outside,
                ..
            } => free(input) && free(inside) && free(outside),
            Node::Gradient(g) => !g.varies_along_y(),
            Node::Spline(s) => s.coordinates().iter().all(free),
            Node::IntervalSelect(s) => free(&s.input) && s.samplers.iter().all(free),
            // `upscale` rounds by the shape of its volume, and `find_top_surface` probes Y.
            Node::Upscale(_) | Node::FindTop(_) | Node::DistanceToPoint(..) => false,
        }
    }
}
