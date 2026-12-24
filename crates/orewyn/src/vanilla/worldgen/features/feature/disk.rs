//! `disk`.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::predicate::BlockPredicate;
use crate::vanilla::worldgen::features::provider::{IntProvider, bad};
use crate::vanilla::worldgen::features::state_provider::StateProvider;

/// The config of `disk`.
pub struct Disk {
    state: StateProvider,
    target: BlockPredicate,
    radius: IntProvider,
    half_height: i32,
}

impl Disk {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        Ok(Self {
            state: StateProvider::parse(lib, &v["state_provider"])?,
            target: BlockPredicate::parse(&lib.shared.registry, &v["target"])?,
            radius: IntProvider::parse(&v["radius"])?,
            half_height: java::l2i(
                v["half_height"]
                    .as_i64()
                    .ok_or_else(|| bad("half_height"))?,
            ),
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let top = origin[1] + self.half_height;
        let bottom = origin[1] - self.half_height - 1;
        let r = self.radius.sample(ctx.random);
        let mut placed_any = false;
        for dz in -r..=r {
            for dx in -r..=r {
                if dx * dx + dz * dz <= r * r {
                    let column = [origin[0] + dx, origin[2] + dz];
                    placed_any |= self.column(ctx, column, top, bottom);
                }
            }
        }
        placed_any
    }

    fn column(&self, ctx: &mut Ctx, [x, z]: [i32; 2], top: i32, bottom: i32) -> bool {
        let (mut placed_any, mut placed_above) = (false, false);
        for y in (bottom + 1..=top).rev() {
            let pos = [x, y, z];
            if !self.target.test(ctx.region, pos) {
                placed_above = false;
                continue;
            }
            let Some(state) = self.state.get_optional(ctx.region, ctx.random, pos) else {
                continue;
            };
            ctx.region.set(x, y, z, state);
            if !placed_above {
                ctx.region.mark_above(pos);
            }
            placed_any = true;
            placed_above = true;
        }
        placed_any
    }
}
