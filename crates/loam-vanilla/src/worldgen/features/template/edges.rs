//! `updateShapeAtEdge` and `updateFromNeighbourShapes`: what `placeInWorld` does to the
//! blocks of a template that does not know its shape.

use std::collections::BTreeSet;

use loam_world::behaviour::{BlockBehaviour, BlockView, Pos, Side};

use crate::blocks::VanillaBlocks;
use crate::worldgen::features::feature::Ctx;
use crate::worldgen::features::region::Region;

struct View<'a>(&'a Region);

impl BlockView for View<'_> {
    fn state(&self, [x, y, z]: Pos) -> Option<u32> {
        self.0.in_height(y).then(|| self.0.get(x, y, z))
    }
}

/// Gives the block at `pos` the shape that its neighbour on `side` gives it.
fn update_one(blocks: &VanillaBlocks, region: &mut Region, pos: Pos, side: Side) {
    let [x, y, z] = pos;
    let [nx, ny, nz] = side.from(pos);
    let state = region.get(x, y, z);
    let neighbour = region.get(nx, ny, nz);
    let next = blocks.update_shape(&View(region), pos, state, side, neighbour);
    if next != state {
        region.set(x, y, z, next);
    }
}

/// Both sides of a face of the placed shape: the block, then its neighbour.
fn face(blocks: &VanillaBlocks, region: &mut Region, pos: Pos, side: Side) {
    update_one(blocks, region, pos, side);
    update_one(blocks, region, side.from(pos), side.opposite());
}

/// The faces where the set of placed blocks ends, in `DiscreteVoxelShape.forAllFaces` order:
/// north and south, then down and up, then west and east.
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
    let blocks = match ctx.lib.blocks() {
        Ok(blocks) => blocks,
        Err(e) => return ctx.lib.note_unsupported(&e.to_string()),
    };
    let set: BTreeSet<Pos> = placed.iter().copied().collect();
    for (pos, side) in faces(&set) {
        face(blocks, ctx.region, pos, side);
    }
    for &pos in placed {
        for side in Side::SHAPE_ORDER {
            update_one(blocks, ctx.region, pos, side);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use loam_world::behaviour::Side;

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
