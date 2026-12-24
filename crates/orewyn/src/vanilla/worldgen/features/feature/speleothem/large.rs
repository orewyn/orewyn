//! `large_speleothem`: thick columns that meet the walls of a cave.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

mod shape;

use self::shape::{Cone, Wind};
use super::{empty_or_water, open_at};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::blockset::{BlockSet, parse_state};
use crate::vanilla::worldgen::features::column_scan::scan_end;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::provider::{
    FloatProvider, IntProvider, bad, random_between,
};
use crate::vanilla::worldgen::features::region::Region;
use crate::vanilla::worldgen::features::registry::State;

/// The config of `large_speleothem`.
pub struct Large {
    pub(super) base: State,
    replaceable: BlockSet,
    search_range: i32,
    radius: IntProvider,
    height_scale: FloatProvider,
    ratio: f32,
    stalactite_bluntness: FloatProvider,
    stalagmite_bluntness: FloatProvider,
    wind_speed: FloatProvider,
    min_wind_radius: i32,
    min_wind_bluntness: f32,
}

impl Large {
    pub(in crate::vanilla::worldgen::features::feature) fn parse(
        lib: &Library,
        v: &Value,
    ) -> Result<Self, DataError> {
        let float = |k: &str| v[k].as_f64().map(java::d2f).ok_or_else(|| bad(k));
        let int = |k: &str| v[k].as_i64().map(java::l2i).ok_or_else(|| bad(k));
        let provider = |k: &str| FloatProvider::parse(&v[k]);
        Ok(Self {
            base: parse_state(&lib.shared.registry, &v["base_block"])?,
            replaceable: BlockSet::parse(&v["replaceable_blocks"])?,
            search_range: java::l2i(v["floor_to_ceiling_search_range"].as_i64().unwrap_or(30)),
            radius: IntProvider::parse(&v["column_radius"])?,
            height_scale: provider("height_scale")?,
            ratio: float("max_column_radius_to_cave_height_ratio")?,
            stalactite_bluntness: provider("stalactite_bluntness")?,
            stalagmite_bluntness: provider("stalagmite_bluntness")?,
            wind_speed: provider("wind_speed")?,
            min_wind_radius: int("min_radius_for_wind")?,
            min_wind_bluntness: float("min_bluntness_for_wind")?,
        })
    }

    /// The floor and ceiling around an open position, when both are base blocks or lava.
    fn range(&self, region: &Region, origin: [i32; 3]) -> Option<(i32, i32)> {
        if !open_at(region, origin) {
            return None;
        }
        let edge = |r: &Region, s: State| {
            let shared = &r.shared;
            shared.registry.block_index(s) == shared.registry.block_index(self.base)
                || self.replaceable.contains(shared, s)
                || shared.registry.name(s) == "minecraft:lava"
        };
        let range = self.search_range;
        let ceiling = scan_end(region, origin, 1, range, &empty_or_water, &edge);
        let floor = scan_end(region, origin, -1, range, &empty_or_water, &edge);
        floor.zip(ceiling)
    }

    pub(in crate::vanilla::worldgen::features::feature) fn place(
        &self,
        ctx: &mut Ctx,
        origin: [i32; 3],
    ) -> bool {
        if !open_at(ctx.region, origin) {
            return false;
        }
        let Some((floor, ceiling)) = self.range(ctx.region, origin) else {
            return false;
        };
        let height = ceiling - floor - 1;
        if height < 4 {
            return false;
        }
        let (min, max) = (self.radius.min_inclusive(), self.radius.max_inclusive());
        let widest = java::f2i(java::i2f(height) * self.ratio).clamp(min, max);
        let radius = random_between(ctx.random, min, widest);
        let [x, _, z] = origin;
        let hanging = [x, ceiling - 1, z];
        let mut top = self.cone(ctx, hanging, Dir::Down, radius, self.stalactite_bluntness);
        let standing = [x, floor + 1, z];
        let mut bottom = self.cone(ctx, standing, Dir::Up, radius, self.stalagmite_bluntness);
        let suits = |c: &Cone| {
            c.radius >= self.min_wind_radius && c.bluntness >= f64::from(self.min_wind_bluntness)
        };
        let wind = if suits(&top) && suits(&bottom) {
            Wind::draw(ctx, origin[1], self.wind_speed, 16 - radius)
        } else {
            Wind::none()
        };
        let top_fits = top.settle(ctx.region, &wind);
        let bottom_fits = bottom.settle(ctx.region, &wind);
        if top_fits {
            top.place(ctx, &wind, self.base);
        }
        if bottom_fits {
            bottom.place(ctx, &wind, self.base);
        }
        true
    }

    fn cone(
        &self,
        ctx: &mut Ctx,
        root: [i32; 3],
        tip: Dir,
        radius: i32,
        bluntness: FloatProvider,
    ) -> Cone {
        let bluntness = f64::from(bluntness.sample(ctx.random));
        let scale = f64::from(self.height_scale.sample(ctx.random));
        Cone {
            root,
            tip,
            radius,
            bluntness,
            scale,
        }
    }
}
