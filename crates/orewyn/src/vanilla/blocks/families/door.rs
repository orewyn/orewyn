//! Doors: two halves that live and change together, and a hinge that looks around.

use crate::vanilla::worldgen::features::{State, flag};
use orewyn_shared::world::behaviour::{Pos, Side};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look;

pub(crate) struct Door;

/// Vanilla's `getHinge`: away from a second door, toward a wall, else by the click.
fn hinge(cx: &Place<'_>, facing: Side) -> &'static str {
    let w = &cx.w;
    let full = |p: Pos| i32::from(w.flag(w.get(p), flag::FULL_COLLISION));
    let above = Side::Up.from(cx.pos);
    let (left, right) = (look::counter_clockwise(facing), look::clockwise(facing));
    let walls = full(right.from(cx.pos)) + full(right.from(above))
        - full(left.from(cx.pos))
        - full(left.from(above));
    let door = |side: Side| {
        let s = w.get(side.from(cx.pos));
        w.is(s, "DoorBlock") && w.prop(s, "half") == "lower"
    };
    let (door_left, door_right) = (door(left), door(right));
    if (door_left && !door_right) || walls > 0 {
        return "right";
    }
    if (door_right && !door_left) || walls < 0 {
        return "left";
    }
    let [x, _, z] = cx.at;
    let right_half = match facing {
        Side::West => z < 0.5,
        Side::East => z > 0.5,
        Side::North => x > 0.5,
        Side::South => x < 0.5,
        Side::Down | Side::Up => false,
    };
    if right_half { "right" } else { "left" }
}

impl Family for Door {
    // The other half follows by its shape update.
    fn clicked(&self, w: &World<'_>, state: State, _: f32) -> Option<State> {
        (w.name(state) != "minecraft:iron_door").then(|| w.toggled(state))
    }

    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let above = Side::Up.from(cx.pos);
        if !cx.free(above) {
            return None;
        }
        let facing = cx.look();
        let lower = cx.w.with(cx.block()?, "facing", look::name(facing));
        let lower = cx.w.with(lower, "hinge", hinge(cx, facing));
        let lower = cx.w.with(lower, "half", "lower");
        Some(vec![
            (cx.pos, lower),
            (above, cx.w.with(lower, "half", "upper")),
        ])
    }

    fn update(&self, w: &World<'_>, _: Pos, state: State, side: Side, neighbour: State) -> State {
        let lower = w.prop(state, "half") == "lower";
        let toward_other = side == if lower { Side::Up } else { Side::Down };
        if !toward_other {
            return state;
        }
        // Any door: waxing turns one half into another block, and this half follows.
        if w.is(neighbour, "DoorBlock") && w.prop(neighbour, "half") != w.prop(state, "half") {
            let half = w.prop(state, "half");
            w.with(neighbour, "half", half)
        } else {
            w.data.air
        }
    }

    fn survives(&self, w: &World<'_>, pos: Pos, state: State) -> bool {
        let below = w.get(Side::Down.from(pos));
        if w.prop(state, "half") == "lower" {
            w.sturdy(below, Side::Up)
        } else {
            // While a door is placed, the lower half is not there yet.
            true
        }
    }
}
