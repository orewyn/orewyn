//! Beds: a foot and a head, side by side.

use crate::worldgen::features::State;
use orewyn_world::behaviour::{Pos, Side};

use crate::blocks::family::{Family, Place};
use crate::blocks::level::World;
use crate::blocks::look;

pub(crate) struct Bed;

impl Family for Bed {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let facing = cx.look();
        let head_at = facing.from(cx.pos);
        if !cx.free(head_at) {
            return None;
        }
        let foot = cx.w.with(cx.block()?, "facing", look::name(facing));
        let foot = cx.w.with(foot, "part", "foot");
        Some(vec![
            (cx.pos, foot),
            (head_at, cx.w.with(foot, "part", "head")),
        ])
    }

    fn update(&self, w: &World<'_>, _: Pos, state: State, side: Side, neighbour: State) -> State {
        let facing = look::parse(w.prop(state, "facing"));
        let part = w.prop(state, "part");
        let other = if part == "foot" {
            facing
        } else {
            facing.opposite()
        };
        if side != other {
            return state;
        }
        if w.same_block(neighbour, state) && w.prop(neighbour, "part") != part {
            w.with(state, "occupied", w.prop(neighbour, "occupied"))
        } else {
            w.data.air
        }
    }
}
