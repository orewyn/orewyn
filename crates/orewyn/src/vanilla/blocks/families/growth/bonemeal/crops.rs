//! Bone meal on the crops of a farm.

use orewyn_shared::world::behaviour::Side;
use orewyn_shared::world::ticks::Reaction;

use super::stages;
use crate::vanilla::blocks::families::growth::{Cx, Dice, Growth, crop, stem};

pub(super) fn crops(cx: Cx<'_>, dice: &mut Dice<'_>) -> Option<Reaction> {
    let (age, max) = (cx.number(cx.state, "age"), crop::max_age(cx));
    if age >= max {
        return None;
    }
    let step = match cx.w.name(cx.state) {
        "minecraft:torchflower_crop" => 1,
        "minecraft:beetroots" => stages(dice) / 3,
        _ => stages(dice),
    };
    let next = (age + step).min(max);
    Some(cx.grow(vec![(cx.pos, crop::aged(cx, next))]))
}

/// A stem that reaches its full age tries for a fruit at once.
pub(super) fn stems(cx: Cx<'_>, dice: &mut Dice<'_>) -> Option<Reaction> {
    let age = cx.number(cx.state, "age");
    if age >= 7 {
        return None;
    }
    let grown = Cx {
        state: cx.set_number(cx.state, "age", (age + stages(dice)).min(7)),
        ..cx
    };
    let mut out = cx.grow(vec![(cx.pos, grown.state)]);
    if cx.number(grown.state, "age") == 7 {
        out.changes.extend(stem::Stem.random(grown, dice).changes);
    }
    Some(out)
}

pub(super) fn pitcher(cx: Cx<'_>) -> Option<Reaction> {
    let pos = if cx.w.prop(cx.state, "half") == "upper" {
        Side::Down.from(cx.pos)
    } else {
        cx.pos
    };
    let lower = Cx {
        pos,
        state: cx.at(pos),
        ..cx
    };
    if !cx.w.same_block(lower.state, cx.state) || cx.w.prop(lower.state, "half") != "lower" {
        return None;
    }
    crop::taller(lower).map(|blocks| cx.grow(blocks))
}
