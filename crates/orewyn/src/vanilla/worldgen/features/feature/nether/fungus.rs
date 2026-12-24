//! `huge_fungus` (`HugeFungusFeature`): the huge crimson and warped fungi.
//!
//! A `planted` fungus, grown by bone meal, has no depth limit and is never huge.

mod hat;

use serde_json::Value;

use super::{Ctx, predicate, state};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::predicate::BlockPredicate;
use crate::vanilla::worldgen::features::provider::next_int;
use crate::vanilla::worldgen::features::registry::{State, flag};
use crate::vanilla::worldgen::random::RandomSource;

/// The config of `huge_fungus`.
pub struct Fungus {
    base: State,
    stem: State,
    hat: State,
    decor: State,
    replaceable: BlockPredicate,
    planted: bool,
}

impl Fungus {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        Ok(Self {
            base: state(lib, v, "valid_base_block")?,
            stem: state(lib, v, "stem_state")?,
            hat: state(lib, v, "hat_state")?,
            decor: state(lib, v, "decor_state")?,
            replaceable: predicate(lib, v, "replaceable_blocks")?,
            planted: v["planted"].as_bool().unwrap_or(false),
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let [x, y, z] = origin;
        let registry = &ctx.region.shared.registry;
        if registry.block_index(ctx.region.get(x, y - 1, z)) != registry.block_index(self.base) {
            return false;
        }
        let air = registry.default_state("minecraft:air").unwrap_or(0);
        let mut height = next_int(ctx.random, 4, 13);
        if ctx.random.next_int_bounded(12) == 0 {
            height *= 2;
        }
        // `getGenDepth`: the fungus stays under the logical height of the dimension.
        if !self.planted && y + height + 1 >= ctx.region.anchors().height {
            return false;
        }
        let huge = !self.planted && ctx.random.next_float() < 0.06;
        ctx.region.set(x, y, z, air);
        self.place_stem(ctx, origin, height, huge);
        self.place_hat(ctx, origin, height, huge);
        true
    }

    fn can_be_replaced(ctx: &Ctx, [x, y, z]: [i32; 3]) -> bool {
        ctx.region.has(x, y, z, flag::REPLACEABLE)
    }

    fn place_stem(&self, ctx: &mut Ctx, origin: [i32; 3], height: i32, huge: bool) {
        let reach = i32::from(huge);
        for dx in -reach..=reach {
            for dz in -reach..=reach {
                let corner = huge && dx.abs() == reach && dz.abs() == reach;
                for dy in 0..height {
                    let pos = [origin[0] + dx, origin[1] + dy, origin[2] + dz];
                    let free =
                        Self::can_be_replaced(ctx, pos) || self.replaceable.test(ctx.region, pos);
                    if free && (!corner || ctx.random.next_float() < 0.1) {
                        ctx.region.set(pos[0], pos[1], pos[2], self.stem);
                    }
                }
            }
        }
    }
}
