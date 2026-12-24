//! Slabs: bottom or top by where the click was, double when a second one is added.

use crate::vanilla::worldgen::features::State;
use orewyn_shared::world::behaviour::{Pos, Side};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::look;

pub(crate) struct Slab;

impl Family for Slab {
    fn merges(&self, cx: &Place<'_>, there: State, clicked: bool) -> bool {
        let same = cx.blocks.first().is_some_and(|b| b == cx.w.name(there));
        let half = cx.w.prop(there, "type");
        if !same || half == "double" {
            return false;
        }
        if !clicked {
            return true;
        }
        let side = !look::vertical(cx.face);
        if half == "bottom" {
            cx.face == Side::Up || (side && cx.at[1] > 0.5)
        } else {
            cx.face == Side::Down || (side && cx.at[1] <= 0.5)
        }
    }

    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let there = cx.there();
        let state = if cx.blocks.first().is_some_and(|b| b == cx.w.name(there)) {
            let double = cx.w.with(there, "type", "double");
            cx.w.with(double, "waterlogged", "false")
        } else {
            let half = if cx.upper_half() { "top" } else { "bottom" };
            cx.w.with(cx.block()?, "type", half)
        };
        Some(vec![(cx.pos, state)])
    }
}
