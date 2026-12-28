//! Bone meal on the plants with a head and a stem: dripleaf, hanging moss, and the topper of
//! pale moss carpet.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::Reaction;

use crate::vanilla::blocks::families::growth::{Cx, Dice};
use crate::vanilla::blocks::look::{self, HORIZONTAL};
use crate::vanilla::worldgen::features::{State, flag};

/// The most blocks of one plant that a walk goes over.
const TALLEST: u32 = 64;

pub(super) fn hanging(cx: Cx<'_>, dice: &mut Dice<'_>) -> Option<Reaction> {
    match cx.w.name(cx.state) {
        "minecraft:pale_hanging_moss" => moss(cx),
        "minecraft:big_dripleaf" => dripleaf(cx, cx.pos),
        "minecraft:big_dripleaf_stem" => {
            let mut top = cx.pos;
            for _ in 0..TALLEST {
                if !cx.w.same_block(cx.at(top), cx.state) {
                    break;
                }
                top = Side::Up.from(top);
            }
            (cx.w.name(cx.at(top)) == "minecraft:big_dripleaf")
                .then(|| dripleaf(cx, top))
                .flatten()
        }
        "minecraft:small_dripleaf" => small(cx, dice),
        "minecraft:pale_moss_carpet" => topper(cx),
        _ => None,
    }
}

fn moss(cx: Cx<'_>) -> Option<Reaction> {
    let mut tip = cx.pos;
    for _ in 0..TALLEST {
        if !cx.w.same_block(cx.at(Side::Down.from(tip)), cx.state) {
            break;
        }
        tip = Side::Down.from(tip);
    }
    let below = Side::Down.from(tip);
    let new = cx.w.with(cx.state, "tip", "true");
    let old = cx.w.with(cx.state, "tip", "false");
    cx.empty(below)
        .then(|| cx.grow(vec![(below, new), (tip, old)]))
}

/// Whether a dripleaf can grow into the block.
fn room(cx: Cx<'_>, pos: Pos) -> bool {
    cx.w.view.state(pos).is_some_and(|s| {
        cx.w.flag(s, flag::AIR)
            || matches!(cx.w.name(s), "minecraft:water" | "minecraft:small_dripleaf")
    })
}

/// A head or stem of big dripleaf in place of what is at `pos`.
fn part(cx: Cx<'_>, block: &str, pos: Pos, facing: &str) -> State {
    let state = cx.w.with(cx.default_of(block), "facing", facing);
    let wet = cx.w.water_source(pos) || cx.w.prop(cx.at(pos), "waterlogged") == "true";
    cx.w.with_bool(state, "waterlogged", wet)
}

/// One more block of stem, with the leaf above.
fn dripleaf(cx: Cx<'_>, head: Pos) -> Option<Reaction> {
    let above = Side::Up.from(head);
    let facing = cx.w.prop(cx.at(head), "facing");
    room(cx, above).then(|| {
        let stem = part(cx, "minecraft:big_dripleaf_stem", head, facing);
        let leaf = part(cx, "minecraft:big_dripleaf", above, facing);
        cx.grow(vec![(head, stem), (above, leaf)])
    })
}

/// A small dripleaf becomes a big one of 2 to 5 blocks.
fn small(cx: Cx<'_>, dice: &mut Dice<'_>) -> Option<Reaction> {
    let lower = if cx.w.prop(cx.state, "half") == "upper" {
        Side::Down.from(cx.pos)
    } else {
        cx.pos
    };
    if !cx.w.same_block(cx.at(lower), cx.state) {
        return None;
    }
    let facing = cx.w.prop(cx.at(lower), "facing");
    let want = 2 + dice.below(4);
    let mut column = vec![lower];
    let mut next = Side::Up.from(lower);
    while column.len() < want as usize && room(cx, next) {
        column.push(next);
        next = Side::Up.from(next);
    }
    let last = column.len() - 1;
    let blocks = column
        .into_iter()
        .enumerate()
        .map(|(i, pos)| {
            let block = if i == last {
                "minecraft:big_dripleaf"
            } else {
                "minecraft:big_dripleaf_stem"
            };
            (pos, part(cx, block, pos, facing))
        })
        .collect();
    Some(cx.grow(blocks))
}

/// Pale moss carpet creeps up the walls beside it.
fn topper(cx: Cx<'_>) -> Option<Reaction> {
    let above = Side::Up.from(cx.pos);
    if cx.w.prop(cx.state, "bottom") != "true" || !cx.empty(above) {
        return None;
    }
    let mut upper = cx.w.with(cx.state, "bottom", "false");
    let mut lower = cx.state;
    let mut faces = 0;
    for side in HORIZONTAL {
        let key = look::name(side);
        let climbs = cx.w.sturdy_at(above, side);
        upper = cx.w.with(upper, key, if climbs { "low" } else { "none" });
        if cx.w.sturdy_at(cx.pos, side) {
            lower = cx.w.with(lower, key, if climbs { "tall" } else { "low" });
        }
        faces += u32::from(climbs);
    }
    (faces > 0).then(|| cx.grow(vec![(cx.pos, lower), (above, upper)]))
}
