//! `crevasse`: a narrow, winding trench carved into ice and filled with water at the bottom.

mod columns;

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::predicate::{BlockPredicate, Dir};
use crate::vanilla::worldgen::features::provider::{IntProvider, bad};
use crate::vanilla::worldgen::features::registry::{State, flag};
use crate::vanilla::worldgen::features::state_provider::StateProvider;
use crate::vanilla::worldgen::random::RandomSource;
use columns::{Column, Columns};

/// The config of `crevasse`.
pub struct Crevasse {
    max_width: i32,
    max_length: i32,
    min_footprint: usize,
    cursor_search: i32,
    column_search: i32,
    twistiness: f32,
    tapering: f32,
    turn_factor: f32,
    carve_depth: IntProvider,
    fill_depth: IntProvider,
    surface_block: StateProvider,
    fill_block: StateProvider,
    carvable: BlockPredicate,
    barrier: BlockPredicate,
}

impl Crevasse {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        let int = |key: &str| v[key].as_i64().map(java::l2i).ok_or_else(|| bad(key));
        let float = |key: &str| v[key].as_f64().map(java::d2f).ok_or_else(|| bad(key));
        let predicate = |key: &str| BlockPredicate::parse(&lib.shared.registry, &v[key]);
        Ok(Self {
            max_width: int("max_width")?,
            max_length: int("max_length")?,
            min_footprint: usize::try_from(int("min_footprint")?)
                .map_err(|_| bad("min_footprint"))?,
            cursor_search: int("cursor_surface_search_range")?,
            column_search: int("column_surface_search_range")?,
            twistiness: float("twistiness")?,
            tapering: float("tapering")?,
            turn_factor: float("turn_factor")?,
            carve_depth: IntProvider::parse(&v["carve_depth"])?,
            fill_depth: IntProvider::parse(&v["fill_depth"])?,
            surface_block: StateProvider::parse(lib, &v["surface_block"])?,
            fill_block: StateProvider::parse(lib, &v["fill_block"])?,
            carvable: predicate("carvable_blocks")?,
            barrier: predicate("acceptable_barrier")?,
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let depth = self.carve_depth.sample(ctx.random);
        if origin[1] <= ctx.region.min_y() + depth {
            return false;
        }
        let yaw = ctx.random.next_float() * std::f32::consts::TAU;
        let fill_depth = self.fill_depth.sample(ctx.random);
        let mut columns = Columns::new();
        for direction in 0..2 {
            let yaw = yaw + java::i2f(direction) * std::f32::consts::PI;
            self.branch(ctx, &mut columns, origin, depth, yaw);
        }
        columns::keep_connected(&mut columns, origin);
        if columns.len() < self.min_footprint {
            return false;
        }
        let Some(lowest) = columns.values().map(|c| c.surface[1]).min() else {
            return false;
        };
        let fill_level = (origin[1] - fill_depth).min(lowest - 1);
        // A `BTreeMap` iterates in vanilla's sort order: x, then z.
        for column in columns.values() {
            self.carve(ctx, &columns, column, fill_level);
        }
        true
    }

    /// The first carvable block with air above, searching down.
    fn surface(&self, ctx: &mut Ctx, center: [i32; 3], range: i32) -> Option<[i32; 3]> {
        let [x, top, z] = [center[0], center[1] + range / 2, center[2]];
        let mut above_empty = ctx.region.is_air(x, top + 1, z);
        let min = ctx.region.min_y().max(top - range);
        for y in (min..=top).rev() {
            let empty = ctx.region.is_air(x, y, z);
            if self.carvable.test(ctx.region, [x, y, z]) && above_empty {
                return Some([x, y, z]);
            }
            above_empty = empty;
        }
        None
    }

    /// Walks one half of the trench from the origin.
    fn branch(
        &self,
        ctx: &mut Ctx,
        columns: &mut Columns,
        origin: [i32; 3],
        carve_depth: i32,
        mut yaw: f32,
    ) {
        let length = self.max_length / 2;
        let [mut cursor_x, mut cursor_z] = [f64::from(origin[0]), f64::from(origin[2])];
        let mut previous_y = origin[1];
        let mut acceleration = 0.0_f32;
        for step in 0..length {
            cursor_x += f64::from(yaw).cos();
            cursor_z += f64::from(yaw).sin();
            let turn = java::d2f(ctx.random.next_gaussian());
            let magnitude = ctx.random.next_float();
            acceleration = acceleration * 0.5 + turn * magnitude * self.twistiness;
            yaw += acceleration * self.turn_factor;
            let [x, z] = [java::d2i(cursor_x.floor()), java::d2i(cursor_z.floor())];
            let Some(at) = self.surface(ctx, [x, previous_y, z], self.cursor_search) else {
                continue;
            };
            let taper = 1.0 - java::i2f(step) / java::i2f(length) * self.tapering;
            let radius = (java::i2f(self.max_width) * 0.5 * taper).max(0.5);
            let depth = java::f2i(java::i2f(carve_depth) * taper).max(1);
            self.widen(ctx, columns, at, radius, depth);
            previous_y = at[1];
        }
    }

    /// Adds the columns within `radius` of a cursor position.
    fn widen(
        &self,
        ctx: &mut Ctx,
        columns: &mut Columns,
        at: [i32; 3],
        radius: f32,
        max_depth: i32,
    ) {
        let reach = java::f2i(radius.ceil());
        for x in at[0] - reach..=at[0] + reach {
            for z in at[2] - reach..=at[2] + reach {
                let [dx, dz] = [java::i2f(x - at[0]), java::i2f(z - at[2])];
                if dx * dx + dz * dz > radius * radius || columns.contains_key(&(x, z)) {
                    continue;
                }
                let Some(surface) = self.surface(ctx, [x, at[1], z], self.column_search) else {
                    continue;
                };
                let mut depth = 1;
                while depth < max_depth
                    && self.carvable.test(ctx.region, [x, surface[1] - depth, z])
                {
                    depth += 1;
                }
                let original = ctx.region.get(x, surface[1], z);
                let column = Column {
                    surface,
                    original,
                    depth: depth - 1,
                };
                columns.insert((x, z), column);
            }
        }
    }

    fn carve(&self, ctx: &mut Ctx, columns: &Columns, column: &Column, fill_level: i32) {
        let [x, top, z] = column.surface;
        let bottom = column.bottom();
        let mut carved = false;
        for y in (bottom..=top).rev() {
            let pos = [x, y, z];
            let fill = self
                .fill_block
                .get_optional(ctx.region, ctx.random, pos)
                .filter(|_| y <= fill_level);
            if fill.is_none() && wet_beside(ctx, pos) {
                break;
            }
            let placed = fill.unwrap_or(0);
            self.seal_sides(ctx, columns, column, pos, placed);
            ctx.region.set(x, y, z, placed);
            if fill.is_some() && y == bottom {
                self.seal(ctx, [x, y - 1, z], placed, column.original);
            }
            carved = true;
        }
        if carved
            && let Some(state) =
                self.surface_block
                    .get_optional(ctx.region, ctx.random, column.surface)
        {
            ctx.region.set(x, top, z, state);
        }
    }

    fn seal_sides(
        &self,
        ctx: &mut Ctx,
        columns: &Columns,
        column: &Column,
        pos: [i32; 3],
        placed: State,
    ) {
        for dir in Dir::HORIZONTAL {
            let next = dir.from(pos);
            let carved_too = columns
                .get(&(next[0], next[2]))
                .is_some_and(|c| c.contains(next[1]));
            if !carved_too {
                self.seal(ctx, next, placed, column.original);
            }
        }
    }

    /// Puts `original` where the barrier is open and the block is not already `placed`.
    fn seal(&self, ctx: &mut Ctx, pos: [i32; 3], placed: State, original: State) {
        if self.barrier.test(ctx.region, pos) {
            return;
        }
        let registry = &ctx.region.shared.registry;
        let found = ctx.region.get(pos[0], pos[1], pos[2]);
        if registry.block_index(found) != registry.block_index(placed) {
            ctx.region.set(pos[0], pos[1], pos[2], original);
        }
    }
}

fn wet_beside(ctx: &Ctx, pos: [i32; 3]) -> bool {
    Dir::HORIZONTAL.iter().any(|dir| {
        let [x, y, z] = dir.from(pos);
        ctx.region.has(x, y, z, flag::FLUID)
    })
}
