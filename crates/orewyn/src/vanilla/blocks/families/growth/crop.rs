//! Crops on farmland and the other plants that only grow older.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::Reaction;

use super::{Cx, Dice, Growth, off};
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::State;

/// What the block `ground` below a crop or beside that one gives it.
fn farmland(cx: Cx<'_>, ground: State) -> f32 {
    if !cx.w.tagged(ground, "grows_crops") {
        0.0
    } else if cx.number(ground, "moisture") > 0 {
        3.0
    } else {
        1.0
    }
}

/// More for farmland around, wet farmland most, halved when the same crop is planted in a block and
/// not in rows.
pub(super) fn growth_speed(cx: Cx<'_>) -> f32 {
    let below = Side::Down.from(cx.pos);
    let mut speed = 1.0;
    for dx in -1..=1 {
        for dz in -1..=1 {
            let ground = cx.at(off(below, dx, 0, dz));
            let mut gives = farmland(cx, ground);
            if dx != 0 || dz != 0 {
                gives /= 4.0;
            }
            speed += gives;
        }
    }
    let same = |dx, dz| cx.w.same_block(cx.at(off(cx.pos, dx, 0, dz)), cx.state);
    let in_row = same(-1, 0) || same(1, 0);
    let across = same(0, -1) || same(0, 1);
    let diagonal = || same(-1, -1) || same(1, -1) || same(1, 1) || same(-1, 1);
    if (in_row && across) || diagonal() {
        speed /= 2.0;
    }
    speed
}

/// Whether the roll of a crop with this growth speed succeeds.
pub(super) fn grows(cx: Cx<'_>, dice: &mut Dice<'_>) -> bool {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "vanilla's cast of a positive float"
    )]
    let bound = (25.0 / growth_speed(cx)) as u32 + 1;
    dice.one_in(bound)
}

/// The age at which a crop stops.
pub(super) fn max_age(cx: Cx<'_>) -> u32 {
    match cx.w.name(cx.state) {
        "minecraft:beetroots" => 3,
        "minecraft:torchflower_crop" => 2,
        _ => 7,
    }
}

fn crop_tick(cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
    let age = cx.number(cx.state, "age");
    if cx.brightness(cx.pos) < 9 || age >= max_age(cx) || !grows(cx, dice) {
        return Reaction::default();
    }
    cx.grow(vec![(cx.pos, aged(cx, age + 1))])
}

/// The crop at `age`; a torchflower turns into its flower.
pub(super) fn aged(cx: Cx<'_>, age: u32) -> State {
    if cx.w.name(cx.state) == "minecraft:torchflower_crop" && age == 2 {
        cx.default_of("minecraft:torchflower")
    } else {
        cx.set_number(cx.state, "age", age)
    }
}

/// The blocks of the pitcher crop whose lower half ticks, one age on, where it can get older.
pub(super) fn taller(cx: Cx<'_>) -> Option<Vec<(Pos, State)>> {
    let age = cx.number(cx.state, "age") + 1;
    let above = Side::Up.from(cx.pos);
    let room = age < 3 || cx.empty(above) || cx.w.same_block(cx.at(above), cx.state);
    if age > 4 || cx.brightness(cx.pos) < 8 || !room {
        return None;
    }
    let lower = cx.set_number(cx.state, "age", age);
    let mut blocks = vec![(cx.pos, lower)];
    if age >= 3 {
        blocks.push((above, cx.w.with(lower, "half", "upper")));
    }
    Some(blocks)
}

/// Wheat, carrots and potatoes.
pub(crate) struct Crop;

impl Growth for Crop {
    fn ticks(&self, w: &World<'_>, state: State) -> bool {
        w.prop(state, "age") != "7"
    }

    fn random(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        crop_tick(cx, dice)
    }
}

/// Beetroot and torchflowers skip one tick in three.
pub(crate) struct Slow;

impl Growth for Slow {
    fn ticks(&self, w: &World<'_>, state: State) -> bool {
        w.name(state) != "minecraft:beetroots" || w.prop(state, "age") != "3"
    }

    fn random(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        if dice.one_in(3) {
            return Reaction::default();
        }
        crop_tick(cx, dice)
    }
}

/// A pitcher crop is two blocks tall from age 3.
pub(crate) struct Pitcher;

impl Growth for Pitcher {
    fn ticks(&self, w: &World<'_>, state: State) -> bool {
        w.prop(state, "half") == "lower" && w.prop(state, "age") != "4"
    }

    fn random(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        if !grows(cx, dice) {
            return Reaction::default();
        }
        taller(cx).map_or_else(Reaction::default, |blocks| cx.grow(blocks))
    }
}

/// One step older with one chance in `bound`.
fn older(cx: Cx<'_>, dice: &mut Dice<'_>, max: u32, bound: u32) -> Reaction {
    let age = cx.number(cx.state, "age");
    if age >= max || !dice.one_in(bound) {
        return Reaction::default();
    }
    cx.grow(vec![(cx.pos, cx.set_number(cx.state, "age", age + 1))])
}

pub(crate) struct NetherWart;

impl Growth for NetherWart {
    fn ticks(&self, w: &World<'_>, state: State) -> bool {
        w.prop(state, "age") != "3"
    }

    fn random(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        older(cx, dice, 3, 10)
    }
}

pub(crate) struct Cocoa;

impl Growth for Cocoa {
    fn ticks(&self, w: &World<'_>, state: State) -> bool {
        w.prop(state, "age") != "2"
    }

    fn random(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        older(cx, dice, 2, 5)
    }
}

pub(crate) struct SweetBerry;

impl Growth for SweetBerry {
    fn ticks(&self, w: &World<'_>, state: State) -> bool {
        w.prop(state, "age") != "3"
    }

    fn random(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        if cx.brightness(Side::Up.from(cx.pos)) < 9 {
            return Reaction::default();
        }
        older(cx, dice, 3, 5)
    }
}
