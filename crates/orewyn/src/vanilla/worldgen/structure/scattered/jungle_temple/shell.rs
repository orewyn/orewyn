//! The pyramid above ground: its walls, floors, windows and stairs.

use super::super::super::coded::Painter;
use super::super::super::geom::Pos;
use super::Mossy;

/// Boxes of mossy cobblestone from the floor to the top, before the rooms are cut out.
const SHELL: [(Pos, Pos); 13] = [
    ([0, -4, 0], [11, 0, 14]),
    ([2, 1, 2], [9, 2, 2]),
    ([2, 1, 12], [9, 2, 12]),
    ([2, 1, 3], [2, 2, 11]),
    ([9, 1, 3], [9, 2, 11]),
    ([1, 3, 1], [10, 6, 1]),
    ([1, 3, 13], [10, 6, 13]),
    ([1, 3, 2], [1, 6, 12]),
    ([10, 3, 2], [10, 6, 12]),
    ([2, 3, 2], [9, 3, 12]),
    ([2, 6, 2], [9, 6, 12]),
    ([3, 7, 3], [8, 7, 11]),
    ([4, 8, 4], [7, 8, 10]),
];

const ROOMS: [(Pos, Pos); 9] = [
    ([3, 1, 3], [8, 2, 11]),
    ([4, 3, 6], [7, 3, 9]),
    ([2, 4, 2], [9, 5, 12]),
    ([4, 6, 5], [7, 6, 9]),
    ([5, 7, 6], [6, 7, 8]),
    ([5, 1, 2], [6, 2, 2]),
    ([5, 2, 12], [6, 2, 12]),
    ([5, 5, 1], [6, 5, 1]),
    ([5, 5, 13], [6, 5, 13]),
];

/// The pillars and lintel of the roof.
const CROWN: [(Pos, Pos); 9] = [
    ([2, 7, 2], [2, 9, 2]),
    ([9, 7, 2], [9, 9, 2]),
    ([2, 7, 12], [2, 9, 12]),
    ([9, 7, 12], [9, 9, 12]),
    ([4, 9, 4], [4, 9, 4]),
    ([7, 9, 4], [7, 9, 4]),
    ([4, 9, 10], [4, 9, 10]),
    ([7, 9, 10], [7, 9, 10]),
    ([5, 9, 7], [6, 9, 7]),
];

pub(super) fn build(p: &mut Painter<'_, '_>, stone: &mut Mossy) {
    for (from, to) in SHELL {
        p.select(from, to, stone);
    }
    for (from, to) in ROOMS {
        p.air(from, to);
    }
    p.sets("air", &[[1, 5, 5], [10, 5, 5], [1, 5, 9], [10, 5, 9]]);
    facade(p, stone);
    for (from, to) in CROWN {
        p.select(from, to, stone);
    }
    stairs(p, stone);
}

/// The window frames of the front, back and sides.
fn facade(p: &mut Painter<'_, '_>, stone: &mut Mossy) {
    for z in [0, 14] {
        for x in [2, 4, 7, 9] {
            p.select([x, 4, z], [x, 5, z], stone);
        }
    }
    p.select([5, 6, 0], [6, 6, 0], stone);
    for x in [0, 11] {
        for z in (2..=12).step_by(2) {
            p.select([x, 4, z], [x, 5, z], stone);
        }
        p.select([x, 6, 5], [x, 6, 5], stone);
        p.select([x, 6, 9], [x, 6, 9], stone);
    }
}

fn stairs(p: &mut Painter<'_, '_>, stone: &mut Mossy) {
    let north = "cobblestone_stairs[facing=north]";
    let south = "cobblestone_stairs[facing=south]";
    p.sets(north, &[[5, 9, 6], [6, 9, 6]]);
    p.sets(south, &[[5, 9, 8], [6, 9, 8]]);
    p.sets(north, &[[4, 0, 0], [5, 0, 0], [6, 0, 0], [7, 0, 0]]);
    p.sets(north, &[[4, 1, 8], [4, 2, 9], [4, 3, 10]]);
    p.sets(north, &[[7, 1, 8], [7, 2, 9], [7, 3, 10]]);
    for (from, to) in [
        ([4, 1, 9], [4, 1, 9]),
        ([7, 1, 9], [7, 1, 9]),
        ([4, 1, 10], [7, 2, 10]),
        ([5, 4, 5], [6, 4, 5]),
    ] {
        p.select(from, to, stone);
    }
    p.set([4, 4, 5], "cobblestone_stairs[facing=east]");
    p.set([7, 4, 5], "cobblestone_stairs[facing=west]");
    for i in 0..4 {
        p.sets(south, &[[5, -i, 6 + i], [6, -i, 6 + i]]);
        p.air([5, -i, 7 + i], [6, -i, 9 + i]);
    }
}
