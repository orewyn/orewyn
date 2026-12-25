//! `TreeFeature.updateLeaves` and `StructureTemplate.updateShapeAtEdge`: the distance of the
//! leaves around the logs, then the shape updates where the tree meets what is around it.

mod shape;

use self::shape::Shape;
use super::placer::Placer;
use crate::vanilla::worldgen::features::pos::Pos;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::promote::update_shape;

/// Sets the leaf distances of the tree in `p` and updates the shapes at its edge.
// complexity: 23, from before the limit (#1446)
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
            if shape.holds(n) != Some(false) {
                continue;
            }
            let state = p.get(n);
            let existing = p
                .region
                .shared
                .registry
                .get(state, "distance")
                .and_then(|d| d.parse::<i32>().ok());
            if existing.is_some_and(|e| e >= nd) {
                let new = p.with(state, "distance", &nd.to_string());
                p.region.set(n[0], n[1], n[2], new);
                shape.fill(n);
                if nd + 1 < 7 {
                    next.push(n);
                }
            }
        }
    }
    for q in p.foliage.insertion_order() {
        shape.fill(*q);
    }
    update_edges(p, &shape);
}

/// `updateShapeAtEdge`: for each face of the tree, the block inside and then the block outside
/// take the shape the other gives them.
fn update_edges(p: &mut Placer, shape: &Shape) {
    shape.for_all_faces(|at, towards| {
        update_at(p, at, towards);
        update_at(p, towards.from(at), towards.opposite());
    });
}

fn update_at(p: &mut Placer, at: Pos, towards: Dir) {
    let state = p.get(at);
    let new = update_shape(p.region, state, at, towards);
    if new != state {
        p.region.set(at[0], at[1], at[2], new);
    }
}
