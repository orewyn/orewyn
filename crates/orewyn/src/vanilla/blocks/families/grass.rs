//! Grass, mycelium and podzol turn snowy under snow.

use crate::vanilla::worldgen::features::State;
use orewyn_shared::world::behaviour::{Pos, Side};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;

pub(crate) struct Snowy;

impl Family for Snowy {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let above = cx.w.get(Side::Up.from(cx.pos));
        let snowy = cx.w.tagged(above, "snow");
        let state = cx.w.with_bool(cx.block()?, "snowy", snowy);
        Some(vec![(cx.pos, state)])
    }

    fn update(&self, w: &World<'_>, _: Pos, state: State, side: Side, neighbour: State) -> State {
        if side == Side::Up {
            w.with_bool(state, "snowy", w.tagged(neighbour, "snow"))
        } else {
            state
        }
    }
}
