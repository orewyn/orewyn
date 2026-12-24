//! `block_pile`: the hay bales, melons and other heaps of villages.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::state_provider::StateProvider;
use crate::vanilla::worldgen::random::RandomSource;

/// The config of `block_pile`.
pub struct BlockPile {
    state: StateProvider,
}

impl BlockPile {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        Ok(Self {
            state: StateProvider::parse(lib, &v["state_provider"])?,
        })
    }

    /// `BlockPileFeature.place`.
    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let [x, y, z] = origin;
        if y < ctx.region.min_y() + 5 {
            return false;
        }
        let xr = 2 + ctx.random.next_int_bounded(2);
        let zr = 2 + ctx.random.next_int_bounded(2);
        // `BlockPos.betweenClosed` runs through x fastest, then y, then z.
        for bz in z - zr..=z + zr {
            for by in y..=y + 1 {
                for bx in x - xr..=x + xr {
                    let (dx, dz) = (x - bx, z - bz);
                    let near = ctx.random.next_float() * 10.0 - ctx.random.next_float() * 6.0;
                    if java::i2f(dx * dx + dz * dz) <= near
                        || f64::from(ctx.random.next_float()) < 0.031
                    {
                        self.try_place(ctx, [bx, by, bz]);
                    }
                }
            }
        }
        true
    }

    fn try_place(&self, ctx: &mut Ctx, pos: [i32; 3]) {
        let [x, y, z] = pos;
        if !ctx.region.is_air(x, y, z) {
            return;
        }
        let below = [x, y - 1, z];
        let support = ctx.region.get(x, y - 1, z);
        let holds = if ctx.region.shared.registry.name(support) == "minecraft:dirt_path" {
            ctx.random.next_boolean()
        } else {
            ctx.region.is_sturdy(below, Dir::Up)
        };
        if holds {
            let state = self.state.get(ctx.region, ctx.random, pos);
            ctx.region.set(x, y, z, state);
        }
    }
}
