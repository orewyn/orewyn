//! Bone meal on the plants that are there to be seen: dripleaf, moss, dry grass, the sea
//! plants and the rest.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::Reaction;

use super::{featured, rolled};
use crate::vanilla::blocks::families::growth::{Cx, Dice, HORIZONTAL, off};
use crate::vanilla::worldgen::features::State;

/// What bone meal does to one of these blocks; `None` where it does nothing and is kept.
///
/// ponytail: a tall flower and a full flower bed drop an item in vanilla, and dropped items
/// are not built, so they keep the bone meal.
pub(super) fn decor(cx: Cx<'_>, dice: &mut Dice<'_>) -> Option<Reaction> {
    let name = cx.w.name(cx.state);
    let below = Side::Down.from(cx.pos);
    match name {
        "minecraft:bush" | "minecraft:firefly_bush" => beside(cx, dice, cx.state),
        "minecraft:tall_dry_grass" => beside(cx, dice, cx.default_of("minecraft:short_dry_grass")),
        "minecraft:short_dry_grass" => {
            Some(cx.grow(vec![(cx.pos, cx.default_of("minecraft:tall_dry_grass"))]))
        }
        "minecraft:crimson_fungus" | "minecraft:warped_fungus" => fungus(cx, dice),
        "minecraft:rooted_dirt" => cx
            .empty(below)
            .then(|| cx.grow(vec![(below, cx.default_of("minecraft:hanging_roots"))])),
        "minecraft:mangrove_leaves" => cx.empty(below).then(|| propagule(cx, below)),
        "minecraft:seagrass" => seagrass(cx),
        "minecraft:sea_pickle" => pickles(cx, dice),
        "minecraft:shelf_mushroom" => aged(cx, "age", 1),
        "minecraft:pink_petals" | "minecraft:wildflowers" => petals(cx),
        _ => None,
    }
}

fn aged(cx: Cx<'_>, key: &str, max: u32) -> Option<Reaction> {
    let now = cx.number(cx.state, key);
    (now < max).then(|| cx.grow(vec![(cx.pos, cx.set_number(cx.state, key, now + 1))]))
}

/// One flower more in the block; a full block drops one instead.
fn petals(cx: Cx<'_>) -> Option<Reaction> {
    aged(cx, "flower_amount", 4).or_else(|| {
        let item = cx.w.name(cx.state).to_owned();
        Some(Reaction {
            spills: vec![(cx.pos, item)],
            ..Reaction::default()
        })
    })
}

/// A copy on one of the free horizontal neighbours.
fn beside(cx: Cx<'_>, dice: &mut Dice<'_>, state: State) -> Option<Reaction> {
    let free: Vec<Pos> = HORIZONTAL
        .iter()
        .map(|side| side.from(cx.pos))
        .filter(|pos| cx.empty(*pos) && cx.survives(*pos, state))
        .collect();
    dice.pick(&free).map(|pos| cx.grow(vec![(pos, state)]))
}

fn fungus(cx: Cx<'_>, dice: &mut Dice<'_>) -> Option<Reaction> {
    let color = if cx.w.name(cx.state) == "minecraft:crimson_fungus" {
        "crimson"
    } else {
        "warped"
    };
    let nylium = format!("minecraft:{color}_nylium");
    let below = cx.at(Side::Down.from(cx.pos));
    (cx.w.name(below) == nylium).then(|| {
        rolled(dice, 0.4, |dice| {
            let tree = format!("{color}_fungus_planted");
            featured(cx, dice, &tree, cx.pos, &[cx.pos])
        })
    })
}

fn propagule(cx: Cx<'_>, pos: Pos) -> Reaction {
    let new = cx.default_of("minecraft:mangrove_propagule");
    let hanging = cx.w.with(new, "hanging", "true");
    cx.grow(vec![(pos, cx.set_number(hanging, "age", 0))])
}

/// Seagrass in two blocks of water grows tall.
fn seagrass(cx: Cx<'_>) -> Option<Reaction> {
    let above = Side::Up.from(cx.pos);
    if cx.w.name(cx.at(above)) != "minecraft:water" {
        return None;
    }
    let lower = cx.default_of("minecraft:tall_seagrass");
    let upper = cx.w.with(lower, "half", "upper");
    Some(cx.grow(vec![(cx.pos, lower), (above, upper)]))
}

/// A colony on coral fills up and seeds the water around it.
fn pickles(cx: Cx<'_>, dice: &mut Dice<'_>) -> Option<Reaction> {
    let on_coral = |pos| cx.w.tagged(cx.at(Side::Down.from(pos)), "coral_blocks");
    if cx.w.prop(cx.state, "waterlogged") != "true" || !on_coral(cx.pos) {
        return None;
    }
    let mut blocks = vec![(cx.pos, cx.set_number(cx.state, "pickles", 4))];
    let new = cx.default_of("minecraft:sea_pickle");
    // Five rows of 1, 3, 5, 3 and 1 blocks.
    for (row, width) in [1_i32, 3, 5, 3, 1].into_iter().enumerate() {
        let x = i32::try_from(row).unwrap_or(0) - 2;
        for z in -(width / 2)..=width / 2 {
            for y in [-1, 0] {
                let pos = off(cx.pos, x, y, z);
                let water = cx.w.name(cx.at(pos)) == "minecraft:water";
                if pos != cx.pos && dice.one_in(6) && water && on_coral(pos) {
                    blocks.push((pos, cx.set_number(new, "pickles", 1 + dice.below(4))));
                }
            }
        }
    }
    Some(cx.grow(blocks))
}
