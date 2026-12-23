//! Fence gates and trapdoors.

use crate::worldgen::features::State;
use orewyn_world::behaviour::{Pos, Side};

use crate::blocks::family::{Family, Place};
use crate::blocks::level::World;
use crate::blocks::look;

pub(crate) struct FenceGate;

fn wall_beside(w: &World<'_>, pos: Pos, facing: Side) -> bool {
    [look::clockwise(facing), look::counter_clockwise(facing)]
        .iter()
        .any(|s| w.tagged(w.get(s.from(pos)), "walls"))
}

fn yes(b: bool) -> &'static str {
    if b { "true" } else { "false" }
}

impl Family for FenceGate {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let facing = cx.look();
        let state = cx.w.with(cx.block()?, "facing", look::name(facing));
        let state =
            cx.w.with(state, "in_wall", yes(wall_beside(&cx.w, cx.pos, facing)));
        Some(vec![(cx.pos, state)])
    }

    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
        let facing = look::parse(w.prop(state, "facing"));
        if look::vertical(side) || look::same_axis(side, facing) {
            return state;
        }
        w.with(state, "in_wall", yes(wall_beside(w, pos, facing)))
    }
}

pub(crate) struct TrapDoor;

impl Family for TrapDoor {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let (facing, top) = if !cx.replacing_clicked && !look::vertical(cx.face) {
            (cx.face, cx.at[1] > 0.5)
        } else {
            (cx.look().opposite(), cx.face != Side::Up)
        };
        let state = cx.w.with(cx.block()?, "facing", look::name(facing));
        let state = cx.w.with(state, "half", if top { "top" } else { "bottom" });
        Some(vec![(cx.pos, state)])
    }
}
