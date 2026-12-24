//! Chests, which join into double chests, and the blocks that open a screen and face the player.

use crate::vanilla::worldgen::features::State;
use orewyn_shared::world::behaviour::{Pos, Side};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look;

/// The side on which the other half of a `left` or `right` chest is.
pub(crate) fn joined(half: &str, facing: Side) -> Side {
    if half == "left" {
        look::clockwise(facing)
    } else {
        look::counter_clockwise(facing)
    }
}

/// Chests and their trapped and copper kinds. A new chest joins a single chest beside it,
/// unless the player sneaks: then it joins only the one whose side was clicked.
pub(crate) struct Chest;

impl Family for Chest {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let state = cx.block()?;
        // The facing of a single chest of the same kind on a side.
        let single = |side: Side| {
            let other = cx.w.view.state(side.from(cx.pos))?;
            (cx.w.same_block(state, other) && cx.w.prop(other, "type") == "single")
                .then(|| look::parse(cx.w.prop(other, "facing")))
        };
        let mut facing = cx.look().opposite();
        let mut half = "single";
        if !cx.sneaking {
            let joins = |side: Side| single(side) == Some(facing);
            if joins(look::clockwise(facing)) {
                half = "left";
            } else if joins(look::counter_clockwise(facing)) {
                half = "right";
            }
        } else if !look::vertical(cx.face)
            && let Some(other) = single(cx.face.opposite())
            && other != cx.face
            && other != cx.face.opposite()
        {
            facing = other;
            half = if look::counter_clockwise(facing) == cx.face.opposite() {
                "right"
            } else {
                "left"
            };
        }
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
        // Copper chests join whatever their weathering and wax (`CopperChestBlock`).
        let copper = |s| w.is(s, "CopperChestBlock");
        let connects = (w.same_block(state, neighbour) || copper(state) && copper(neighbour))
            && w.prop(neighbour, "facing") == w.prop(state, "facing");
        if half == "single" {
            if connects && other != "single" && joined(other, facing) == side.opposite() {
                let mine = if other == "left" { "right" } else { "left" };
                return w.with(state, "type", mine);
            }
        } else if joined(half, facing) == side {
            if !(connects && other != "single") {
                return w.with(state, "type", "single");
            }
            // The halves of a copper chest are one block: the one that changed wins.
            if copper(state) {
                return w.like(state, w.name(neighbour)).unwrap_or(state);
            }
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
