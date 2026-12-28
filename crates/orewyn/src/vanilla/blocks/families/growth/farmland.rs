//! Farmland gets wet near water and dries without it; farmland and paths under a solid block
//! turn back to dirt.

use orewyn_shared::world::behaviour::Side;
use orewyn_shared::world::ticks::Reaction;

use super::{Cx, Dice, Growth, off, set};
use crate::vanilla::worldgen::features::flag;

/// Whether water is within 4 blocks on the level of the farmland or one above.
fn near_water(cx: Cx<'_>) -> bool {
    (-4..=4).any(|dx| {
        (-4..=4).any(|dz| {
            (0..=1).any(|dy| {
                let state = cx.at(off(cx.pos, dx, dy, dz));
                cx.w.flag(state, flag::FLUID) && !cx.w.flag(state, flag::LAVA)
            })
        })
    })
}

/// Whether a solid block that the ground cannot carry sits on top.
fn covered(cx: Cx<'_>) -> bool {
    let above = cx.at(Side::Up.from(cx.pos));
    cx.w.flag(above, flag::SOLID)
}

fn dirt(cx: Cx<'_>) -> Reaction {
    cx.fade(cx.default_of("minecraft:dirt"))
}

pub(crate) struct Farmland;

impl Farmland {
    fn kept(cx: Cx<'_>) -> bool {
        cx.w.tagged(cx.at(Side::Up.from(cx.pos)), "maintains_farmland")
    }
}

impl Growth for Farmland {
    fn random(&self, cx: Cx<'_>, _: &mut Dice<'_>) -> Reaction {
        let moisture = cx.number(cx.state, "moisture");
        if near_water(cx) || cx.w.rains_at(Side::Up.from(cx.pos)) {
            if moisture == 7 {
                return Reaction::default();
            }
            return set(vec![(cx.pos, cx.set_number(cx.state, "moisture", 7))]);
        }
        if moisture > 0 {
            let drier = cx.set_number(cx.state, "moisture", moisture - 1);
            return set(vec![(cx.pos, drier)]);
        }
        if Self::kept(cx) {
            Reaction::default()
        } else {
            dirt(cx)
        }
    }

    fn wants_tick(&self, cx: Cx<'_>) -> Option<u32> {
        (covered(cx) && !Self::kept(cx)).then_some(1)
    }

    fn scheduled(&self, cx: Cx<'_>, _: &mut Dice<'_>) -> Reaction {
        if self.wants_tick(cx).is_some() {
            dirt(cx)
        } else {
            Reaction::default()
        }
    }
}

pub(crate) struct Path;

impl Growth for Path {
    fn ticks(&self, _: &crate::vanilla::blocks::level::World<'_>, _: u32) -> bool {
        false
    }

    fn wants_tick(&self, cx: Cx<'_>) -> Option<u32> {
        let gate = cx.w.is(cx.at(Side::Up.from(cx.pos)), "FenceGateBlock");
        (covered(cx) && !gate).then_some(1)
    }

    // twin: a path asks its own `wants_tick`, which is not the one of farmland
    fn scheduled(&self, cx: Cx<'_>, _: &mut Dice<'_>) -> Reaction {
        if self.wants_tick(cx).is_some() {
            dirt(cx)
        } else {
            Reaction::default()
        }
    }
}
