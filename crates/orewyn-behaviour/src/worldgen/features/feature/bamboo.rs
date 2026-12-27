//! `bamboo`.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::heightmap::Heightmap;
use crate::vanilla::worldgen::features::provider::bad;
use crate::vanilla::worldgen::features::registry::State;
use crate::vanilla::worldgen::random::RandomSource;

/// The config of `bamboo`.
pub struct Bamboo {
    podzol_chance: f32,
}

impl Bamboo {
    pub(super) fn parse(v: &Value) -> Result<Self, DataError> {
        let chance = v["probability"]
            .as_f64()
            .ok_or_else(|| bad("probability"))?;
        Ok(Self {
            podzol_chance: java::d2f(chance),
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let [x, y, z] = origin;
        if !ctx.region.is_air(x, y, z) {
            return false;
        }
        let ground = ctx.region.get(x, y - 1, z);
        let shared = &ctx.region.shared;
        if !shared
            .blocks
            .contains("minecraft:supports_bamboo", shared.registry.name(ground))
        {
            return true;
        }
        let height = ctx.random.next_int_bounded(12) + 5;
        if ctx.random.next_float() < self.podzol_chance {
            podzol(ctx, origin);
        }
        stalk(ctx, origin, height);
        true
    }
}

/// The podzol disc under the stalk.
fn podzol(ctx: &mut Ctx, [x, _, z]: [i32; 3]) {
    let r = ctx.random.next_int_bounded(4) + 1;
    for bx in x - r..=x + r {
        for bz in z - r..=z + r {
            if (bx - x) * (bx - x) + (bz - z) * (bz - z) > r * r {
                continue;
            }
            let by = ctx.region.height(Heightmap::WorldSurface, bx, bz) - 1;
            let state = ctx.region.get(bx, by, bz);
            let shared = &ctx.region.shared;
            let replaceable = shared.blocks.contains(
                "minecraft:beneath_bamboo_podzol_replaceable",
                shared.registry.name(state),
            );
            if let Some(podzol) = shared.registry.default_state("minecraft:podzol")
                && replaceable
            {
                ctx.region.set(bx, by, bz, podzol);
            }
        }
    }
}

/// The trunk, with leaves at the top when it grew at least three blocks.
fn stalk(ctx: &mut Ctx, [x, y, z]: [i32; 3], height: i32) {
    let registry = &ctx.region.shared.registry;
    let Some(bamboo) = registry.default_state("minecraft:bamboo") else {
        return;
    };
    let with = |state: State, leaves: &str, stage: &str| {
        registry.with(registry.with(state, "leaves", leaves), "stage", stage)
    };
    let trunk = with(registry.with(bamboo, "age", "1"), "none", "0");
    let [final_large, top_large, top_small] = [
        with(trunk, "large", "1"),
        with(trunk, "large", "0"),
        with(trunk, "small", "0"),
    ];
    let mut top = y;
    for _ in 0..height {
        if !ctx.region.is_air(x, top, z) {
            break;
        }
        ctx.region.set(x, top, z, trunk);
        top += 1;
    }
    if top - y >= 3 {
        ctx.region.set(x, top, z, final_large);
        ctx.region.set(x, top - 1, z, top_large);
        ctx.region.set(x, top - 2, z, top_small);
    }
}
