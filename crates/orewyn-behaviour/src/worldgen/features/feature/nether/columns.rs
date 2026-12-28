//! `stepped_column_cluster`: the basalt columns of the deltas.

use serde_json::Value;

use super::{Ctx, predicate};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::blockset::BlockSet;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::pos::dist_manhattan;
use crate::vanilla::worldgen::features::positions::square;
use crate::vanilla::worldgen::features::predicate::{BlockPredicate, Dir};
use crate::vanilla::worldgen::features::provider::{IntProvider, int_provider, random_between};
use crate::vanilla::worldgen::features::registry::flag;
use crate::vanilla::worldgen::features::state_provider::StateProvider;

/// The config of `stepped_column_cluster`.
pub struct Columns {
    block: StateProvider,
    continue_through: BlockPredicate,
    can_replace: BlockPredicate,
    cannot_place_on: BlockSet,
    cluster_reach: IntProvider,
    column_count: IntProvider,
    column_reach: IntProvider,
    height: IntProvider,
}

impl Columns {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        Ok(Self {
            block: StateProvider::parse(lib, &v["block"])?,
            continue_through: predicate(lib, v, "continue_through")?,
            can_replace: predicate(lib, v, "can_replace")?,
            cannot_place_on: BlockSet::parse(&v["cannot_place_on"])?,
            cluster_reach: int_provider(v, "cluster_reach")?,
            column_count: int_provider(v, "column_count")?,
            column_reach: int_provider(v, "column_reach")?,
            height: int_provider(v, "height")?,
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        if !self.can_place_at(ctx, origin) {
            return false;
        }
        let height = self.height.sample(ctx.random);
        let reach = height.min(self.cluster_reach.sample(ctx.random));
        let mut placed = false;
        for _ in 0..self.column_count.sample(ctx.random) {
            // One draw for each axis, also for the flat Y.
            let x = random_between(ctx.random, origin[0] - reach, origin[0] + reach);
            let y = random_between(ctx.random, origin[1], origin[1]);
            let z = random_between(ctx.random, origin[2] - reach, origin[2] + reach);
            let left = height - dist_manhattan([x, y, z], origin);
            if left >= 0 {
                let width = self.column_reach.sample(ctx.random);
                placed |= self.column(ctx, [x, y, z], left, width);
            }
        }
        placed
    }

    /// A square of stacks, lower towards its edge.
    fn column(&self, ctx: &mut Ctx, origin: [i32; 3], height: i32, reach: i32) -> bool {
        let mut placed = false;
        for at in square(origin, reach) {
            let distance = dist_manhattan(at, origin);
            let base = if self.can_replace.test(ctx.region, at) {
                self.find_surface(ctx, at, distance)
            } else {
                self.find_air(ctx, at, distance)
            };
            let Some(mut pos) = base else {
                continue;
            };
            let mut left = height - distance / 2;
            while left >= 0 {
                if self.can_replace.test(ctx.region, pos) {
                    let state = self.block.get(ctx.region, ctx.random, pos);
                    ctx.region.set(pos[0], pos[1], pos[2], state);
                    placed = true;
                } else if !self.continue_through.test(ctx.region, pos) {
                    break;
                }
                pos = Dir::Up.from(pos);
                left -= 1;
            }
        }
        placed
    }

    fn cannot_stand_on(&self, ctx: &Ctx, [x, y, z]: [i32; 3]) -> bool {
        let state = ctx.region.get(x, y, z);
        self.cannot_place_on.contains(&ctx.region.shared, state)
    }

    fn can_place_at(&self, ctx: &mut Ctx, pos: [i32; 3]) -> bool {
        if !self.can_replace.test(ctx.region, pos) {
            return false;
        }
        let below = Dir::Down.from(pos);
        !ctx.region.has(below[0], below[1], below[2], flag::AIR)
            && !self.cannot_stand_on(ctx, below)
    }

    fn find_surface(&self, ctx: &mut Ctx, mut pos: [i32; 3], limit: i32) -> Option<[i32; 3]> {
        for _ in 0..limit {
            if pos[1] <= ctx.region.min_y() + 1 {
                break;
            }
            if self.can_place_at(ctx, pos) {
                return Some(pos);
            }
            pos = Dir::Down.from(pos);
        }
        None
    }

    fn find_air(&self, ctx: &Ctx, mut pos: [i32; 3], limit: i32) -> Option<[i32; 3]> {
        for _ in 0..limit {
            if pos[1] > ctx.region.max_y() || self.cannot_stand_on(ctx, pos) {
                break;
            }
            if ctx.region.has(pos[0], pos[1], pos[2], flag::AIR) {
                return Some(pos);
            }
            pos = Dir::Up.from(pos);
        }
        None
    }
}
