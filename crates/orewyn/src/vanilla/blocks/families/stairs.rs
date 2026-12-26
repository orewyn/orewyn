//! Stairs: facing, half, and the corner shape that neighbouring stairs make.

use crate::vanilla::worldgen::features::State;
use orewyn_shared::world::behaviour::{Pos, Side};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look;

pub(crate) struct Stairs;

/// Whether the stair may turn toward the block on `side`: it is no stair in the same position.
fn can_turn(w: &World<'_>, pos: Pos, state: State, side: Side) -> bool {
    let next = w.get(side.from(pos));
    !w.is(next, "StairBlock")
        || w.prop(next, "facing") != w.prop(state, "facing")
        || w.prop(next, "half") != w.prop(state, "half")
}

/// The shape of stairs beside their neighbours.
fn shape(w: &World<'_>, pos: Pos, state: State) -> &'static str {
    let facing = look::parse(w.prop(state, "facing"));
    let half = w.prop(state, "half");
    let turn = |side: Side| {
        let next = w.get(side.from(pos));
        (w.is(next, "StairBlock") && w.prop(next, "half") == half)
            .then(|| look::parse(w.prop(next, "facing")))
            .filter(|d| !look::same_axis(*d, facing))
    };
    if let Some(behind) = turn(facing)
        && can_turn(w, pos, state, behind.opposite())
    {
        return if behind == look::counter_clockwise(facing) {
            "outer_left"
        } else {
            "outer_right"
        };
    }
    if let Some(front) = turn(facing.opposite())
        && can_turn(w, pos, state, front)
    {
        return if front == look::counter_clockwise(facing) {
            "inner_left"
        } else {
            "inner_right"
        };
    }
    "straight"
}

impl Family for Stairs {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let half = if cx.upper_half() { "top" } else { "bottom" };
        let state = cx.w.with(cx.block()?, "facing", look::name(cx.look()));
        let state = cx.w.with(state, "half", half);
        let state = cx.w.with(state, "shape", shape(&cx.w, cx.pos, state));
        Some(vec![(cx.pos, state)])
    }

    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
        if look::vertical(side) {
            state
        } else {
            w.with(state, "shape", shape(w, pos, state))
        }
    }
}
