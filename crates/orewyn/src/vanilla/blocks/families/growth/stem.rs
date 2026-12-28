//! Pumpkin and melon stems, and the fruit beside them.

use orewyn_shared::world::behaviour::Side;
use orewyn_shared::world::ticks::Reaction;

use super::{Cx, Dice, Growth, crop};
use crate::vanilla::blocks::look::{self, HORIZONTAL};

pub(crate) struct Stem;

impl Growth for Stem {
    fn random(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        if cx.brightness(cx.pos) < 9 || !crop::grows(cx, dice) {
            return Reaction::default();
        }
        let age = cx.number(cx.state, "age");
        if age < 7 {
            return cx.grow(vec![(cx.pos, cx.set_number(cx.state, "age", age + 1))]);
        }
        fruit(cx, dice)
    }
}

/// A grown stem puts its fruit on one side and turns toward it.
fn fruit(cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
    let Some(side) = dice.pick(&HORIZONTAL) else {
        return Reaction::default();
    };
    // `minecraft:pumpkin_stem` grows `minecraft:pumpkin` and turns into
    // `minecraft:attached_pumpkin_stem`.
    let kind = cx.w.name(cx.state).trim_start_matches("minecraft:");
    let kind = kind.trim_end_matches("_stem");
    let place = side.from(cx.pos);
    let ground = cx.at(Side::Down.from(place));
    let supports = format!("supports_{kind}_stem_fruit");
    if !cx.empty(place) || !cx.w.tagged(ground, &supports) {
        return Reaction::default();
    }
    let attached = cx.default_of(&format!("minecraft:attached_{kind}_stem"));
    cx.grow(vec![
        (place, cx.default_of(&format!("minecraft:{kind}"))),
        (cx.pos, cx.w.with(attached, "facing", look::name(side))),
    ])
}
