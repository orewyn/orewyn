//! Campfires: they face the way who places them looks, and smoke high over a hay bale.

use orewyn_shared::world::behaviour::{Pos, Side};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look;
use crate::vanilla::worldgen::features::State;

pub(crate) struct Campfire;

fn signals(w: &World<'_>, state: State, below: State) -> State {
    let hay = w.name(below) == "minecraft:hay_block";
    w.with_bool(state, "signal_fire", hay)
}

impl Family for Campfire {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let state = cx.block()?;
        let dry = cx.w.prop(state, "waterlogged") != "true";
        let state = cx.w.with_bool(state, "lit", dry);
        let state = cx.w.with(state, "facing", look::name(cx.look()));
        let below = cx.w.get(Side::Down.from(cx.pos));
        Some(vec![(cx.pos, signals(&cx.w, state, below))])
    }

    fn update(&self, w: &World<'_>, _: Pos, state: State, side: Side, neighbour: State) -> State {
        if side == Side::Down {
            signals(w, state, neighbour)
        } else {
            state
        }
    }
}
