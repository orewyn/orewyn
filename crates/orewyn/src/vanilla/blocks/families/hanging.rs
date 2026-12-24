//! Hanging signs hang under a block or from the side of one.

use crate::vanilla::worldgen::features::State;
use orewyn_shared::world::behaviour::{Pos, Side};

use super::torch::{on_wall, rotation};
use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look;

/// Whether the hanging sign at `state` faces along the axis of `toward`.
fn same_way(w: &World<'_>, state: State, toward: Side) -> bool {
    if !w.is(state, "CeilingHangingSignBlock") && !w.is(state, "WallHangingSignBlock") {
        return false;
    }
    if on_wall(w, state) {
        return look::same_axis(look::parse(w.prop(state, "facing")), toward);
    }
    let north_south = matches!(toward, Side::North | Side::South);
    match w.prop(state, "rotation") {
        "0" | "8" => north_south,
        "4" | "12" => !north_south,
        _ => false,
    }
}

/// Vanilla's hanging sign under a block: on two chains, square to the block, or on one chain
/// at any angle under a block without a full face.
///
/// `ponytail:` sneaking does not ask for one chain, because a placement does not say whether
/// the player sneaks. Upgrade path: a field of `Placement`.
fn ceiling(cx: &Place<'_>) -> Option<State> {
    let above = cx.w.get(Side::Up.from(cx.pos));
    let toward = cx.look();
    let one_chain = !cx.w.sturdy(above, Side::Down) && !same_way(&cx.w, above, toward);
    let yaw = if one_chain {
        cx.yaw
    } else {
        (cx.yaw / 90.0).round() * 90.0
    };
    let state = cx.w.with(cx.block()?, "rotation", &rotation(yaw + 180.0));
    let attached = if one_chain { "true" } else { "false" };
    Some(cx.w.with(state, "attached", attached))
}

/// Whether a wall sign can hang from the block beside it on `side`.
fn carries(w: &World<'_>, pos: Pos, facing: Side, side: Side) -> bool {
    let beside = w.get(side.from(pos));
    if w.tagged(beside, "wall_hanging_signs") {
        look::same_axis(look::parse(w.prop(beside, "facing")), facing)
    } else {
        w.sturdy_at(pos, side)
    }
}

/// The wall sign across the first side that the player looks at which has something to carry
/// it, and is not the axis of the clicked side.
fn wall(cx: &Place<'_>) -> Option<State> {
    let block = cx.state_of(cx.blocks.get(1)?, cx.pos)?;
    let facing = cx
        .nearest()
        .into_iter()
        .filter(|s| !look::vertical(*s) && !look::same_axis(*s, cx.face))
        .map(Side::opposite)
        .find(|&f| {
            [look::clockwise(f), look::counter_clockwise(f)]
                .into_iter()
                .any(|side| carries(&cx.w, cx.pos, f, side))
        })?;
    Some(cx.w.with(block, "facing", look::name(facing)))
}

pub(crate) struct HangingSign;

impl Family for HangingSign {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let wall = wall(cx);
        cx.nearest()
            .into_iter()
            .filter(|s| *s != Side::Down)
            .filter_map(|side| if side == Side::Up { ceiling(cx) } else { wall })
            .find(|&s| self.survives(&cx.w, cx.pos, s))
            .map(|s| vec![(cx.pos, s)])
    }

    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
        if side == Side::Up && !self.survives(w, pos, state) {
            w.data.air
        } else {
            state
        }
    }

    fn survives(&self, w: &World<'_>, pos: Pos, state: State) -> bool {
        on_wall(w, state) || w.center_sturdy(w.get(Side::Up.from(pos)), Side::Down)
    }
}
