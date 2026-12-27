//! `root_system`.

use crate::vanilla::worldgen::math::java;
use std::sync::Arc;

use serde_json::Value;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::blockset::BlockSet;
use crate::vanilla::worldgen::features::heightmap::Heightmap;
use crate::vanilla::worldgen::features::library::{Library, PlacedFeature};
use crate::vanilla::worldgen::features::placed::place_placed;
use crate::vanilla::worldgen::features::predicate::{BlockPredicate, Dir};
use crate::vanilla::worldgen::features::provider::bad;
use crate::vanilla::worldgen::features::registry::flag;
use crate::vanilla::worldgen::features::state_provider::StateProvider;
use crate::vanilla::worldgen::features::survive::can_survive;
use crate::vanilla::worldgen::random::RandomSource;

/// The config of `root_system`.
pub struct RootSystem {
    tree: Arc<PlacedFeature>,
    vertical_space: i32,
    level_distance: i32,
    level_deviation: i32,
    root_radius: i32,
    replaceable: BlockSet,
    root: StateProvider,
    root_attempts: i32,
    column_height: i32,
    hanging_radius: i32,
    hanging_span: i32,
    hanging: StateProvider,
    hanging_attempts: i32,
    water_height: i32,
    allowed: BlockPredicate,
}

impl RootSystem {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        let int = |k: &str| v[k].as_i64().map(java::l2i).ok_or_else(|| bad(k));
        Ok(Self {
            tree: lib.placed_from(&v["feature"])?,
            vertical_space: int("required_vertical_space_for_tree")?,
            level_distance: int("level_test_distance")?,
            level_deviation: int("max_level_deviation")?,
            root_radius: int("root_radius")?,
            replaceable: BlockSet::parse(&v["root_replaceable"])?,
            root: StateProvider::parse(lib, &v["root_state_provider"])?,
            root_attempts: int("root_placement_attempts")?,
            column_height: int("root_column_max_height")?,
            hanging_radius: int("hanging_root_radius")?,
            hanging_span: int("hanging_roots_vertical_span")?,
            hanging: StateProvider::parse(lib, &v["hanging_root_state_provider"])?,
            hanging_attempts: int("hanging_root_placement_attempts")?,
            water_height: int("allowed_vertical_water_for_tree")?,
            allowed: BlockPredicate::parse(&lib.shared.registry, &v["allowed_tree_position"])?,
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        if !ctx.region.is_air(origin[0], origin[1], origin[2]) {
            return false;
        }
        if self.dirt_and_tree(ctx, origin) {
            self.hanging_roots(ctx, origin);
        }
        true
    }

    fn space_for_tree(&self, ctx: &mut Ctx, pos: [i32; 3]) -> bool {
        for i in 1..=self.vertical_space {
            let state = ctx.region.get(pos[0], pos[1] + i, pos[2]);
            let registry = &ctx.region.shared.registry;
            let water = registry.has(state, flag::FLUID) && !registry.has(state, flag::LAVA);
            if !(registry.has(state, flag::AIR) || i < self.water_height && water) {
                return false;
            }
        }
        if self.level_distance > 0 {
            for dir in [Dir::South, Dir::West, Dir::North, Dir::East] {
                let step = dir.step();
                let x = pos[0] + step[0] * self.level_distance;
                let z = pos[2] + step[2] * self.level_distance;
                if ctx.region.is_air(x, pos[1] - self.level_deviation, z)
                    || !ctx.region.is_air(x, pos[1] + self.level_deviation, z)
                {
                    return false;
                }
            }
        }
        true
    }

    /// Looks up for a place for the tree, and roots it down to the origin.
    fn dirt_and_tree(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let [x, y, z] = origin;
        for up in 0..self.column_height {
            let pos = [x, y + up + 1, z];
            if ctx.region.height(Heightmap::WorldSurface, x, z) < pos[1] {
                return false;
            }
            if !self.allowed.test(ctx.region, pos) || !self.space_for_tree(ctx, pos) {
                continue;
            }
            let below = ctx.region.get(x, pos[1] - 1, z);
            let registry = &ctx.region.shared.registry;
            if registry.has(below, flag::LAVA) || !registry.has(below, flag::SOLID) {
                return false;
            }
            if place_placed(ctx, &self.tree, pos, None) {
                for dirt_y in y..y + up {
                    self.rooted_dirt(ctx, [x, dirt_y, z]);
                }
                return true;
            }
        }
        false
    }

    fn rooted_dirt(&self, ctx: &mut Ctx, center: [i32; 3]) {
        let offset =
            |ctx: &mut Ctx, r: i32| ctx.random.next_int_bounded(r) - ctx.random.next_int_bounded(r);
        for _ in 0..self.root_attempts {
            let x = center[0] + offset(ctx, self.root_radius);
            let z = center[2] + offset(ctx, self.root_radius);
            let pos = [x, center[1], z];
            let old = ctx.region.get(x, pos[1], z);
            if self.replaceable.contains(&ctx.region.shared, old) {
                let state = self.root.get(ctx.region, ctx.random, pos);
                ctx.region.set(x, pos[1], z, state);
            }
        }
    }

    fn hanging_roots(&self, ctx: &mut Ctx, origin: [i32; 3]) {
        let offset =
            |ctx: &mut Ctx, r: i32| ctx.random.next_int_bounded(r) - ctx.random.next_int_bounded(r);
        for _ in 0..self.hanging_attempts {
            let x = origin[0] + offset(ctx, self.hanging_radius);
            let y = origin[1] + offset(ctx, self.hanging_span);
            let z = origin[2] + offset(ctx, self.hanging_radius);
            if !ctx.region.is_air(x, y, z) {
                continue;
            }
            let state = self.hanging.get(ctx.region, ctx.random, [x, y, z]);
            if can_survive(ctx.region, state, [x, y, z])
                && ctx.region.is_sturdy([x, y + 1, z], Dir::Down)
            {
                ctx.region.set(x, y, z, state);
            }
        }
    }
}
