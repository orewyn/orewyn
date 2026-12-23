//! Support rules of the plants that players place and world generation does not.

use crate::worldgen::features::State;
use orewyn_world::behaviour::{Pos, Side};

use crate::blocks::family::{Family, Place};
use crate::blocks::level::World;

/// Air when the block on `side` changed and the plant cannot stay.
fn held(family: &dyn Family, w: &World<'_>, pos: Pos, state: State, changed: bool) -> State {
    if changed && !family.survives(w, pos, state) {
        w.data.air
    } else {
        state
    }
}

macro_rules! on_block {
    ($name:ident, $block:literal) => {
        pub(crate) struct $name;

        impl Family for $name {
            fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
                held(self, w, pos, state, side == Side::Down)
            }

            fn survives(&self, w: &World<'_>, pos: Pos, _: State) -> bool {
                w.name(w.get(Side::Down.from(pos))) == $block
            }
        }
    };
}

on_block!(OnFarmland, "minecraft:farmland");
on_block!(OnSoulSand, "minecraft:soul_sand");

/// Kelp and the vines that grow in a line: each part holds on to the one it grew from.
pub(crate) struct Growing;

/// The side a growing plant holds on to.
fn root(w: &World<'_>, state: State) -> Side {
    let name = w.name(state);
    if name.contains("weeping") || name.contains("cave_vines") {
        Side::Up
    } else {
        Side::Down
    }
}

impl Family for Growing {
    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
        held(self, w, pos, state, side == root(w, state))
    }

    fn survives(&self, w: &World<'_>, pos: Pos, state: State) -> bool {
        let side = root(w, state);
        let holder = w.get(side.from(pos));
        let kelp = w.name(state).contains("kelp");
        let wet = !kelp || w.water_source(pos) || w.is(w.get(pos), "KelpPlantBlock");
        wet && (w.is(holder, "GrowingPlantBlock") || w.sturdy(holder, side.opposite()))
    }
}

/// Spore blossoms and hanging roots hang under a block.
pub(crate) struct Hanging;

impl Family for Hanging {
    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
        held(self, w, pos, state, side == Side::Up)
    }

    fn survives(&self, w: &World<'_>, pos: Pos, _: State) -> bool {
        w.center_sturdy(w.get(Side::Up.from(pos)), Side::Down)
    }
}

/// Leaves that a player places never decay.
pub(crate) struct Leaves;

impl Family for Leaves {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        Some(vec![(cx.pos, cx.w.with(cx.block()?, "persistent", "true"))])
    }
}
