//! `random_neighbor_spread`: glowstone and nether wart blobs that grow where exactly one neighbour
//! is already part of them.

use serde_json::Value;

use super::{Ctx, predicate};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::blockset::BlockSet;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::predicate::{BlockPredicate, Dir};
use crate::vanilla::worldgen::features::provider::{IntProvider, int_provider};
use crate::vanilla::worldgen::features::state_provider::StateProvider;

/// The config of `random_neighbor_spread`.
pub struct Spread {
    block: StateProvider,
    accepted: BlockSet,
    can_replace: BlockPredicate,
    attempts: IntProvider,
    xz_offset: IntProvider,
    y_offset: IntProvider,
}

impl Spread {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        Ok(Self {
            block: StateProvider::parse(lib, &v["block"])?,
            accepted: BlockSet::parse(&v["accepted_neighbors"])?,
            can_replace: predicate(lib, v, "can_replace")?,
            attempts: int_provider(v, "attempts")?,
            xz_offset: int_provider(v, "xz_offset")?,
            y_offset: int_provider(v, "y_offset")?,
        })
    }

    fn set(&self, ctx: &mut Ctx, pos: [i32; 3]) {
        let state = self.block.get(ctx.region, ctx.random, pos);
        ctx.region.set(pos[0], pos[1], pos[2], state);
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        self.set(ctx, origin);
        for _ in 0..self.attempts.sample(ctx.random) {
            let x = origin[0] + self.xz_offset.sample(ctx.random);
            let y = origin[1] + self.y_offset.sample(ctx.random);
            let z = origin[2] + self.xz_offset.sample(ctx.random);
            let pos = [x, y, z];
            if !self.can_replace.test(ctx.region, pos) {
                continue;
            }
            let neighbours = Dir::ALL
                .iter()
                .filter(|d| {
                    let p = d.from(pos);
                    let state = ctx.region.get(p[0], p[1], p[2]);
                    self.accepted.contains(&ctx.region.shared, state)
                })
                .take(2)
                .count();
            if neighbours == 1 {
                self.set(ctx, pos);
            }
        }
        true
    }
}
