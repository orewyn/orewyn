//! `speleothem`: one or two pointed blocks on a small patch of base block.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::{Blocks, Tip, open_at};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::random::RandomSource;

/// The config of `speleothem`.
pub struct Single {
    blocks: Blocks,
    taller: f32,
    spread: f32,
    radius2: f32,
    radius3: f32,
}

/// `Direction.getRandom`.
fn any_direction(ctx: &mut Ctx) -> Dir {
    Dir::ALL[java::index(ctx.random.next_int_bounded(6))]
}

impl Single {
    pub(in crate::vanilla::worldgen::features::feature) fn parse(
        lib: &Library,
        v: &Value,
    ) -> Result<Self, DataError> {
        let chance = |k: &str, d: f64| java::d2f(v[k].as_f64().unwrap_or(d));
        Ok(Self {
            blocks: Blocks::parse(lib, v)?,
            taller: chance("chance_of_taller_generation", 0.2),
            spread: chance("chance_of_directional_spread", 0.7),
            radius2: chance("chance_of_spread_radius2", 0.5),
            radius3: chance("chance_of_spread_radius3", 0.5),
        })
    }

    pub(in crate::vanilla::worldgen::features::feature) fn place(
        &self,
        ctx: &mut Ctx,
        origin: [i32; 3],
    ) -> bool {
        let holds = |ctx: &Ctx, [x, y, z]: [i32; 3]| {
            let state = ctx.region.get(x, y, z);
            let shared = &ctx.region.shared;
            shared.registry.block_index(state) == shared.registry.block_index(self.blocks.base)
                || self.blocks.replaceable.contains(shared, state)
        };
        let above = holds(ctx, Dir::Up.from(origin));
        let below = holds(ctx, Dir::Down.from(origin));
        let tip = match (above, below) {
            (true, true) if ctx.random.next_boolean() => Dir::Down,
            (true | false, true) => Dir::Up,
            (true, false) => Dir::Down,
            (false, false) => return false,
        };
        self.patch(ctx, tip.opposite().from(origin));
        let tall = ctx.random.next_float() < self.taller && open_at(ctx.region, tip.from(origin));
        let length = if tall { 2 } else { 1 };
        self.blocks.grow(ctx, origin, tip, length, Tip::default());
        true
    }

    fn patch(&self, ctx: &mut Ctx, root: [i32; 3]) {
        self.blocks.place_base(ctx, root);
        for dir in Dir::HORIZONTAL {
            if ctx.random.next_float() > self.spread {
                continue;
            }
            let one = dir.from(root);
            self.blocks.place_base(ctx, one);
            if ctx.random.next_float() > self.radius2 {
                continue;
            }
            let two = any_direction(ctx).from(one);
            self.blocks.place_base(ctx, two);
            if ctx.random.next_float() > self.radius3 {
                continue;
            }
            let three = any_direction(ctx).from(two);
            self.blocks.place_base(ctx, three);
        }
    }
}
