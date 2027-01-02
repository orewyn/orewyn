//! Bamboo stalks and shoots: where they stand, and how a stalk takes the age above it.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use super::name_at;
use crate::vanilla::blocks::families::by_tick::breaks_when_unheld;
use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::State;

const BAMBOO: &str = "minecraft:bamboo";
const SAPLING: &str = "minecraft:bamboo_sapling";

/// Whether the block below `pos` holds bamboo.
pub(crate) fn supported(w: &World<'_>, pos: Pos) -> bool {
    w.tagged(w.get(Side::Down.from(pos)), "supports_bamboo")
}

pub(crate) struct Stalk;

impl Family for Stalk {
    breaks_when_unheld!();

    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let w = &cx.w;
        if w.water_source(cx.pos) || !supported(w, cx.pos) {
            return None;
        }
        let below = w.get(Side::Down.from(cx.pos));
        let above = w.get(Side::Up.from(cx.pos));
        let item = cx.block()?;
        let aged = |other| {
            let older = w.prop(other, "age") != "0";
            w.with(item, "age", if older { "1" } else { "0" })
        };
        let state = if w.name(below) == SAPLING {
            item
        } else if w.name(below) == BAMBOO {
            aged(below)
        } else if w.name(above) == BAMBOO {
            aged(above)
        } else {
            w.data.states.default_state(SAPLING)?
        };
        Some(vec![(cx.pos, state)])
    }

    fn update(&self, w: &World<'_>, _: Pos, state: State, side: Side, neighbour: State) -> State {
        let older = w.prop(neighbour, "age") > w.prop(state, "age");
        if side == Side::Up && w.name(neighbour) == BAMBOO && older {
            w.with(state, "age", "1")
        } else {
            state
        }
    }

    /// An unsupported stalk breaks by the tick of its growth rules.
    fn survives(&self, w: &World<'_>, pos: Pos, _: State) -> bool {
        supported(w, pos)
    }
}

pub(crate) struct Sapling;

impl Family for Sapling {
    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
        let stalked = side == Side::Up && name_at(w, pos, Side::Up) == BAMBOO;
        match w.data.states.default_state(BAMBOO) {
            Some(bamboo) if stalked => bamboo,
            _ => state,
        }
    }

    fn survives(&self, w: &World<'_>, pos: Pos, _: State) -> bool {
        supported(w, pos)
    }
}
