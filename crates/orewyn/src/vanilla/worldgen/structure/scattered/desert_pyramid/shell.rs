//! The pyramid, its two towers and the halls inside.

use super::super::super::coded::Painter;
use super::super::super::geom::Pos;

const WIDTH: i32 = 21;
const AIR: &str = "air";
const SANDSTONE: &str = "sandstone";
const CUT: &str = "cut_sandstone";

/// A box, its surface and its inside.
type Hollow = (Pos, Pos, &'static str, &'static str);

pub(super) fn pyramid(p: &mut Painter<'_, '_>) {
    p.fill([0, -4, 0], [20, 0, 20], SANDSTONE);
    for i in 1..=9 {
        p.fill([i, i, i], [WIDTH - 1 - i, i, WIDTH - 1 - i], SANDSTONE);
        p.fill([i + 1, i, i + 1], [WIDTH - 2 - i, i, WIDTH - 2 - i], AIR);
    }
    for x in 0..WIDTH {
        for z in 0..WIDTH {
            p.column([x, -5, z], SANDSTONE);
        }
    }
}

pub(super) fn towers(p: &mut Painter<'_, '_>) {
    for x in [0, WIDTH - 5] {
        p.hollow([x, 0, 0], [x + 4, 9, 4], SANDSTONE, AIR);
        p.fill([x + 1, 10, 1], [x + 3, 10, 3], SANDSTONE);
        p.set([x + 2, 10, 0], "sandstone_stairs[facing=north]");
        p.set([x + 2, 10, 4], "sandstone_stairs[facing=south]");
        p.set([x, 10, 2], "sandstone_stairs[facing=east]");
        p.set([x + 4, 10, 2], "sandstone_stairs[facing=west]");
    }
}

pub(super) fn halls(p: &mut Painter<'_, '_>) {
    p.hollow([8, 0, 0], [12, 4, 4], SANDSTONE, AIR);
    p.fill([9, 1, 0], [11, 3, 4], AIR);
    p.sets(
        CUT,
        &[
            [9, 1, 1],
            [9, 2, 1],
            [9, 3, 1],
            [10, 3, 1],
            [11, 3, 1],
            [11, 2, 1],
            [11, 1, 1],
        ],
    );
    let halls: [Hollow; 14] = [
        ([4, 1, 1], [8, 3, 3], SANDSTONE, AIR),
        ([4, 1, 2], [8, 2, 2], AIR, AIR),
        ([12, 1, 1], [16, 3, 3], SANDSTONE, AIR),
        ([12, 1, 2], [16, 2, 2], AIR, AIR),
        ([5, 4, 5], [15, 4, 15], SANDSTONE, SANDSTONE),
        ([9, 4, 9], [11, 4, 11], AIR, AIR),
        ([8, 1, 8], [8, 3, 8], CUT, CUT),
        ([12, 1, 8], [12, 3, 8], CUT, CUT),
        ([8, 1, 12], [8, 3, 12], CUT, CUT),
        ([12, 1, 12], [12, 3, 12], CUT, CUT),
        ([1, 1, 5], [4, 4, 11], SANDSTONE, SANDSTONE),
        ([16, 1, 5], [19, 4, 11], SANDSTONE, SANDSTONE),
        ([6, 7, 9], [6, 7, 11], SANDSTONE, SANDSTONE),
        ([14, 7, 9], [14, 7, 11], SANDSTONE, SANDSTONE),
    ];
    for (from, to, edge, inside) in halls {
        p.hollow(from, to, edge, inside);
    }
    p.fill([5, 5, 9], [5, 7, 11], CUT);
    p.fill([15, 5, 9], [15, 7, 11], CUT);
    p.sets(
        AIR,
        &[
            [5, 5, 10],
            [5, 6, 10],
            [6, 6, 10],
            [15, 5, 10],
            [15, 6, 10],
            [14, 6, 10],
        ],
    );
}

/// The stairs up to the towers and the two corridors with their pillars.
pub(super) fn corridors(p: &mut Painter<'_, '_>) {
    let north = "sandstone_stairs[facing=north]";
    p.fill([2, 4, 4], [2, 6, 4], AIR);
    p.fill([18, 4, 4], [18, 6, 4], AIR);
    p.sets(north, &[[2, 4, 5], [2, 3, 4], [18, 4, 5], [18, 3, 4]]);
    p.fill([1, 1, 3], [2, 2, 3], SANDSTONE);
    p.fill([18, 1, 3], [19, 2, 3], SANDSTONE);
    p.sets(SANDSTONE, &[[1, 1, 2], [19, 1, 2]]);
    p.sets("sandstone_slab", &[[1, 2, 2], [19, 2, 2]]);
    p.set([2, 1, 2], "sandstone_stairs[facing=west]");
    p.set([18, 1, 2], "sandstone_stairs[facing=east]");
    p.fill([4, 3, 5], [4, 3, 17], SANDSTONE);
    p.fill([16, 3, 5], [16, 3, 17], SANDSTONE);
    p.fill([3, 1, 5], [4, 2, 16], AIR);
    p.fill([15, 1, 5], [16, 2, 16], AIR);
    for z in (5..=17).step_by(2) {
        p.set([4, 1, z], CUT);
        p.set([4, 2, z], "chiseled_sandstone");
        p.set([16, 1, z], CUT);
        p.set([16, 2, z], "chiseled_sandstone");
    }
}
