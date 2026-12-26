//! Walls: low or tall sides by what is above, and a post where they do not run straight.

use crate::vanilla::worldgen::features::State;
use orewyn_shared::world::behaviour::{Pos, Side};

use super::connect::{excluded, gate_across};
use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look::{self, HORIZONTAL};

pub(crate) struct Wall;

fn joins(w: &World<'_>, other: State, side: Side) -> bool {
    let held = !excluded(w, other) && w.sturdy(other, side.opposite());
    w.tagged(other, "walls") || held || w.is(other, "IronBarsBlock") || gate_across(w, other, side)
}

/// The wall at `pos` with the sides of `connected`, raised by the block above.
///
/// `ponytail:` whether the block above covers a side is read from its sturdy bottom face, not
/// from its collision shape. Upgrade path: the collision shapes of 0.2.0.
fn shaped(w: &World<'_>, pos: Pos, state: State, connected: [bool; 4]) -> State {
    let above = w.get(Side::Up.from(pos));
    let covered = w.sturdy(above, Side::Down);
    let mut sides = [false; 4];
    let mut out = state;
    for ((side, joined), has) in HORIZONTAL.iter().zip(connected).zip(&mut sides) {
        let key = look::name(*side);
        let under_wall = w.tagged(above, "walls") && w.prop(above, key) != "none";
        let height = match (joined, covered || under_wall) {
            (false, _) => "none",
            (true, false) => "low",
            (true, true) => "tall",
        };
        out = w.with(out, key, height);
        *has = joined;
    }
    let up = post(w, above, out, sides);
    w.with(out, "up", if up { "true" } else { "false" })
}

/// Whether the wall raises its post.
fn post(w: &World<'_>, above: State, state: State, [north, east, south, west]: [bool; 4]) -> bool {
    if w.tagged(above, "walls") && w.prop(above, "up") == "true" {
        return true;
    }
    let lone = !(north || east || south || west);
    if lone || north != south || east != west {
        return true;
    }
    let tall = |k: &str| w.prop(state, k) == "tall";
    if (tall("north") && tall("south")) || (tall("east") && tall("west")) {
        return false;
    }
    w.tagged(above, "wall_post_override") || w.center_sturdy(above, Side::Down)
}

impl Family for Wall {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let connected = HORIZONTAL.map(|s| joins(&cx.w, cx.w.get(s.from(cx.pos)), s));
        let state = shaped(&cx.w, cx.pos, cx.block()?, connected);
        Some(vec![(cx.pos, state)])
    }

    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, neighbour: State) -> State {
        if side == Side::Down {
            return state;
        }
        let connected = HORIZONTAL.map(|s| {
            if s == side {
                joins(w, neighbour, s)
            } else {
                w.prop(state, look::name(s)) != "none"
            }
        });
        shaped(w, pos, state, connected)
    }
}
