//! `postProcess` of the stairs, corridors, turns and the prison.

use super::door::Door;
use super::piece::Piece;
use crate::vanilla::worldgen::structure::coded::Brush;
use crate::vanilla::worldgen::structure::geom::Direction;

impl Piece {
    pub(super) fn straight(&self, brush: &mut Brush<'_, '_, '_>, left: bool, right: bool) {
        self.shell(brush, [4, 4, 6], true);
        self.door.place(brush, [1, 1, 0]);
        Door::Opening.place(brush, [1, 1, 6]);
        let east = brush.state("minecraft:wall_torch", &[("facing", "east")]);
        let west = brush.state("minecraft:wall_torch", &[("facing", "west")]);
        for (torch, at) in [
            (east, [1, 2, 1]),
            (west, [3, 2, 1]),
            (east, [1, 2, 5]),
            (west, [3, 2, 5]),
        ] {
            brush
                .frame
                .maybe_place(brush.ctx, brush.site, 0.1, torch, at);
        }
        if left {
            brush.hollow([0, 1, 2], [0, 3, 4]);
        }
        if right {
            brush.hollow([4, 1, 2], [4, 3, 4]);
        }
    }

    /// `LeftTurn` or `RightTurn`, which open the other way when they face south or west.
    pub(super) fn turn(&self, brush: &mut Brush<'_, '_, '_>, left: bool) {
        self.shell(brush, [4, 4, 4], true);
        self.door.place(brush, [1, 1, 0]);
        let ahead = matches!(
            self.frame.orientation,
            Some(Direction::North | Direction::East)
        );
        let x = if ahead == left { 0 } else { 4 };
        brush.hollow([x, 1, 1], [x, 3, 3]);
    }

    pub(super) fn chest_corridor(&self, brush: &mut Brush<'_, '_, '_>) {
        self.shell(brush, [4, 4, 6], true);
        self.door.place(brush, [1, 1, 0]);
        Door::Opening.place(brush, [1, 1, 6]);
        let brick = brush.state("minecraft:stone_bricks", &[]);
        brush.fill(brick, [3, 1, 2], [3, 1, 4]);
        let slab = brush.state("minecraft:stone_brick_slab", &[]);
        for at in [[3, 1, 1], [3, 1, 5], [3, 2, 2], [3, 2, 4]] {
            brush.set(slab, at);
        }
        for z in 2..=4 {
            brush.set(slab, [2, 1, z]);
        }
        brush.frame.create_chest(
            brush.ctx,
            brush.site,
            [3, 2, 3],
            "minecraft:chests/stronghold_corridor",
        );
    }

    pub(super) fn straight_stairs(&self, brush: &mut Brush<'_, '_, '_>) {
        self.shell(brush, [4, 10, 7], true);
        self.door.place(brush, [1, 7, 0]);
        Door::Opening.place(brush, [1, 1, 7]);
        let stairs = brush.state("minecraft:cobblestone_stairs", &[("facing", "south")]);
        let brick = brush.state("minecraft:stone_bricks", &[]);
        for i in 0..6 {
            for x in 1..=3 {
                brush.set(stairs, [x, 6 - i, 1 + i]);
            }
            if i < 5 {
                for x in 1..=3 {
                    brush.set(brick, [x, 5 - i, 1 + i]);
                }
            }
        }
    }

    pub(super) fn stairs_down(&self, brush: &mut Brush<'_, '_, '_>) {
        self.shell(brush, [4, 10, 4], true);
        self.door.place(brush, [1, 7, 0]);
        Door::Opening.place(brush, [1, 1, 4]);
        let brick = brush.state("minecraft:stone_bricks", &[]);
        let slab = brush.state("minecraft:smooth_stone_slab", &[]);
        for (state, at) in [
            (brick, [2, 6, 1]),
            (brick, [1, 5, 1]),
            (slab, [1, 6, 1]),
            (brick, [1, 5, 2]),
            (brick, [1, 4, 3]),
            (slab, [1, 5, 3]),
            (brick, [2, 4, 3]),
            (brick, [3, 3, 3]),
            (slab, [3, 4, 3]),
            (brick, [3, 3, 2]),
            (brick, [3, 2, 1]),
            (slab, [3, 3, 1]),
            (brick, [2, 2, 1]),
            (brick, [1, 1, 1]),
            (slab, [1, 2, 1]),
            (brick, [1, 1, 2]),
            (slab, [1, 1, 3]),
        ] {
            brush.set(state, at);
        }
    }

    pub(super) fn prison(&self, brush: &mut Brush<'_, '_, '_>) {
        self.shell(brush, [8, 4, 10], true);
        self.door.place(brush, [1, 1, 0]);
        brush.hollow([1, 1, 10], [3, 3, 10]);
        for z in [1, 3, 7, 9] {
            self.stone(brush, [4, 1, z], [4, 3, z], false);
        }
        cells(brush);
        let lower = brush.state("minecraft:iron_door", &[("facing", "west")]);
        let upper = brush.state(
            "minecraft:iron_door",
            &[("facing", "west"), ("half", "upper")],
        );
        for z in [2, 8] {
            brush.set(lower, [4, 1, z]);
            brush.set(upper, [4, 2, z]);
        }
    }
}

/// The bars of the prison's cells.
fn cells(brush: &mut Brush<'_, '_, '_>) {
    let along_z = brush.state(
        "minecraft:iron_bars",
        &[("north", "true"), ("south", "true")],
    );
    let corner = brush.state(
        "minecraft:iron_bars",
        &[("north", "true"), ("south", "true"), ("east", "true")],
    );
    let along_x = brush.state("minecraft:iron_bars", &[("west", "true"), ("east", "true")]);
    for y in 1..=3 {
        brush.set(along_z, [4, y, 4]);
        brush.set(corner, [4, y, 5]);
        brush.set(along_z, [4, y, 6]);
        for x in 5..=7 {
            brush.set(along_x, [x, y, 5]);
        }
    }
    brush.set(along_z, [4, 3, 2]);
    brush.set(along_z, [4, 3, 8]);
}
