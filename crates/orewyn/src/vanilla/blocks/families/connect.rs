//! Fences, panes and bars: a side connects to a block that it can hold on to.

use crate::vanilla::worldgen::features::State;
use orewyn_shared::world::behaviour::{Pos, Side};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look::{self, HORIZONTAL};

/// Vanilla's `isExceptionForConnection`: sturdy blocks that nothing connects to.
pub(crate) fn excluded(w: &World<'_>, state: State) -> bool {
    w.is(state, "LeavesBlock")
        || w.is(state, "ShulkerBoxBlock")
        || matches!(
            w.name(state),
            "minecraft:barrier"
                | "minecraft:carved_pumpkin"
                | "minecraft:jack_o_lantern"
                | "minecraft:melon"
                | "minecraft:pumpkin"
        )
}

/// Whether a fence gate on `side` runs across it, so that a post can join it.
pub(crate) fn gate_across(w: &World<'_>, state: State, side: Side) -> bool {
    w.is(state, "FenceGateBlock")
        && look::same_axis(look::parse(w.prop(state, "facing")), look::clockwise(side))
}

/// Sets each horizontal property of `state` from what stands on that side.
fn connect(cx: &Place<'_>, state: State, joins: impl Fn(&World<'_>, State, Side) -> bool) -> State {
    HORIZONTAL.iter().fold(state, |s, side| {
        let joined = joins(&cx.w, cx.w.get(side.from(cx.pos)), *side);
        cx.w.with(s, look::name(*side), if joined { "true" } else { "false" })
    })
}

fn fence_joins(w: &World<'_>, own: State, other: State, side: Side) -> bool {
    let wooden = |s: State| w.tagged(s, "wooden_fences");
    let fence = w.tagged(other, "fences") && wooden(other) == wooden(own);
    let held = !excluded(w, other) && w.sturdy(other, side.opposite());
    held || fence || gate_across(w, other, side)
}

fn pane_joins(w: &World<'_>, other: State, side: Side) -> bool {
    let held = !excluded(w, other) && w.sturdy(other, side.opposite());
    held || w.is(other, "IronBarsBlock") || w.tagged(other, "walls")
}

pub(crate) struct Fence;

impl Family for Fence {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let own = cx.block()?;
        let state = connect(cx, own, |w, other, side| fence_joins(w, own, other, side));
        Some(vec![(cx.pos, state)])
    }

    fn update(&self, w: &World<'_>, _: Pos, state: State, side: Side, neighbour: State) -> State {
        if look::vertical(side) {
            return state;
        }
        let joined = fence_joins(w, state, neighbour, side);
        w.with(
            state,
            look::name(side),
            if joined { "true" } else { "false" },
        )
    }
}

pub(crate) struct Pane;

impl Family for Pane {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        Some(vec![(cx.pos, connect(cx, cx.block()?, pane_joins))])
    }

    fn update(&self, w: &World<'_>, _: Pos, state: State, side: Side, neighbour: State) -> State {
        if look::vertical(side) {
            return state;
        }
        let joined = pane_joins(w, neighbour, side);
        w.with(
            state,
            look::name(side),
            if joined { "true" } else { "false" },
        )
    }
}
