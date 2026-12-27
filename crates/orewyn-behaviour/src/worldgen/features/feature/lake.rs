//! `lake`.

use serde_json::Value;

mod shape;

use self::shape::Shape;
use super::{Ctx, snow};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::predicate::BlockPredicate;
use crate::vanilla::worldgen::features::registry::{State, flag};
use crate::vanilla::worldgen::features::state_provider::StateProvider;
use crate::vanilla::worldgen::random::RandomSource;

/// The config of `lake`.
pub struct Lake {
    fluid: StateProvider,
    barrier: StateProvider,
    can_place: BlockPredicate,
    can_hollow: BlockPredicate,
    can_line: BlockPredicate,
}

impl Lake {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        let predicate = |k: &str| BlockPredicate::parse(&lib.shared.registry, &v[k]);
        Ok(Self {
            fluid: StateProvider::parse(lib, &v["fluid"])?,
            barrier: StateProvider::parse(lib, &v["barrier"])?,
            can_place: predicate("can_place_feature")?,
            can_hollow: predicate("can_replace_with_air_or_fluid")?,
            can_line: predicate("can_replace_with_barrier")?,
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        if origin[1] <= ctx.region.min_y() + 4 {
            return false;
        }
        let origin = [origin[0] - 8, origin[1] - 4, origin[2] - 8];
        let shape = Shape::draw(ctx.random);
        let fluid = self.fluid.get(ctx.region, ctx.random, origin);
        if !self.fits(ctx, &shape, origin, fluid) {
            return false;
        }
        self.hollow(ctx, &shape, origin, fluid);
        self.line(ctx, &shape, origin);
        self.freeze(ctx, origin, fluid);
        true
    }

    /// Whether the border of the lake holds the fluid.
    fn fits(&self, ctx: &mut Ctx, shape: &Shape, origin: [i32; 3], fluid: State) -> bool {
        for [dx, dy, dz] in shape.border() {
            let pos = [origin[0] + dx, origin[1] + dy, origin[2] + dz];
            let state = ctx.region.get(pos[0], pos[1], pos[2]);
            let registry = &ctx.region.shared.registry;
            if dy >= 4 && registry.has(state, flag::LIQUID) {
                return false;
            }
            if dy < 4 && !registry.has(state, flag::SOLID) && state != fluid {
                return false;
            }
            if !self.can_place.test(ctx.region, pos) {
                return false;
            }
        }
        true
    }

    /// Fills the lower half with fluid and the upper half with cave air.
    fn hollow(&self, ctx: &mut Ctx, shape: &Shape, origin: [i32; 3], fluid: State) {
        let air = ctx
            .region
            .shared
            .registry
            .default_state("minecraft:cave_air")
            .unwrap_or(0);
        for [dx, dy, dz] in shape.inside() {
            let pos = [origin[0] + dx, origin[1] + dy, origin[2] + dz];
            if self.can_hollow.test(ctx.region, pos) {
                let top = dy >= 4;
                let state = if top { air } else { fluid };
                ctx.region.set(pos[0], pos[1], pos[2], state);
                if top {
                    ctx.region.mark_above(pos);
                }
            }
        }
    }

    /// Ice on the surface of a water lake in a cold biome.
    fn freeze(&self, ctx: &mut Ctx, origin: [i32; 3], fluid: State) {
        let registry = &ctx.region.shared.registry;
        if !registry.has(fluid, flag::FLUID) || registry.has(fluid, flag::LAVA) {
            return;
        }
        let Some(ice) = registry.default_state("minecraft:ice") else {
            return;
        };
        for dx in 0..16 {
            for dz in 0..16 {
                let pos = [origin[0] + dx, origin[1] + 4, origin[2] + dz];
                if snow::should_freeze(ctx, pos) && self.can_hollow.test(ctx.region, pos) {
                    ctx.region.set(pos[0], pos[1], pos[2], ice);
                }
            }
        }
    }

    /// Lines the border with the barrier block.
    fn line(&self, ctx: &mut Ctx, shape: &Shape, origin: [i32; 3]) {
        let barrier = self.barrier.get(ctx.region, ctx.random, origin);
        if ctx.region.shared.registry.has(barrier, flag::AIR) {
            return;
        }
        for [dx, dy, dz] in shape.border() {
            if dy >= 4 && ctx.random.next_int_bounded(2) == 0 {
                continue;
            }
            let pos = [origin[0] + dx, origin[1] + dy, origin[2] + dz];
            if ctx.region.has(pos[0], pos[1], pos[2], flag::SOLID)
                && self.can_line.test(ctx.region, pos)
            {
                ctx.region.set(pos[0], pos[1], pos[2], barrier);
                ctx.region.mark_above(pos);
            }
        }
    }
}
