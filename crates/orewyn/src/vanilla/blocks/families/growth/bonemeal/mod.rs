//! Bone meal on a plant (`performBonemeal` of the 26.4.1 classes). A use that vanilla accepts
//! costs the bone meal even when its roll fails.

mod crops;
mod decor;
mod ground;
mod growing;
mod hanging;
mod lichen;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::ticks::Reaction;

use super::tree::plot;
use super::{Cx, Dice, tree};
use crate::vanilla::worldgen::features::pos::Pos as FeaturePos;
use crops::{crops, pitcher, stems};
use decor::decor;
use ground::ground;
use growing::{growing, shoot, stalk};
use hanging::hanging;
use lichen::lichen;

/// What bone meal does to the block; `None` where it does nothing and is kept.
pub(crate) fn bonemeal(cx: Cx<'_>, dice: &mut Dice<'_>) -> Option<Reaction> {
    let is = |class| cx.w.is(cx.state, class);
    let name = cx.w.name(cx.state);
    if is("PitcherCropBlock") {
        pitcher(cx)
    } else if is("CropBlock") {
        crops(cx, dice)
    } else if is("StemBlock") {
        stems(cx, dice)
    } else if is("CocoaBlock") {
        older(cx, "age", 2)
    } else if is("SweetBerryBushBlock") {
        older(cx, "age", 3)
    } else if is("MangrovePropaguleBlock") && cx.w.prop(cx.state, "hanging") == "true" {
        older(cx, "age", 4)
    } else if is("SaplingBlock") {
        Some(rolled(dice, 0.45, |dice| tree::advance(cx, dice)))
    } else if is("GrowingPlantBlock") {
        growing(cx, dice)
    } else if is("BambooSaplingBlock") {
        shoot(cx)
    } else if is("BambooStalkBlock") {
        stalk(cx, dice)
    } else if is("AzaleaBlock") {
        Some(rolled(dice, 0.45, |dice| {
            featured(cx, dice, "azalea_tree", cx.pos, &[cx.pos])
        }))
    } else if is("MushroomBlock") {
        let huge = format!("huge_{}", name.trim_start_matches("minecraft:"));
        Some(rolled(dice, 0.4, |dice| {
            featured(cx, dice, &huge, cx.pos, &[cx.pos])
        }))
    } else if is("GlowLichenBlock") {
        lichen(cx, dice)
    } else {
        ground(cx, dice)
            .or_else(|| decor(cx, dice))
            .or_else(|| hanging(cx, dice))
    }
}

/// `generateTree`: the tree or huge mushroom of the plant at once, with no roll and no light.
pub(crate) fn tree_now(cx: Cx<'_>, dice: &mut Dice<'_>) -> Option<Reaction> {
    let is = |class| cx.w.is(cx.state, class);
    let hanging = is("MangrovePropaguleBlock") && cx.w.prop(cx.state, "hanging") == "true";
    let feature = if is("AzaleaBlock") {
        "azalea_tree".to_owned()
    } else if is("MushroomBlock") {
        format!(
            "huge_{}",
            cx.w.name(cx.state).trim_start_matches("minecraft:")
        )
    } else {
        return (is("SaplingBlock") && !hanging).then(|| tree::grow(cx, dice));
    };
    Some(featured(cx, dice, &feature, cx.pos, &[cx.pos]))
}

fn rolled(
    dice: &mut Dice<'_>,
    chance: f32,
    then: impl FnOnce(&mut Dice<'_>) -> Reaction,
) -> Reaction {
    if dice.chance(chance) {
        then(dice)
    } else {
        Reaction::default()
    }
}

fn older(cx: Cx<'_>, key: &str, max: u32) -> Option<Reaction> {
    let age = cx.number(cx.state, key);
    (age < max).then(|| cx.grow(vec![(cx.pos, cx.set_number(cx.state, key, age + 1))]))
}

/// Two to five stages.
fn stages(dice: &mut Dice<'_>) -> u32 {
    2 + dice.below(4)
}

fn featured(
    cx: Cx<'_>,
    dice: &mut Dice<'_>,
    name: &str,
    origin: FeaturePos,
    cleared: &[Pos],
) -> Reaction {
    let seed = dice.0.next_u64().cast_signed();
    let blocks = plot::feature(cx, &cx.trees.0, name, origin, cleared, seed);
    if blocks.is_empty() {
        Reaction::default()
    } else {
        cx.grow(blocks)
    }
}
