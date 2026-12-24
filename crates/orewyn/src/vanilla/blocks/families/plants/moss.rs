//! Pale hanging moss and the pale moss carpet.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use super::{breaks_soon, broken};
use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::State;

const SIDES: [(Side, &str); 4] = [
    (Side::North, "north"),
    (Side::East, "east"),
    (Side::South, "south"),
    (Side::West, "west"),
];

pub(crate) struct HangingMoss;

impl HangingMoss {
    fn holds(w: &World<'_>, pos: Pos) -> bool {
        let above = w.get(Side::Up.from(pos));
        w.name(above) == "minecraft:pale_hanging_moss" || w.sturdy(above, Side::Down)
    }
}

impl Family for HangingMoss {
    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, neighbour: State) -> State {
        if side != Side::Down || !Self::holds(w, pos) {
            return state;
        }
        let tip = !w.same_block(neighbour, state);
        w.with(state, "tip", if tip { "true" } else { "false" })
    }

    fn survives(&self, w: &World<'_>, pos: Pos, _: State) -> bool {
        Self::holds(w, pos)
    }

    fn breaks_unsupported(&self) -> bool {
        false
    }

    fn tick_after_update(&self, w: &World<'_>, pos: Pos, _: State) -> Option<(u32, TickPriority)> {
        breaks_soon(Self::holds(w, pos))
    }

    fn scheduled_tick(&self, w: &World<'_>, pos: Pos, _: State, _: &mut TickRandom) -> Reaction {
        broken(Self::holds(w, pos), pos)
    }
}

/// A carpet on the floor climbs the walls beside it, up to a block higher.
pub(crate) struct MossCarpet;

fn carpet(w: &World<'_>, state: State) -> bool {
    w.name(state) == "minecraft:pale_moss_carpet"
}

fn bottom(w: &World<'_>, state: State) -> bool {
    w.prop(state, "bottom") == "true"
}

/// The sides that the carpet at `pos` climbs, with the walls around it (`getUpdatedState`).
fn climbed(w: &World<'_>, pos: Pos, state: State, force: bool) -> State {
    let base = force || bottom(w, state);
    let above = w.get(Side::Up.from(pos));
    let below = w.get(Side::Down.from(pos));
    let mut next = state;
    for (side, key) in SIDES {
        let wall = w.sturdy(w.get(side.from(pos)), side.opposite());
        let mut shape = match w.prop(state, key) {
            _ if !wall => "none",
            _ if base => "low",
            kept => kept,
        };
        if shape == "low" {
            let topped = carpet(w, above) && !bottom(w, above) && w.prop(above, key) != "none";
            if topped {
                shape = "tall";
            }
            if !bottom(w, state) && carpet(w, below) && w.prop(below, key) == "none" {
                shape = "none";
            }
        }
        next = w.with(next, key, shape);
    }
    next
}

fn climbs(w: &World<'_>, state: State) -> bool {
    SIDES.iter().any(|(_, key)| w.prop(state, key) != "none")
}

fn holds(w: &World<'_>, pos: Pos, state: State) -> bool {
    let below = w.get(Side::Down.from(pos));
    if bottom(w, state) {
        below != w.data.air
    } else {
        carpet(w, below) && bottom(w, below)
    }
}

impl Family for MossCarpet {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let w = &cx.w;
        let floor = climbed(w, cx.pos, cx.block()?, true);
        let mut blocks = vec![(cx.pos, floor)];
        let above = Side::Up.from(cx.pos);
        if cx.free(above) {
            let topper = climbed(w, above, w.with(cx.block()?, "bottom", "false"), true);
            if climbs(w, topper) {
                blocks.push((above, topper));
            }
        }
        Some(blocks)
    }

    fn update(&self, w: &World<'_>, pos: Pos, state: State, _: Side, _: State) -> State {
        if !holds(w, pos, state) {
            return w.data.air;
        }
        let next = climbed(w, pos, state, false);
        if bottom(w, next) || climbs(w, next) {
            next
        } else {
            w.data.air
        }
    }

    fn survives(&self, w: &World<'_>, pos: Pos, state: State) -> bool {
        holds(w, pos, state)
    }
}
