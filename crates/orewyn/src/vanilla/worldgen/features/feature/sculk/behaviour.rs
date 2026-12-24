//! `attemptUseCharge` of the three behaviours: sculk, sculk vein and every other block.

use super::Blocks;
use super::vein::Spreader;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::feature::multiface::spread::has_face;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::provider::shuffle;
use crate::vanilla::worldgen::features::registry::flag;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::RandomSource;

// `SculkSpreader.createWorldGenSpreader`.
const GROWTH_COST: i32 = 50;
const NO_GROWTH_RADIUS: i32 = 1;
const CHARGE_DECAY_RATE: i32 = 5;
const ADDITIONAL_DECAY_RATE: i32 = 10;
const REPLACEABLE: &str = "minecraft:sculk_replaceable_world_gen";

/// `SculkShriekerBlock` chance: one growth in this many.
const SHRIEKER_RATE: i32 = 11;

impl Blocks {
    /// The charge left after a sculk block used the cursor at `pos`.
    pub(super) fn use_on_sculk(
        &self,
        ctx: &mut Ctx,
        origin: [i32; 3],
        pos: [i32; 3],
        charge: i32,
    ) -> i32 {
        if charge == 0 || ctx.random.next_int_bounded(CHARGE_DECAY_RATE) != 0 {
            return charge;
        }
        let distance: i64 = (0..3).map(|i| i64::from(pos[i] - origin[i]).pow(2)).sum();
        let near = distance < i64::from(NO_GROWTH_RADIUS.pow(2));
        if !near && can_grow(ctx, pos) {
            if ctx.random.next_int_bounded(GROWTH_COST) < charge {
                self.grow(ctx, [pos[0], pos[1] + 1, pos[2]]);
            }
            return (charge - GROWTH_COST).max(0);
        }
        if ctx.random.next_int_bounded(ADDITIONAL_DECAY_RATE) != 0 {
            charge
        } else if near {
            charge - 1
        } else {
            charge - penalty(distance, charge)
        }
    }

    /// Puts a sensor or a shrieker at `pos`.
    fn grow(&self, ctx: &mut Ctx, pos: [i32; 3]) {
        let shriek = ctx.random.next_int_bounded(SHRIEKER_RATE) == 0;
        let registry = &ctx.region.shared.registry;
        let mut state = if shriek {
            registry.with(self.shrieker, "can_summon", "true")
        } else {
            self.sensor
        };
        if ctx.region.has(pos[0], pos[1], pos[2], flag::FLUID) {
            state = registry.with(state, "waterlogged", "true");
        }
        ctx.region.set(pos[0], pos[1], pos[2], state);
    }

    /// The charge left after a vein used the cursor at `pos`.
    pub(super) fn use_on_vein(
        &self,
        ctx: &mut Ctx,
        pos: [i32; 3],
        charge: i32,
        spread_veins: bool,
    ) -> i32 {
        if spread_veins && self.place_sculk(ctx, pos) {
            charge - 1
        } else if ctx.random.next_int_bounded(CHARGE_DECAY_RATE) == 0 {
            java::f2i((java::i2f(charge) * 0.5).floor())
        } else {
            charge
        }
    }

    /// `attemptPlaceSculk`: turns one block behind the vein into sculk.
    fn place_sculk(&self, ctx: &mut Ctx, pos: [i32; 3]) -> bool {
        let state = ctx.region.get(pos[0], pos[1], pos[2]);
        let mut supports = Dir::ALL;
        shuffle(&mut supports, ctx.random);
        for support in supports {
            if !has_face(ctx.region, state, support) {
                continue;
            }
            let at = support.from(pos);
            let held = ctx.region.get(at[0], at[1], at[2]);
            let name = ctx.region.shared.registry.name(held);
            if !ctx.region.shared.blocks.contains(REPLACEABLE, name) {
                continue;
            }
            ctx.region.set(at[0], at[1], at[2], self.sculk);
            self.spread_all(ctx, Spreader::Vein, self.sculk, at);
            for dir in Dir::ALL {
                if dir == support.opposite() {
                    continue;
                }
                let beside = dir.from(at);
                let found = ctx.region.get(beside[0], beside[1], beside[2]);
                self.discharge_vein(ctx, found, beside);
            }
            return true;
        }
        false
    }
}

/// `canPlaceGrowth`: room above, and at most two sensors or shriekers around.
fn can_grow(ctx: &Ctx, [x, y, z]: [i32; 3]) -> bool {
    let registry = &ctx.region.shared.registry;
    let above = ctx.region.get(x, y + 1, z);
    let open = registry.has(above, flag::AIR)
        || (registry.name(above) == "minecraft:water" && registry.has(above, flag::FLUID_SOURCE));
    if !open {
        return false;
    }
    let mut inhibitors = 0;
    for dx in -4..=4 {
        for dy in 0..=2 {
            for dz in -4..=4 {
                let state = ctx.region.get(x + dx, y + dy, z + dz);
                let name = registry.name(state);
                if ctx
                    .region
                    .shared
                    .blocks
                    .contains("minecraft:sculk_growth_inhibitors", name)
                {
                    inhibitors += 1;
                }
            }
        }
    }
    inhibitors <= 2
}

/// `getDecayPenalty`, from the squared distance to the origin.
fn penalty(distance: i64, charge: i32) -> i32 {
    let outer = java::d2f(java::l2d(distance).sqrt()) - java::i2f(NO_GROWTH_RADIUS);
    let reach = java::i2f((24 - NO_GROWTH_RADIUS).pow(2));
    let factor = (outer * outer / reach).min(1.0);
    java::f2i(java::i2f(charge) * factor * 0.5).max(1)
}
