//! `delta_feature`: flat lava pools with a magma rim in the basalt deltas.

use serde_json::Value;

use super::{Ctx, state};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::pos::dist_manhattan;
use crate::vanilla::worldgen::features::positions::within_box_by_manhattan;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::provider::{IntProvider, int_provider};
use crate::vanilla::worldgen::features::registry::{State, flag};
use crate::vanilla::worldgen::random::RandomSource;

/// The blocks that a delta does not replace.
const CANNOT_REPLACE: [&str; 7] = [
    "minecraft:bedrock",
    "minecraft:nether_bricks",
    "minecraft:nether_brick_fence",
    "minecraft:nether_brick_stairs",
    "minecraft:nether_wart",
    "minecraft:chest",
    "minecraft:spawner",
];

/// The config of `delta_feature`.
pub struct Delta {
    contents: State,
    rim: State,
    size: IntProvider,
    rim_size: IntProvider,
}

impl Delta {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        Ok(Self {
            contents: state(lib, v, "contents")?,
            rim: state(lib, v, "rim")?,
            size: int_provider(v, "size")?,
            rim_size: int_provider(v, "rim_size")?,
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let spawn_rim = ctx.random.next_double() < 0.9;
        let mut rim_offset = [0, 0];
        if spawn_rim {
            rim_offset = [0; 2].map(|_| self.rim_size.sample(ctx.random));
        }
        let [dx, dz] = rim_offset;
        let rim = dx != 0 && dz != 0;
        let (x, z) = (self.size.sample(ctx.random), self.size.sample(ctx.random));
        let mut placed = false;
        for pos in within_box_by_manhattan(origin, [x, 0, z]) {
            if dist_manhattan(pos, origin) > x.max(z) {
                break;
            }
            if !self.is_clear(ctx, pos) {
                continue;
            }
            if rim {
                placed = true;
                ctx.region.set(pos[0], pos[1], pos[2], self.rim);
            }
            let inner = [pos[0] + dx, pos[1], pos[2] + dz];
            if self.is_clear(ctx, inner) {
                placed = true;
                ctx.region.set(inner[0], inner[1], inner[2], self.contents);
            }
        }
        placed
    }

    /// Whether only the top of the position is open to air.
    fn is_clear(&self, ctx: &Ctx, pos: [i32; 3]) -> bool {
        let registry = &ctx.region.shared.registry;
        let here = ctx.region.get(pos[0], pos[1], pos[2]);
        if registry.block_index(here) == registry.block_index(self.contents)
            || CANNOT_REPLACE.contains(&registry.name(here))
        {
            return false;
        }
        Dir::ALL.iter().all(|dir| {
            let p = dir.from(pos);
            ctx.region.has(p[0], p[1], p[2], flag::AIR) == (*dir == Dir::Up)
        })
    }
}
