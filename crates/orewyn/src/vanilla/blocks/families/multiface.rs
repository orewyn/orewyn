//! Glow lichen, sculk veins and vines: one face for each side that they cling to.

use crate::vanilla::worldgen::features::State;
use orewyn_shared::world::behaviour::{Pos, Side};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look;

const SIDES: [Side; 6] = Side::SHAPE_ORDER;

/// The state with a face toward the first side that the player looks at and that holds.
fn add_face(cx: &Place<'_>, sides: &[Side]) -> Option<Vec<(Pos, State)>> {
    let there = cx.there();
    let own = cx.blocks.first().is_some_and(|b| b == cx.w.name(there));
    let base = if own {
        there
    } else {
        let block = cx.block()?;
        SIDES
            .iter()
            .fold(block, |s, side| cx.w.with(s, look::name(*side), "false"))
    };
    cx.nearest()
        .into_iter()
        .filter(|s| sides.contains(s))
        .find(|s| cx.w.prop(base, look::name(*s)) == "false" && cx.w.sturdy_at(cx.pos, *s))
        .map(|s| vec![(cx.pos, cx.w.with(base, look::name(s), "true"))])
}

/// Whether a face can be added to the block there.
fn has_room(cx: &Place<'_>, there: State, sides: &[Side]) -> bool {
    cx.blocks.first().is_some_and(|b| b == cx.w.name(there))
        && sides
            .iter()
            .any(|s| cx.w.prop(there, look::name(*s)) == "false")
}

/// Drops the face on `side` when its support is gone; air when no face is left.
fn drop_face(w: &World<'_>, pos: Pos, state: State, side: Side) -> State {
    let key = look::name(side);
    if w.prop(state, key) != "true" || w.sturdy_at(pos, side) {
        return state;
    }
    let next = w.with(state, key, "false");
    let left = SIDES.iter().any(|s| w.prop(next, look::name(*s)) == "true");
    if left { next } else { w.data.air }
}

pub(crate) struct Multiface;

impl Family for Multiface {
    fn gives_way(&self, cx: &Place<'_>, _: State) -> bool {
        // Another item takes its place; its own only adds a face.
        cx.blocks.first().is_none_or(|b| b != cx.w.name(cx.there()))
    }

    fn merges(&self, cx: &Place<'_>, there: State, _: bool) -> bool {
        has_room(cx, there, &SIDES)
    }

    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        add_face(cx, &SIDES)
    }

    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
        drop_face(w, pos, state, side)
    }
}

/// A vine clings to the sides and the ceiling.
pub(crate) struct Vine;

const VINE: [Side; 5] = [Side::Up, Side::North, Side::South, Side::West, Side::East];

impl Family for Vine {
    fn merges(&self, cx: &Place<'_>, there: State, _: bool) -> bool {
        has_room(cx, there, &VINE)
    }

    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        add_face(cx, &VINE)
    }

    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
        if side == Side::Down {
            state
        } else {
            drop_face(w, pos, state, side)
        }
    }
}
