//! `freeze_top_layer`.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::Ctx;
use crate::worldgen::biome::BiomeTemperature;
use crate::worldgen::features::heightmap::Heightmap;
use crate::worldgen::features::registry::flag;
use crate::worldgen::features::survive::can_survive;

/// The sea level of the overworld.
const SEA_LEVEL: i32 = 63;

/// A biome's temperature and whether it has precipitation.
type Climate = Option<(BiomeTemperature, bool)>;

fn climate(ctx: &Ctx, biome: &str) -> Climate {
    let json = ctx.lib.data().read("biome", biome).ok()?;
    let temperature = BiomeTemperature::from_json(&json).ok()?;
    let precipitation = json["has_precipitation"].as_bool().unwrap_or(true);
    Some((temperature, precipitation))
}

/// `SnowAndFreezeFeature`: ice on cold water and snow on cold ground, over the chunk.
// ponytail: block light counts as 0, as no light runs before the features step. Upgrade path: read
// the light engine when a lit neighbour can be in the region.
pub(super) fn place(ctx: &mut Ctx, origin: [i32; 3]) -> bool {
    let mut cache: BTreeMap<Arc<str>, Climate> = BTreeMap::new();
    for dx in 0..16 {
        for dz in 0..16 {
            let (x, z) = (origin[0] + dx, origin[2] + dz);
            let y = ctx.region.height(Heightmap::MotionBlocking, x, z);
            let biome = ctx.region.biome(x, y, z);
            let found = *cache
                .entry(Arc::clone(&biome))
                .or_insert_with(|| climate(ctx, &biome));
            if let Some((temperature, precipitation)) = found {
                if temperature.cold_enough_to_snow(x, y - 1, z, SEA_LEVEL) {
                    freeze(ctx, [x, y - 1, z]);
                }
                if precipitation && temperature.cold_enough_to_snow(x, y, z, SEA_LEVEL) {
                    snow(ctx, [x, y, z]);
                }
            }
        }
    }
    true
}

/// `Biome.shouldFreeze` without the neighbour check: a water source becomes ice.
fn freeze(ctx: &mut Ctx, [x, y, z]: [i32; 3]) {
    let state = ctx.region.get(x, y, z);
    let registry = &ctx.region.shared.registry;
    let source = registry.has(state, flag::FLUID_SOURCE) && !registry.has(state, flag::LAVA);
    if source
        && registry.name(state) == "minecraft:water"
        && let Some(ice) = registry.default_state("minecraft:ice")
    {
        ctx.region.set(x, y, z, ice);
    }
}

/// `Biome.shouldSnow` and the snowy state of the block below.
fn snow(ctx: &mut Ctx, pos: [i32; 3]) {
    let [x, y, z] = pos;
    let here = ctx.region.get(x, y, z);
    let registry = &ctx.region.shared.registry;
    let Some(layer) = registry.default_state("minecraft:snow") else {
        return;
    };
    let open = registry.has(here, flag::AIR) || registry.name(here) == "minecraft:snow";
    if !open || !can_survive(ctx.region, layer, pos) {
        return;
    }
    ctx.region.set(x, y, z, layer);
    let below = ctx.region.get(x, y - 1, z);
    let snowy = ctx.region.shared.registry.with(below, "snowy", "true");
    if snowy != below {
        ctx.region.set(x, y - 1, z, snowy);
    }
}
