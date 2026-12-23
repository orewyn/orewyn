//! Chests, which join into double chests, and the blocks that open a screen and face the player.

use crate::worldgen::features::State;
use orewyn_world::behaviour::{Pos, Side};

use crate::blocks::family::{Family, Place};
use crate::blocks::level::World;
use crate::blocks::look;

/// The side on which the other half of a `left` or `right` chest is.
fn joined(half: &str, facing: Side) -> Side {
    if half == "left" {
        look::clockwise(facing)
    } else {
        look::counter_clockwise(facing)
    }
}

/// Chests and their trapped and copper kinds. `ponytail:` sneaking does not keep a new chest
/// single, because a placement does not say whether the player sneaks. Upgrade path: a field of
/// `Placement`.
pub(crate) struct Chest;

impl Family for Chest {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let state = cx.block()?;
        let facing = cx.look().opposite();
        let joins = |side: Side| {
            cx.w.view.state(side.from(cx.pos)).is_some_and(|other| {
                cx.w.same_block(state, other)
                    && cx.w.prop(other, "type") == "single"
                    && cx.w.prop(other, "facing") == look::name(facing)
            })
        };
        let half = if joins(look::clockwise(facing)) {
            "left"
        } else if joins(look::counter_clockwise(facing)) {
            "right"
        } else {
            "single"
        };
        let state = cx.w.with(state, "facing", look::name(facing));
        Some(vec![(cx.pos, cx.w.with(state, "type", half))])
    }

    fn update(
        &self,
        w: &World<'_>,
        _pos: Pos,
        state: State,
        side: Side,
        neighbour: State,
    ) -> State {
        if look::vertical(side) {
            return state;
        }
        let facing = look::parse(w.prop(state, "facing"));
        let half = w.prop(state, "type");
        let other = w.prop(neighbour, "type");
        let connects = w.same_block(state, neighbour)
            && w.prop(neighbour, "facing") == w.prop(state, "facing");
        if half == "single" {
            if connects && other != "single" && joined(other, facing) == side.opposite() {
                let mine = if other == "left" { "right" } else { "left" };
                return w.with(state, "type", mine);
            }
        } else if joined(half, facing) == side && !(connects && other != "single") {
            return w.with(state, "type", "single");
        }
        state
    }
}

/// Furnaces and ender chests face the player.
pub(crate) struct FacingPlayer;

impl Family for FacingPlayer {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let state =
            cx.w.with(cx.block()?, "facing", look::name(cx.look().opposite()));
        Some(vec![(cx.pos, state)])
    }
}

/// Barrels, dispensers and droppers face the player, up and down included.
pub(crate) struct TowardPlayer;

impl Family for TowardPlayer {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let [first, ..] = look::nearest(cx.yaw, cx.pitch);
        let state =
            cx.w.with(cx.block()?, "facing", look::name(first.opposite()));
        Some(vec![(cx.pos, state)])
    }
}
