//! `netherrack_replace_blobs` (`ReplaceBlobsFeature`): basalt and blackstone blobs.

use serde_json::Value;

use super::{Ctx, int, state};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::positions::{manhattan, within_box_by_manhattan};
use crate::vanilla::worldgen::features::provider::IntProvider;
use crate::vanilla::worldgen::features::registry::State;

/// The config of `netherrack_replace_blobs`.
pub struct Blobs {
    target: State,
    state: State,
    radius: IntProvider,
}

impl Blobs {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        Ok(Self {
            target: state(lib, v, "target")?,
            state: state(lib, v, "state")?,
            radius: int(v, "radius")?,
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let registry = &ctx.region.shared.registry;
        let target = registry.block_index(self.target);
        let is_target = |ctx: &Ctx, p: [i32; 3]| {
            let at = ctx.region.get(p[0], p[1], p[2]);
            ctx.region.shared.registry.block_index(at) == target
        };
        // `findTarget`: down from the origin to the first target block above the floor.
        let floor = ctx.region.min_y() + 1;
        let mut start = origin;
        start[1] = start[1].clamp(floor, ctx.region.max_y());
        while start[1] > floor && !is_target(ctx, start) {
            start[1] -= 1;
        }
        if start[1] <= floor {
            return false;
        }
        let reach = [0; 3].map(|_| self.radius.sample(ctx.random));
        let furthest = reach[0].max(reach[1]).max(reach[2]);
        let mut placed = false;
        for pos in within_box_by_manhattan(start, reach) {
            if manhattan(pos, start) > furthest {
                break;
            }
            if is_target(ctx, pos) {
                ctx.region.set(pos[0], pos[1], pos[2], self.state);
                placed = true;
            }
        }
        placed
    }
}
