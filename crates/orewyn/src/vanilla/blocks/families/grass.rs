//! Grass, mycelium and podzol turn snowy under snow.

use crate::vanilla::worldgen::features::State;
use orewyn_shared::world::behaviour::{Pos, Side};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;

pub(crate) struct Snowy;

fn snowy(w: &World<'_>, above: State) -> &'static str {
    if w.tagged(above, "snow") {
        "true"
    } else {
        "false"
    }
}

impl Family for Snowy {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let above = cx.w.get(Side::Up.from(cx.pos));
        let state = cx.w.with(cx.block()?, "snowy", snowy(&cx.w, above));
        Some(vec![(cx.pos, state)])
    }

    fn update(&self, w: &World<'_>, _: Pos, state: State, side: Side, neighbour: State) -> State {
        if side == Side::Up {
            w.with(state, "snowy", snowy(w, neighbour))
        } else {
            state
        }
    }
}
