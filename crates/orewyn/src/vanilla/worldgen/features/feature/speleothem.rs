//! `speleothem`, `speleothem_cluster` and `large_speleothem`: dripstone, sulfur and ice.

use serde_json::Value;

mod cluster;
mod column;
mod large;
mod single;

pub use cluster::Cluster;
pub use large::Large;
pub use single::Single;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::blockset::{BlockSet, parse_state};
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::region::Region;
use crate::vanilla::worldgen::features::registry::{State, flag};

/// The blocks a speleothem is made of.
pub struct Blocks {
    base: State,
    pointed: State,
    replaceable: BlockSet,
}

impl Blocks {
    fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        let registry = &lib.shared.registry;
        Ok(Self {
            base: parse_state(registry, &v["base_block"])?,
            pointed: parse_state(registry, &v["pointed_block"])?,
            replaceable: BlockSet::parse(&v["replaceable_blocks"])?,
        })
    }

    /// `placeBaseBlockIfPossible`.
    fn place_base(&self, ctx: &mut Ctx, [x, y, z]: [i32; 3]) -> bool {
        let old = ctx.region.get(x, y, z);
        let fits = self.replaceable.contains(&ctx.region.shared, old);
        if fits {
            ctx.region.set(x, y, z, self.base);
        }
        fits
    }

    /// `growSpeleothem`: `length` pointed blocks from `start` towards `tip`, when the block
    /// behind holds them.
    fn grow(&self, ctx: &mut Ctx, start: [i32; 3], tip: Dir, length: i32, how: Tip) {
        let [x, y, z] = tip.opposite().from(start);
        let behind = ctx.region.get(x, y, z);
        let shared = &ctx.region.shared;
        if shared.registry.block_index(behind) != shared.registry.block_index(self.base)
            && !self.replaceable.contains(shared, behind)
        {
            return;
        }
        let mut pos = start;
        for left in (1..=length).rev() {
            let thickness = match left {
                2 => "frustum",
                1 if how.merged => "tip_merge",
                1 => "tip",
                _ if left == length => "base",
                _ => "middle",
            };
            let registry = &ctx.region.shared.registry;
            let mut state = registry.with(self.pointed, "vertical_direction", tip.name());
            state = registry.with(state, "thickness", thickness);
            if how.attached && left == length {
                state = registry.with(state, "attached", "true");
            }
            let wet = water_at(ctx.region, pos);
            state = registry.with(state, "waterlogged", if wet { "true" } else { "false" });
            ctx.region.set(pos[0], pos[1], pos[2], state);
            pos = tip.from(pos);
        }
    }
}

/// How the end of a speleothem looks.
#[derive(Clone, Copy, Default)]
struct Tip {
    merged: bool,
    attached: bool,
}

/// `isWaterAt`: the fluid is water.
fn water_at(region: &Region, [x, y, z]: [i32; 3]) -> bool {
    region.has(x, y, z, flag::FLUID) && !region.has(x, y, z, flag::LAVA)
}

/// Air or the water block.
fn empty_or_water(region: &Region, state: State) -> bool {
    let registry = &region.shared.registry;
    registry.has(state, flag::AIR) || registry.name(state) == "minecraft:water"
}

fn open_at(region: &Region, [x, y, z]: [i32; 3]) -> bool {
    empty_or_water(region, region.get(x, y, z))
}

fn lava_at(region: &Region, [x, y, z]: [i32; 3]) -> bool {
    region.shared.registry.name(region.get(x, y, z)) == "minecraft:lava"
}
