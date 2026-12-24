//! Tall plants: a lower and an upper half.

use crate::vanilla::worldgen::features::{State, can_survive};
use orewyn_shared::world::behaviour::{Pos, Side};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;

pub(crate) struct Double;

impl Family for Double {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let above = Side::Up.from(cx.pos);
        if !cx.free(above) {
            return None;
        }
        // Only the small dripleaf has a facing: toward the player.
        let facing = crate::vanilla::blocks::look::name(cx.look().opposite());
        let faced = |state| cx.w.with(state, "facing", facing);
        let lower = faced(cx.w.with(cx.block()?, "half", "lower"));
        let upper = cx.state_of(cx.blocks.first()?, above)?;
        Some(vec![
            (cx.pos, lower),
            (above, faced(cx.w.with(upper, "half", "upper"))),
        ])
    }

    fn update(&self, w: &World<'_>, _: Pos, state: State, side: Side, neighbour: State) -> State {
        let lower = w.prop(state, "half") == "lower";
        let toward_other = side == if lower { Side::Up } else { Side::Down };
        let other_half =
            w.same_block(neighbour, state) && w.prop(neighbour, "half") != w.prop(state, "half");
        if toward_other && !other_half {
            w.data.air
        } else {
            state
        }
    }

    fn survives(&self, w: &World<'_>, pos: Pos, state: State) -> bool {
        // The upper half is checked by the shape update; while placed, the lower is not there.
        w.prop(state, "half") == "upper" || can_survive(w, state, pos)
    }
}
