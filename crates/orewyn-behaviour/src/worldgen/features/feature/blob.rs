//! `block_blob`.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::blockset::parse_state;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::predicate::BlockPredicate;
use crate::vanilla::worldgen::features::registry::State;
use crate::vanilla::worldgen::random::RandomSource;

/// The config of `block_blob`.
pub struct Blob {
    state: State,
    can_place_on: BlockPredicate,
}

impl Blob {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        Ok(Self {
            state: parse_state(&lib.shared.registry, &v["state"])?,
            can_place_on: BlockPredicate::parse(&lib.shared.registry, &v["can_place_on"])?,
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, mut origin: [i32; 3]) -> bool {
        while origin[1] > ctx.region.min_y() + 3
            && !self
                .can_place_on
                .test(ctx.region, [origin[0], origin[1] - 1, origin[2]])
        {
            origin[1] -= 1;
        }
        if origin[1] <= ctx.region.min_y() + 3 {
            return false;
        }
        for _ in 0..3 {
            let xr = ctx.random.next_int_bounded(2);
            let yr = ctx.random.next_int_bounded(2);
            let zr = ctx.random.next_int_bounded(2);
            let tr = java::i2f(xr + yr + zr) * 0.333 + 0.5;
            let limit = f64::from(tr * tr);
            for dz in -zr..=zr {
                for dy in -yr..=yr {
                    for dx in -xr..=xr {
                        if f64::from(dx * dx + dy * dy + dz * dz) <= limit {
                            let [x, y, z] = [origin[0] + dx, origin[1] + dy, origin[2] + dz];
                            ctx.region.set(x, y, z, self.state);
                        }
                    }
                }
            }
            origin[0] += -1 + ctx.random.next_int_bounded(2);
            origin[1] -= ctx.random.next_int_bounded(2);
            origin[2] += -1 + ctx.random.next_int_bounded(2);
        }
        true
    }
}
