//! The volume of the cells: how large they are, and reading and filling one.

use super::graph::Graph;
use super::node::{Id, Node};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::volume::Volume;

/// The cell of the first `upscale` under `root`, else the overworld's.
pub(super) fn cell_size(graph: &Graph, root: Id) -> [usize; 3] {
    let mut seen = vec![false; graph.len()];
    let mut next = vec![root];
    while let Some(id) = next.pop() {
        if std::mem::replace(&mut seen[id], true) {
            continue;
        }
        match graph.node(id) {
            Node::Upscale(u) => return u.axes.map(|a| java::index(a.cell_size.clamp(1, 16))),
            Node::ConstAdd(i, _)
            | Node::ConstMul(i, _)
            | Node::ConstMin(i, _)
            | Node::ConstMax(i, _)
            | Node::Unary(_, i)
            | Node::Clamp(i, ..) => next.push(*i),
            Node::Binary(_, l, r) => next.extend([*r, *l]),
            Node::RangeChoice {
                input,
                inside,
                outside,
                ..
            } => next.extend([*outside, *inside, *input]),
            _ => {}
        }
    }
    [4, 8, 4]
}

pub(super) fn each_point(volume: &Volume, out: &mut [f32], f: impl Fn(i32, i32, i32) -> f32) {
    let mut i = 0;
    for x in 0..volume.size_x {
        for z in 0..volume.size_z {
            for y in 0..volume.size_y {
                out[i] = f(volume.block_x(x), volume.block_y(y), volume.block_z(z));
                i += 1;
            }
        }
    }
}

/// The part of the values of `volume` that `cell` covers.
pub(super) fn slice(values: &[f32], volume: &Volume, cell: &Volume, out: &mut [f32]) {
    let index = |min: i32, lo: i32, step: i32| java::index((lo - min) / step);
    let (x0, y0, z0) = (
        index(volume.min_x, cell.min_x, volume.step_x),
        index(volume.min_y, cell.min_y, volume.step_y),
        index(volume.min_z, cell.min_z, volume.step_z),
    );
    let mut columns = out.chunks_exact_mut(cell.size_y);
    for x in x0..x0 + cell.size_x {
        for z in z0..z0 + cell.size_z {
            let from = volume.index(x, y0, z);
            if let Some(column) = columns.next() {
                column.copy_from_slice(&values[from..from + cell.size_y]);
            }
        }
    }
}
