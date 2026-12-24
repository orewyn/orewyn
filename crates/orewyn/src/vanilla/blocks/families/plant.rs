//! Support rules of the plants that players place and world generation does not.

use crate::vanilla::worldgen::features::State;
use orewyn_shared::world::behaviour::{Pos, Side};

use crate::vanilla::blocks::families::growth;
use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;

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

/// The head and body blocks of each growing plant.
const PARTS: [(&str, &str); 4] = [
    ("minecraft:kelp", "minecraft:kelp_plant"),
    ("minecraft:cave_vines", "minecraft:cave_vines_plant"),
    ("minecraft:twisting_vines", "minecraft:twisting_vines_plant"),
    ("minecraft:weeping_vines", "minecraft:weeping_vines_plant"),
];

/// A head with its plant beyond it becomes body; a body that lost what was beyond it becomes
/// the head, with an age from its place in place of vanilla's random one.
fn turned(w: &World<'_>, pos: Pos, state: State, beyond: State) -> State {
    let name = w.name(state);
    let Some((head, body)) = PARTS.iter().find(|(h, b)| name == *h || name == *b) else {
        return state;
    };
    let other = w.name(beyond);
    let more = other == *head || other == *body;
    let block = match (name == *head, more) {
        (true, true) => body,
        (false, false) => head,
        _ => return state,
    };
    let Some(mut next) = w.data.states.default_state(block) else {
        return state;
    };
    let berries = w.prop(state, "berries");
    if !berries.is_empty() {
        next = w.with(next, "berries", berries);
    }
    if !more {
        let [x, y, z] = pos;
        let age = x.wrapping_add(y).wrapping_add(z).unsigned_abs() % 25;
        next = w.with(next, "age", &age.to_string());
    }
    next
}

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
    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, other: State) -> State {
        // A part that lost its support stays until its scheduled tick.
        if side == root(w, state).opposite() {
            turned(w, pos, state, other)
        } else {
            state
        }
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
        let kept = cx.w.with(cx.block()?, "persistent", "true");
        let distance = growth::leaf_distance(&cx.w, cx.pos);
        Some(vec![(
            cx.pos,
            cx.w.with(kept, "distance", &distance.to_string()),
        )])
    }
}
