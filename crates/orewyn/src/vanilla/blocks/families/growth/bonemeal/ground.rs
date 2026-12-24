//! Bone meal on the blocks that spread plants around themselves.

use orewyn_shared::world::behaviour::Side;
use orewyn_shared::world::ticks::Reaction;

use super::featured;
use crate::vanilla::blocks::families::growth::tree::plot;
use crate::vanilla::blocks::families::growth::{Cx, Dice, off};
use crate::vanilla::worldgen::features::place_placed;
use crate::vanilla::worldgen::random::RandomSource;

/// The blocks that spread plants around themselves.
pub(super) fn ground(cx: Cx<'_>, dice: &mut Dice<'_>) -> Option<Reaction> {
    let above = Side::Up.from(cx.pos);
    let name = cx.w.name(cx.state);
    if !cx.empty(above) {
        return None;
    }
    match name {
        "minecraft:grass_block" => Some(meadow(cx, dice)),
        "minecraft:netherrack" => nylium(cx, dice),
        "minecraft:short_grass" | "minecraft:fern" => Some(tall(cx)),
        "minecraft:moss_block" => Some(featured(cx, dice, "moss_patch_bonemeal", above, &[])),
        "minecraft:pale_moss_block" => {
            Some(featured(cx, dice, "pale_moss_patch_bonemeal", above, &[]))
        }
        "minecraft:crimson_nylium" | "minecraft:warped_nylium" => {
            Some(featured(cx, dice, "nylium_bonemeal", above, &[]))
        }
        _ => None,
    }
}

/// Short grass and ferns grow to two blocks.
fn tall(cx: Cx<'_>) -> Reaction {
    let block = if cx.w.name(cx.state) == "minecraft:fern" {
        "minecraft:large_fern"
    } else {
        "minecraft:tall_grass"
    };
    let lower = cx.default_of(block);
    cx.grow(vec![
        (cx.pos, lower),
        (Side::Up.from(cx.pos), cx.w.with(lower, "half", "upper")),
    ])
}

/// Netherrack beside nylium turns into it.
fn nylium(cx: Cx<'_>, dice: &mut Dice<'_>) -> Option<Reaction> {
    let near = |block: &str| {
        (-1..=1).any(|dx| {
            (-1..=1).any(|dy| (-1..=1).any(|dz| cx.w.name(cx.at(off(cx.pos, dx, dy, dz))) == block))
        })
    };
    let (crimson, warped) = ("minecraft:crimson_nylium", "minecraft:warped_nylium");
    let block = match (near(crimson), near(warped)) {
        (true, true) => *dice.pick(&[&crimson, &warped])?,
        (true, false) => crimson,
        (false, true) => warped,
        (false, false) => return None,
    };
    Some(cx.grow(vec![(cx.pos, cx.default_of(block))]))
}

/// `GrassBlock.performBonemeal`: 128 short walks over grass, each ending in a tuft of grass.
fn meadow(cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
    let library = &cx.trees.0;
    let Ok(tuft) = library.placed("minecraft:grass_bonemeal") else {
        return Reaction::default();
    };
    let above = Side::Up.from(cx.pos);
    let seed = dice.0.next_u64().cast_signed();
    let grass = cx.default_of("minecraft:grass_block");
    let blocks = plot::run(cx, library, above, &[], seed, |ctx| {
        for attempt in 0..128 {
            let mut pos = above;
            let on_grass = (0..attempt / 16).all(|_| {
                let dx = ctx.random.next_int_bounded(3) - 1;
                let dy = (ctx.random.next_int_bounded(3) - 1) * ctx.random.next_int_bounded(3) / 2;
                pos = off(pos, dx, dy, ctx.random.next_int_bounded(3) - 1);
                let below = Side::Down.from(pos);
                let ground = ctx.region.get(below[0], below[1], below[2]);
                let here = ctx.region.get(pos[0], pos[1], pos[2]);
                cx.w.same_block(ground, grass)
                    && !cx.w.flag(
                        here,
                        crate::vanilla::worldgen::features::flag::FULL_COLLISION,
                    )
            });
            // ponytail: vanilla puts a flower of the biome at one place in eight; a provider
            // gets the biome only as an ID. Upgrade path: the biome's key in `BlockView`.
            let here = ctx.region.get(pos[0], pos[1], pos[2]);
            if on_grass
                && cx
                    .w
                    .flag(here, crate::vanilla::worldgen::features::flag::AIR)
            {
                place_placed(ctx, &tuft, pos, None);
            }
        }
        true
    });
    if blocks.is_empty() {
        Reaction::default()
    } else {
        cx.grow(blocks)
    }
}
