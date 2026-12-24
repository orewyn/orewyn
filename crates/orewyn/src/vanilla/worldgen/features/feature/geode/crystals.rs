//! The amethyst buds that grow on the inner layer.

use super::Geode;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::registry::{State, flag};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::RandomSource;

impl Geode {
    pub(super) fn crystals(&self, ctx: &mut Ctx, positions: &[[i32; 3]]) {
        for &pos in positions {
            let pick = ctx
                .random
                .next_int_bounded(java::count(self.placements.len()));
            let mut state: State = self.placements[java::index(pick)];
            for dir in Dir::ALL {
                state = ctx.region.shared.registry.with(state, "facing", dir.name());
                let at = dir.from(pos);
                let there = ctx.region.get(at[0], at[1], at[2]);
                let registry = &ctx.region.shared.registry;
                let source = registry.has(there, flag::FLUID_SOURCE);
                state = registry.with(state, "waterlogged", if source { "true" } else { "false" });
                let full = (registry.flags(there) >> flag::AMOUNT_SHIFT) & 15 == 8;
                if registry.has(there, flag::AIR)
                    || (registry.name(there) == "minecraft:water" && full)
                {
                    self.safe_set(ctx, at, state);
                    break;
                }
            }
        }
    }
}
