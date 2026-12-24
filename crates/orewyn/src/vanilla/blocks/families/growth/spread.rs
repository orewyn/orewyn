//! Grass and mycelium spread and die without light, nylium dies without it, and mushrooms spread
//! in the dark.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::{Cause, Reaction};

use super::{Cx, Dice, Growth, off, set};
use crate::vanilla::worldgen::features::flag;

/// Whether light reaches the top of a block of `state` under `above`.
fn lit_from(cx: Cx<'_>, state: u32, above: u32) -> bool {
    cx.w.data.lets_light_in(state, above)
}

/// `canStayAlive`.
fn stays(cx: Cx<'_>, state: u32, pos: Pos) -> bool {
    let above = cx.at(Side::Up.from(pos));
    if cx.w.name(above) == "minecraft:snow" && cx.w.prop(above, "layers") == "1" {
        return true;
    }
    let full = cx.w.name(above) == "minecraft:water" && cx.w.prop(above, "level") == "0";
    !full && lit_from(cx, state, above)
}

/// Grass blocks and mycelium.
pub(crate) struct Grass;

impl Growth for Grass {
    fn random(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        let base = match cx.w.name(cx.state) {
            "minecraft:grass_block" | "minecraft:mycelium" | "minecraft:podzol" => "minecraft:dirt",
            _ => return Reaction::default(),
        };
        if !stays(cx, cx.state, cx.pos) {
            return set(vec![(cx.pos, cx.default_of(base))]);
        }
        let mut out = Reaction::default();
        if cx.daylight(Side::Up.from(cx.pos)) < 9 {
            return out;
        }
        let fresh = cx.default_of(cx.w.name(cx.state));
        for _ in 0..4 {
            let to = off(cx.pos, dice.around(1), dice.around(2) - 1, dice.around(1));
            let above = cx.at(Side::Up.from(to));
            let water = cx.w.flag(above, flag::FLUID) && !cx.w.flag(above, flag::LAVA);
            if cx.w.name(cx.at(to)) == base && stays(cx, fresh, to) && !water {
                let snowy = if cx.w.tagged(above, "snow") {
                    "true"
                } else {
                    "false"
                };
                let grass = cx.w.with(fresh, "snowy", snowy);
                out.changes
                    .push(cx.change(Cause::Spread, vec![(to, grass)]));
            }
        }
        out
    }
}

pub(crate) struct Nylium;

impl Growth for Nylium {
    fn random(&self, cx: Cx<'_>, _: &mut Dice<'_>) -> Reaction {
        if lit_from(cx, cx.state, cx.at(Side::Up.from(cx.pos))) {
            return Reaction::default();
        }
        set(vec![(cx.pos, cx.default_of("minecraft:netherrack"))])
    }
}

pub(crate) struct Mushroom;

/// At most 4 of the same mushroom, this one included, in the 9 by 3 by 9 blocks around it.
fn crowded(cx: Cx<'_>) -> bool {
    let mut found = 0;
    (-4..=4).any(|dx| {
        (-1..=1).any(|dy| {
            (-4..=4).any(|dz| {
                found += u32::from(cx.w.same_block(cx.at(off(cx.pos, dx, dy, dz)), cx.state));
                found > 4
            })
        })
    })
}

/// `canSpreadTo`: air, on something that carries it, in the dark unless the ground says so.
fn takes(cx: Cx<'_>, pos: Pos) -> bool {
    if !cx.empty(pos) {
        return false;
    }
    let below = cx.at(Side::Down.from(pos));
    if cx.w.tagged(below, "overrides_mushroom_light_requirement") {
        return true;
    }
    cx.brightness(pos) < 13 && cx.w.center_sturdy(below, Side::Up)
}

impl Growth for Mushroom {
    fn random(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        if !dice.one_in(25) || crowded(cx) {
            return Reaction::default();
        }
        let step = |from: Pos, dice: &mut Dice<'_>| {
            let dx = dice.around(1);
            let dy = i32::from(dice.one_in(2)) - i32::from(dice.one_in(2));
            off(from, dx, dy, dice.around(1))
        };
        let mut from = cx.pos;
        let mut to = step(from, dice);
        for _ in 0..4 {
            if takes(cx, to) {
                from = to;
            }
            to = step(from, dice);
        }
        if takes(cx, to) {
            cx.spread(vec![(to, cx.state)])
        } else {
            Reaction::default()
        }
    }
}
