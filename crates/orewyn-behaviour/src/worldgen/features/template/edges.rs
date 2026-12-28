//! What placing does to the blocks of a template that does not know its shape.

use std::collections::BTreeSet;

use orewyn_shared::world::behaviour::{Pos, Side};

use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::promote::update_at;
use crate::vanilla::worldgen::features::region::Region;

/// Both sides of a face of the placed shape: the block, then its neighbour.
fn face(region: &mut Region, pos: Pos, side: Side) {
    update_at(region, pos, dir(side));
    update_at(region, side.from(pos), dir(side.opposite()));
}

const fn dir(side: Side) -> Dir {
    match side {
        Side::Down => Dir::Down,
        Side::Up => Dir::Up,
        Side::North => Dir::North,
        Side::South => Dir::South,
        Side::West => Dir::West,
        Side::East => Dir::East,
    }
}

/// The faces where the set of placed blocks ends, in vanilla's order: north and south, then down
/// and up, then west and east.
fn faces(placed: &BTreeSet<Pos>) -> Vec<(Pos, Side)> {
    // For each axis: the axes of the two outer loops and of the run, and its two sides.
    const AXES: [([usize; 3], Side, Side); 3] = [
        ([0, 1, 2], Side::North, Side::South),
        ([2, 0, 1], Side::Down, Side::Up),
        ([1, 2, 0], Side::West, Side::East),
    ];
    let mut out = Vec::new();
    for ([a, b, run], low, high) in AXES {
        let mut ordered: Vec<Pos> = placed.iter().copied().collect();
        ordered.sort_by_key(|p| (p[a], p[b], p[run]));
        for p in ordered {
            let beside = |step: i32| {
                let mut n = p;
                n[run] += step;
                placed.contains(&n)
            };
            if !beside(-1) {
                out.push((p, low));
            }
            if !beside(1) {
                out.push((p, high));
            }
        }
    }
    out
}

/// Updates the edge of the placed blocks, then each placed block from all its neighbours.
pub(super) fn update(ctx: &mut Ctx, placed: &[Pos]) {
    let set: BTreeSet<Pos> = placed.iter().copied().collect();
    for (pos, side) in faces(&set) {
        face(ctx.region, pos, side);
    }
    for &pos in placed {
        for side in Side::SHAPE_ORDER {
            update_at(ctx.region, pos, dir(side));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use orewyn_shared::world::behaviour::Side;

    use super::faces;

    #[test]
    fn a_run_of_two_blocks_has_ten_faces_in_vanillas_order() {
        let placed = BTreeSet::from([[0, 0, 0], [0, 0, 1]]);
        let found = faces(&placed);
        assert_eq!(found.len(), 10);
        assert_eq!(found[0], ([0, 0, 0], Side::North));
        assert_eq!(found[1], ([0, 0, 1], Side::South));
        assert_eq!(found[2], ([0, 0, 0], Side::Down));
    }
}
