//! The distance of the leaves around the logs, then the shape updates where the tree meets what is
//! around it.

mod shape;

use self::shape::Shape;
use super::placer::Placer;
use crate::vanilla::worldgen::features::pos::Pos;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::promote::update_at;

/// Sets the leaf distances of the tree in `p` and updates the shapes at its edge.
pub(super) fn update(p: &mut Placer) {
    let all: Vec<Pos> = [&p.roots, &p.trunks, &p.foliage, &p.decorations]
        .iter()
        .flat_map(|s| s.insertion_order().iter().copied())
        .collect();
    let mut lo = all[0];
    let mut hi = all[0];
    for q in &all {
        for i in 0..3 {
            lo[i] = lo[i].min(q[i]);
            hi[i] = hi[i].max(q[i]);
        }
    }
    let mut shape = Shape::new(lo, hi);
    for set in [&p.trunks, &p.decorations, &p.roots] {
        for q in set.insertion_order() {
            shape.fill(*q);
        }
    }
    spread(p, &mut shape);
    for q in p.foliage.insertion_order() {
        shape.fill(*q);
    }
    update_edges(p, &shape);
}

/// Lowers the distance of the leaves that the logs reach, nearest first, and fills them into
/// `shape`.
fn spread(p: &mut Placer, shape: &mut Shape) {
    let mut check = p.trunks.java_order();
    let mut next: Vec<Pos> = Vec::new();
    let mut distance = 0;
    while !check.is_empty() || !next.is_empty() {
        if check.is_empty() {
            check.append(&mut next);
            distance += 1;
        }
        let Some(at) = check.pop() else { break };
        let nd = distance + 1;
        for dir in Dir::ALL {
            let n = dir.from(at);
            if shape.holds(n) == Some(false) && shorten(p, n, nd) {
                shape.fill(n);
                if nd + 1 < 7 {
                    next.push(n);
                }
            }
        }
    }
}

/// Sets the leaf distance of the block at `n` to `nd`, if it has one that is not lower.
fn shorten(p: &mut Placer, n: Pos, nd: i32) -> bool {
    let state = p.get(n);
    let existing = p
        .region
        .shared
        .registry
        .get(state, "distance")
        .and_then(|d| d.parse::<i32>().ok());
    if existing.is_none_or(|e| e < nd) {
        return false;
    }
    let new = p.with(state, "distance", &nd.to_string());
    p.region.set(n[0], n[1], n[2], new);
    true
}

/// For each face of the tree, the block inside and then the block outside take the shape the other
/// gives them.
fn update_edges(p: &mut Placer, shape: &Shape) {
    shape.for_all_faces(|at, towards| {
        update_at(p.region, at, towards);
        update_at(p.region, towards.from(at), towards.opposite());
    });
}
