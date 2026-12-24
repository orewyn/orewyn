//! Bamboo: a shoot turns into a stalk that grows up to 16 blocks, with leaves at the top.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::Reaction;

use super::{Cx, Dice, Growth, destroyed};
use crate::vanilla::blocks::families::plants::bamboo_stands;
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::State;

const BAMBOO: &str = "minecraft:bamboo";

pub(crate) struct Shoot;

impl Growth for Shoot {
    fn random(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        let above = Side::Up.from(cx.pos);
        if !dice.one_in(3) || !cx.empty(above) || cx.brightness(above) < 9 {
            return Reaction::default();
        }
        let stalk = cx.w.with(cx.default_of(BAMBOO), "leaves", "small");
        cx.grow(vec![(above, stalk)])
    }
}

pub(crate) struct Stalk;

impl Growth for Stalk {
    fn ticks(&self, w: &World<'_>, state: State) -> bool {
        w.prop(state, "stage") == "0"
    }

    fn random(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        let above = Side::Up.from(cx.pos);
        if !dice.one_in(3) || !cx.empty(above) || cx.brightness(above) < 9 {
            return Reaction::default();
        }
        let height = cx.run(Side::Down, 16) + 1;
        if height >= 16 {
            return Reaction::default();
        }
        grow(cx, dice, height)
    }

    fn wants_tick(&self, cx: Cx<'_>) -> Option<u32> {
        (!bamboo_stands(&cx.w, cx.pos)).then_some(1)
    }

    fn scheduled(&self, cx: Cx<'_>, _: &mut Dice<'_>) -> Reaction {
        if bamboo_stands(&cx.w, cx.pos) {
            Reaction::default()
        } else {
            destroyed(cx)
        }
    }
}

/// `growBamboo`: a new top, and the leaves move up with it.
pub(super) fn grow(cx: Cx<'_>, dice: &mut Dice<'_>, height: u32) -> Reaction {
    let one: Pos = Side::Down.from(cx.pos);
    let two = Side::Down.from(one);
    let below = cx.at(one);
    let two_below = cx.at(two);
    let is_bamboo = |s: State| cx.w.name(s) == BAMBOO;
    let mut moved = Vec::new();
    let leaves = if !is_bamboo(below) || cx.w.prop(below, "leaves") == "none" {
        "small"
    } else {
        if is_bamboo(two_below) {
            moved.push((one, cx.w.with(below, "leaves", "small")));
            moved.push((two, cx.w.with(two_below, "leaves", "none")));
        }
        "large"
    };
    let thick = cx.w.prop(cx.state, "age") == "1" || is_bamboo(two_below);
    let done = (height >= 11 && dice.chance(0.25)) || height == 15;
    let mut top = cx.default_of(BAMBOO);
    top = cx.w.with(top, "age", if thick { "1" } else { "0" });
    top = cx.w.with(top, "leaves", leaves);
    top = cx.w.with(top, "stage", if done { "1" } else { "0" });
    let mut blocks = vec![(Side::Up.from(cx.pos), top)];
    blocks.extend(moved);
    cx.grow(blocks)
}
