//! `postProcess` of the room crossing and the five way crossing.

use super::piece::Piece;
use crate::vanilla::worldgen::structure::coded::Brush;

impl Piece {
    pub(super) fn room(&self, brush: &mut Brush<'_, '_, '_>, furniture: i32) {
        self.shell(brush, [10, 6, 10], true);
        self.door.place(brush, [4, 1, 0]);
        brush.hollow([4, 1, 10], [6, 3, 10]);
        brush.hollow([0, 1, 4], [0, 3, 6]);
        brush.hollow([10, 1, 4], [10, 3, 6]);
        match furniture {
            0 => pillar_of_light(brush),
            1 => fountain(brush),
            2 => loft(brush),
            _ => {}
        }
    }

    /// `leftLow`, `leftHigh`, `rightLow` and `rightHigh` say which side exits are open.
    pub(super) fn five_crossing(&self, brush: &mut Brush<'_, '_, '_>, open: [bool; 4]) {
        let [left_low, left_high, right_low, right_high] = open;
        self.shell(brush, [9, 8, 10], true);
        self.door.place(brush, [4, 3, 0]);
        for (open, x, y, z) in [
            (left_low, 0, 3, 1),
            (right_low, 9, 3, 1),
            (left_high, 0, 5, 7),
            (right_high, 9, 5, 7),
        ] {
            if open {
                brush.hollow([x, y, z], [x, y + 2, z + 2]);
            }
        }
        brush.hollow([5, 1, 10], [7, 3, 10]);
        for (min, max) in [
            ([1, 2, 1], [8, 2, 6]),
            ([4, 1, 5], [4, 4, 9]),
            ([8, 1, 5], [8, 4, 9]),
            ([1, 4, 7], [3, 4, 9]),
            ([1, 3, 5], [3, 3, 6]),
        ] {
            self.stone(brush, min, max, false);
        }
        let slab = brush.state("minecraft:smooth_stone_slab", &[]);
        brush.fill(slab, [1, 3, 4], [3, 3, 4]);
        brush.fill(slab, [1, 4, 6], [3, 4, 6]);
        self.stone(brush, [5, 1, 7], [7, 1, 8], false);
        brush.fill(slab, [5, 1, 9], [7, 1, 9]);
        brush.fill(slab, [5, 2, 7], [7, 2, 7]);
        brush.fill(slab, [4, 5, 7], [4, 5, 9]);
        brush.fill(slab, [8, 5, 7], [8, 5, 9]);
        let double = brush.state("minecraft:smooth_stone_slab", &[("type", "double")]);
        brush.fill(double, [5, 5, 7], [7, 5, 9]);
        let torch = brush.state("minecraft:wall_torch", &[("facing", "south")]);
        brush.set(torch, [6, 5, 6]);
    }
}

fn pillar_of_light(brush: &mut Brush<'_, '_, '_>) {
    let brick = brush.state("minecraft:stone_bricks", &[]);
    for y in 1..=3 {
        brush.set(brick, [5, y, 5]);
    }
    for (facing, at) in [
        ("west", [4, 3, 5]),
        ("east", [6, 3, 5]),
        ("south", [5, 3, 4]),
        ("north", [5, 3, 6]),
    ] {
        let torch = brush.state("minecraft:wall_torch", &[("facing", facing)]);
        brush.set(torch, at);
    }
    let slab = brush.state("minecraft:smooth_stone_slab", &[]);
    for [x, z] in [
        [4, 4],
        [4, 5],
        [4, 6],
        [6, 4],
        [6, 5],
        [6, 6],
        [5, 4],
        [5, 6],
    ] {
        brush.set(slab, [x, 1, z]);
    }
}

fn fountain(brush: &mut Brush<'_, '_, '_>) {
    let brick = brush.state("minecraft:stone_bricks", &[]);
    for i in 0..5 {
        brush.set(brick, [3, 1, 3 + i]);
        brush.set(brick, [7, 1, 3 + i]);
        brush.set(brick, [3 + i, 1, 3]);
        brush.set(brick, [3 + i, 1, 7]);
    }
    for y in 1..=3 {
        brush.set(brick, [5, y, 5]);
    }
    let water = brush.state("minecraft:water", &[]);
    brush.set(water, [5, 4, 5]);
}

/// The wooden floor over a cobblestone cage, with a chest up a ladder.
fn loft(brush: &mut Brush<'_, '_, '_>) {
    let cobble = brush.state("minecraft:cobblestone", &[]);
    for z in 1..=9 {
        brush.set(cobble, [1, 3, z]);
        brush.set(cobble, [9, 3, z]);
    }
    for x in 1..=9 {
        brush.set(cobble, [x, 3, 1]);
        brush.set(cobble, [x, 3, 9]);
    }
    for at in [
        [5, 1, 4],
        [5, 1, 6],
        [5, 3, 4],
        [5, 3, 6],
        [4, 1, 5],
        [6, 1, 5],
        [4, 3, 5],
        [6, 3, 5],
    ] {
        brush.set(cobble, at);
    }
    for y in 1..=3 {
        for [x, z] in [[4, 4], [6, 4], [4, 6], [6, 6]] {
            brush.set(cobble, [x, y, z]);
        }
    }
    let torch = brush.state("minecraft:wall_torch", &[]);
    brush.set(torch, [5, 3, 5]);
    planks(brush);
    let ladder = brush.state("minecraft:ladder", &[("facing", "west")]);
    for y in 1..=3 {
        brush.set(ladder, [9, y, 3]);
    }
    brush.frame.create_chest(
        brush.ctx,
        brush.site,
        [3, 4, 8],
        "minecraft:chests/stronghold_crossing",
    );
}

fn planks(brush: &mut Brush<'_, '_, '_>) {
    let plank = brush.state("minecraft:oak_planks", &[]);
    for z in 2..=8 {
        brush.set(plank, [2, 3, z]);
        brush.set(plank, [3, 3, z]);
        if z <= 3 || z >= 7 {
            for x in 4..=6 {
                brush.set(plank, [x, 3, z]);
            }
        }
        brush.set(plank, [7, 3, z]);
        brush.set(plank, [8, 3, z]);
    }
}
