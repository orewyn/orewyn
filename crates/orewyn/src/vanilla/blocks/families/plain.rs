//! Blocks with no family of their own. A block with a `facing` property turns: horizontal ones
//! face the player, six-way ones the reverse of the look.

use crate::vanilla::worldgen::features::State;
use orewyn_shared::world::behaviour::Pos;

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::look;

pub(crate) struct Plain;

impl Family for Plain {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let state = cx.block()?;
        let six = cx.w.with(state, "facing", "up") != cx.w.with(state, "facing", "down");
        let toward = if six {
            let [first, ..] = look::nearest(cx.yaw, cx.pitch);
            first.opposite()
        } else {
            cx.look().opposite()
        };
        Some(vec![(
            cx.pos,
            cx.w.with(state, "facing", look::name(toward)),
        )])
    }
}
