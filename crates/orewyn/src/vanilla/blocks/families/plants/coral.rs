//! Coral: plants and fans need a floor or a wall.

use orewyn_shared::world::behaviour::{Pos, Side};

use crate::vanilla::blocks::families::torch;
use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::State;

pub(crate) struct Coral;

fn fan(w: &World<'_>, state: State) -> bool {
    w.is(state, "BaseCoralFanBlock")
}

impl Family for Coral {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        if fan(&cx.w, cx.state_of(cx.blocks.first()?, cx.pos)?) {
            return torch::CoralFan.place(cx);
        }
        Some(vec![(cx.pos, cx.block()?)])
    }

    fn survives(&self, w: &World<'_>, pos: Pos, state: State) -> bool {
        if w.is(state, "CoralBlock") {
            true
        } else if fan(w, state) {
            torch::CoralFan.survives(w, pos, state)
        } else {
            w.sturdy(w.get(Side::Down.from(pos)), Side::Up)
        }
    }
}
