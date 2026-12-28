//! `projected_random_patchy_square` (`ProjectedRandomPatchySquare`): a ragged square dropped
//! onto the ground, thinner towards its corners.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::{Ctx, predicate};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::predicate::{BlockPredicate, Dir};
use crate::vanilla::worldgen::features::provider::{IntProvider, bad, int_provider};
use crate::vanilla::worldgen::features::state_provider::StateProvider;
use crate::vanilla::worldgen::random::RandomSource;

/// The config of `projected_random_patchy_square`.
pub struct PatchySquare {
    block: StateProvider,
    size: IntProvider,
    max_projection_height: i32,
    project_through: BlockPredicate,
}

impl PatchySquare {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        Ok(Self {
            block: StateProvider::parse(lib, &v["block"])?,
            size: int_provider(v, "size")?,
            max_projection_height: java::l2i(
                v["max_projection_height"]
                    .as_i64()
                    .ok_or_else(|| bad("max_projection_height"))?,
            ),
            project_through: predicate(lib, v, "project_through")?,
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let size = self.size.sample(ctx.random);
        let bound = size * size + 1;
        for dx in -size..=size {
            for dz in -size..=size {
                if ctx.random.next_int_bounded(bound) < bound - dx.abs() * dz.abs() {
                    self.drop_at(ctx, [origin[0] + dx, origin[1], origin[2] + dz]);
                }
            }
        }
        true
    }

    fn drop_at(&self, ctx: &mut Ctx, mut pos: [i32; 3]) {
        let mut height = self.max_projection_height;
        while self.project_through.test(ctx.region, Dir::Down.from(pos)) {
            pos = Dir::Down.from(pos);
            height -= 1;
            if height <= 0 {
                break;
            }
        }
        if let Some(state) = self.block.get_optional(ctx.region, ctx.random, pos) {
            ctx.region.set(pos[0], pos[1], pos[2], state);
        }
    }
}
