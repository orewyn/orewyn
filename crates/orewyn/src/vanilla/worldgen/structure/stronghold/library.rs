//! `postProcess` of the library, one or two floors of shelves.

use super::piece::Piece;
use crate::vanilla::worldgen::structure::coded::{BoxSpec, Brush};

const CHEST: &str = "minecraft:chests/stronghold_library";

impl Piece {
    pub(super) fn library(&self, brush: &mut Brush<'_, '_, '_>, tall: bool) {
        let height = if tall { 11 } else { 6 };
        self.shell(brush, [13, height - 1, 14], true);
        self.door.place(brush, [4, 1, 0]);
        let cobweb = brush.state("minecraft:cobweb", &[]);
        let webs = BoxSpec([2, 1, 1], [11, 4, 13]);
        brush.frame.maybe_box(
            brush.ctx,
            brush.site,
            (0.07, false),
            webs,
            (cobweb, cobweb),
            false,
        );
        walls(brush, tall);
        let books = brush.state("minecraft:bookshelf", &[]);
        for z in (3..12).step_by(2) {
            for x in [3, 6, 9] {
                brush.fill(books, [x, 1, z], [x + 1, 3, z]);
            }
        }
        if tall {
            gallery(brush);
            chandelier(brush);
        }
        brush
            .frame
            .create_chest(brush.ctx, brush.site, [3, 3, 5], CHEST);
        if tall {
            let air = brush.state("minecraft:cave_air", &[]);
            brush.set(air, [12, 9, 1]);
            brush
                .frame
                .create_chest(brush.ctx, brush.site, [12, 8, 1], CHEST);
        }
    }
}

/// The shelves and posts along the two long walls.
fn walls(brush: &mut Brush<'_, '_, '_>, tall: bool) {
    let plank = brush.state("minecraft:oak_planks", &[]);
    let shelf = brush.state("minecraft:bookshelf", &[]);
    let east = brush.state("minecraft:wall_torch", &[("facing", "east")]);
    let west = brush.state("minecraft:wall_torch", &[("facing", "west")]);
    for z in 1..=13 {
        let post = (z - 1) % 4 == 0;
        let block = if post { plank } else { shelf };
        for x in [1, 12] {
            brush.fill(block, [x, 1, z], [x, 4, z]);
        }
        if post {
            brush.set(east, [2, 3, z]);
            brush.set(west, [11, 3, z]);
        }
        if tall {
            for x in [1, 12] {
                brush.fill(block, [x, 6, z], [x, 9, z]);
            }
        }
    }
}

/// The upper floor with its railing and ladder.
fn gallery(brush: &mut Brush<'_, '_, '_>) {
    let plank = brush.state("minecraft:oak_planks", &[]);
    brush.fill(plank, [1, 5, 1], [3, 5, 13]);
    brush.fill(plank, [10, 5, 1], [12, 5, 13]);
    brush.fill(plank, [4, 5, 1], [9, 5, 2]);
    brush.fill(plank, [4, 5, 12], [9, 5, 13]);
    for at in [[9, 5, 11], [8, 5, 11], [9, 5, 10]] {
        brush.set(plank, at);
    }
    let fence = |brush: &Brush<'_, '_, '_>, sides: [&str; 2]| {
        brush.state("minecraft:oak_fence", &sides.map(|s| (s, "true")))
    };
    let across = fence(brush, ["west", "east"]);
    let along = fence(brush, ["north", "south"]);
    brush.fill(along, [3, 6, 3], [3, 6, 11]);
    brush.fill(along, [10, 6, 3], [10, 6, 9]);
    brush.fill(across, [4, 6, 2], [9, 6, 2]);
    brush.fill(across, [4, 6, 12], [7, 6, 12]);
    let north_east = fence(brush, ["north", "east"]);
    brush.set(north_east, [3, 6, 2]);
    brush.set(fence(brush, ["south", "east"]), [3, 6, 12]);
    brush.set(fence(brush, ["north", "west"]), [10, 6, 2]);
    let south_west = fence(brush, ["south", "west"]);
    for i in 0..=2 {
        brush.set(south_west, [8 + i, 6, 12 - i]);
        if i != 2 {
            brush.set(north_east, [8 + i, 6, 11 - i]);
        }
    }
    let ladder = brush.state("minecraft:ladder", &[("facing", "south")]);
    for y in 1..=7 {
        brush.set(ladder, [10, y, 13]);
    }
}

/// The fence that hangs from the ceiling with its torches.
fn chandelier(brush: &mut Brush<'_, '_, '_>) {
    let fence = |brush: &Brush<'_, '_, '_>, sides: &[&str]| {
        let on: Vec<_> = sides.iter().map(|s| (*s, "true")).collect();
        brush.state("minecraft:oak_fence", &on)
    };
    let east = fence(brush, &["east"]);
    let west = fence(brush, &["west"]);
    let all = fence(brush, &["north", "south", "west", "east"]);
    for (state, at) in [
        (east, [6, 9, 7]),
        (west, [7, 9, 7]),
        (east, [6, 8, 7]),
        (west, [7, 8, 7]),
        (all, [6, 7, 7]),
        (all, [7, 7, 7]),
        (east, [5, 7, 7]),
        (west, [8, 7, 7]),
        (fence(brush, &["east", "north"]), [6, 7, 6]),
        (fence(brush, &["east", "south"]), [6, 7, 8]),
        (fence(brush, &["west", "north"]), [7, 7, 6]),
        (fence(brush, &["west", "south"]), [7, 7, 8]),
    ] {
        brush.set(state, at);
    }
    let torch = brush.state("minecraft:torch", &[]);
    for at in [
        [5, 8, 7],
        [8, 8, 7],
        [6, 8, 6],
        [6, 8, 8],
        [7, 8, 6],
        [7, 8, 8],
    ] {
        brush.set(torch, at);
    }
}
