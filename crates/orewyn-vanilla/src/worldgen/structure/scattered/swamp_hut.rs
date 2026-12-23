//! `SwampHutPiece`.

use super::super::coded::Painter;
use super::super::geom::Pos;
use super::Layout;

/// The swamp hut.
#[derive(Debug, Default)]
pub(in super::super) struct SwampHut;

impl Layout for SwampHut {
    const ID: &'static str = "minecraft:tesh";
    const SIZE: Pos = [7, 7, 9];
    const PLACED: &'static [&'static str] = &["Witch", "Cat"];

    fn build(&self, p: &mut Painter<'_, '_>) {
        walls(p);
        furniture(p);
        roof(p);
        for z in [2, 7] {
            for x in [1, 5] {
                p.column([x, -1, z], "oak_log");
            }
        }
    }
}

fn walls(p: &mut Painter<'_, '_>) {
    for (from, to) in [
        ([1, 1, 1], [5, 1, 7]),
        ([1, 4, 2], [5, 4, 7]),
        ([2, 1, 0], [4, 1, 0]),
        ([2, 2, 2], [3, 3, 2]),
        ([1, 2, 3], [1, 3, 6]),
        ([5, 2, 3], [5, 3, 6]),
        ([2, 2, 7], [4, 3, 7]),
    ] {
        p.fill(from, to, "spruce_planks");
    }
    for (x, z) in [(1, 2), (5, 2), (1, 7), (5, 7)] {
        p.fill([x, 0, z], [x, 3, z], "oak_log");
    }
}

fn furniture(p: &mut Painter<'_, '_>) {
    p.sets("oak_fence", &[[2, 3, 2], [3, 3, 7]]);
    p.sets("air", &[[1, 3, 4], [5, 3, 4], [5, 3, 5]]);
    p.set([1, 3, 5], "potted_red_mushroom");
    p.set([3, 2, 6], "crafting_table");
    p.set([4, 2, 6], "cauldron");
    p.sets("oak_fence", &[[1, 2, 1], [5, 2, 1]]);
}

fn roof(p: &mut Painter<'_, '_>) {
    let north = "spruce_stairs[facing=north]";
    let south = "spruce_stairs[facing=south]";
    p.fill([0, 4, 1], [6, 4, 1], north);
    p.fill([0, 4, 2], [0, 4, 7], "spruce_stairs[facing=east]");
    p.fill([6, 4, 2], [6, 4, 7], "spruce_stairs[facing=west]");
    p.fill([0, 4, 8], [6, 4, 8], south);
    for (at, facing, shape) in [
        ([0, 4, 1], "north", "outer_right"),
        ([6, 4, 1], "north", "outer_left"),
        ([0, 4, 8], "south", "outer_left"),
        ([6, 4, 8], "south", "outer_right"),
    ] {
        p.set(at, &format!("spruce_stairs[facing={facing},shape={shape}]"));
    }
}
