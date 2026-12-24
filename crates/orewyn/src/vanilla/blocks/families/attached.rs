//! Blocks that hold on to one side of a block: ladders, buttons, levers, lanterns, pressure
//! plates, rails, wire, repeaters and cocoa.

use crate::vanilla::worldgen::features::State;
use orewyn_shared::world::behaviour::{Pos, Side};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look;

/// Air when the block on `side` changed and the block cannot stay.
fn held(family: &dyn Family, w: &World<'_>, pos: Pos, state: State, changed: bool) -> State {
    if changed && !family.survives(w, pos, state) {
        w.data.air
    } else {
        state
    }
}

pub(crate) struct Ladder;

impl Family for Ladder {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let block = cx.block()?;
        cx.nearest()
            .into_iter()
            .filter(|s| !look::vertical(*s))
            .map(|s| cx.w.with(block, "facing", look::name(s.opposite())))
            .find(|s| self.survives(&cx.w, cx.pos, *s))
            .map(|s| vec![(cx.pos, s)])
    }

    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
        let behind = look::parse(w.prop(state, "facing")).opposite();
        held(self, w, pos, state, side == behind)
    }

    fn survives(&self, w: &World<'_>, pos: Pos, state: State) -> bool {
        w.sturdy_at(pos, look::parse(w.prop(state, "facing")).opposite())
    }
}

/// Buttons, levers and grindstones: on the floor, a wall or the ceiling.
pub(crate) struct OnFace;

fn holder(w: &World<'_>, state: State) -> Side {
    match w.prop(state, "face") {
        "floor" => Side::Down,
        "ceiling" => Side::Up,
        _ => look::parse(w.prop(state, "facing")).opposite(),
    }
}

impl Family for OnFace {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let block = cx.block()?;
        cx.nearest()
            .into_iter()
            .map(|side| {
                let (face, facing) = match side {
                    Side::Down => ("floor", cx.look()),
                    Side::Up => ("ceiling", cx.look()),
                    other => ("wall", other.opposite()),
                };
                let state = cx.w.with(block, "face", face);
                cx.w.with(state, "facing", look::name(facing))
            })
            .find(|s| self.survives(&cx.w, cx.pos, *s))
            .map(|s| vec![(cx.pos, s)])
    }

    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
        held(self, w, pos, state, side == holder(w, state))
    }

    fn survives(&self, w: &World<'_>, pos: Pos, state: State) -> bool {
        w.name(state) == "minecraft:grindstone" || w.sturdy_at(pos, holder(w, state))
    }
}

pub(crate) struct Lantern;

fn lantern_side(w: &World<'_>, state: State) -> Side {
    if w.prop(state, "hanging") == "true" {
        Side::Up
    } else {
        Side::Down
    }
}

impl Family for Lantern {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let block = cx.block()?;
        cx.nearest()
            .into_iter()
            .filter(|s| look::vertical(*s))
            .map(|s| {
                let hanging = if s == Side::Up { "true" } else { "false" };
                cx.w.with(block, "hanging", hanging)
            })
            .find(|s| self.survives(&cx.w, cx.pos, *s))
            .map(|s| vec![(cx.pos, s)])
    }

    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
        held(self, w, pos, state, side == lantern_side(w, state))
    }

    fn survives(&self, w: &World<'_>, pos: Pos, state: State) -> bool {
        let side = lantern_side(w, state);
        w.center_sturdy(w.get(side.from(pos)), side.opposite())
    }
}

/// Pressure plates and redstone wire lie on top of a block.
pub(crate) struct OnTop;

impl Family for OnTop {
    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
        held(self, w, pos, state, side == Side::Down)
    }

    fn survives(&self, w: &World<'_>, pos: Pos, _: State) -> bool {
        let below = w.get(Side::Down.from(pos));
        w.sturdy(below, Side::Up) || w.is(below, "FenceBlock") || w.is(below, "HopperBlock")
    }
}

/// Repeaters and comparators: on top of a block, facing the player.
pub(crate) struct Diode;

impl Family for Diode {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let facing = look::name(cx.look().opposite());
        Some(vec![(cx.pos, cx.w.with(cx.block()?, "facing", facing))])
    }

    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
        held(self, w, pos, state, side == Side::Down)
    }

    fn survives(&self, w: &World<'_>, pos: Pos, _: State) -> bool {
        w.sturdy_at(pos, Side::Down)
    }
}

/// A rail runs the way the player faces; `vanilla:redstone` then joins it to the rails around.
///
/// `ponytail:` with redstone off, rails keep that straight shape. Upgrade path: move the shape
/// solver of `vanilla::redstone` to `orewyn-shared` and call it here too.
pub(crate) struct Rail;

impl Family for Rail {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let shape = match cx.look() {
            Side::East | Side::West => "east_west",
            _ => "north_south",
        };
        Some(vec![(cx.pos, cx.w.with(cx.block()?, "shape", shape))])
    }

    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
        held(self, w, pos, state, side == Side::Down)
    }

    fn survives(&self, w: &World<'_>, pos: Pos, _: State) -> bool {
        w.sturdy_at(pos, Side::Down)
    }
}

/// Cocoa grows on the side of a jungle log.
pub(crate) struct Cocoa;

impl Family for Cocoa {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let block = cx.block()?;
        cx.nearest()
            .into_iter()
            .filter(|s| !look::vertical(*s))
            .map(|s| cx.w.with(block, "facing", look::name(s)))
            .find(|s| self.survives(&cx.w, cx.pos, *s))
            .map(|s| vec![(cx.pos, s)])
    }

    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
        let toward = look::parse(w.prop(state, "facing"));
        held(self, w, pos, state, side == toward)
    }

    fn survives(&self, w: &World<'_>, pos: Pos, state: State) -> bool {
        let toward = look::parse(w.prop(state, "facing"));
        w.tagged(w.get(toward.from(pos)), "supports_cocoa")
    }
}
