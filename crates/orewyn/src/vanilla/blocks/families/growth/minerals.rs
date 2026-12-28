//! Budding amethyst grows buds, and buds grow into clusters.

use orewyn_shared::world::ticks::Reaction;

use super::{Cx, Dice, Growth};
use crate::vanilla::blocks::look::{self, ORDINAL};

pub(crate) struct BuddingAmethyst;

impl Growth for BuddingAmethyst {
    fn random(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        if !dice.one_in(5) {
            return Reaction::default();
        }
        let Some(side) = dice.pick(&ORDINAL) else {
            return Reaction::default();
        };
        let place = side.from(cx.pos);
        let there = cx.at(place);
        let water = cx.w.name(there) == "minecraft:water" && cx.w.prop(there, "level") == "0";
        let facing = cx.w.prop(there, "facing") == look::name(side);
        let next = match cx.w.name(there) {
            _ if cx.empty(place) || water => "minecraft:small_amethyst_bud",
            "minecraft:small_amethyst_bud" if facing => "minecraft:medium_amethyst_bud",
            "minecraft:medium_amethyst_bud" if facing => "minecraft:large_amethyst_bud",
            "minecraft:large_amethyst_bud" if facing => "minecraft:amethyst_cluster",
            _ => return Reaction::default(),
        };
        let wet = water || cx.w.prop(there, "waterlogged") == "true";
        let state = cx.w.with(cx.default_of(next), "facing", look::name(side));
        let state = cx.w.with_bool(state, "waterlogged", wet);
        cx.grow(vec![(place, state)])
    }
}
