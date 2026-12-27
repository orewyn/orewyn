//! `ore` and `scattered_ore`.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use crate::vanilla::worldgen::features::feature::Ctx;

mod blob;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::blockset::parse_state;
use crate::vanilla::worldgen::features::heightmap::Heightmap;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::predicate::{Dir, RuleTest};
use crate::vanilla::worldgen::features::provider::bad;
use crate::vanilla::worldgen::features::region::Region;
use crate::vanilla::worldgen::features::registry::{State, flag};
use crate::vanilla::worldgen::math::{strict_cos, strict_sin};
use crate::vanilla::worldgen::random::{RandomSource, WorldgenRandom};

/// The config of `ore` and `scattered_ore`.
pub struct Ore {
    targets: Vec<(RuleTest, State)>,
    size: i32,
    discard_chance: f32,
}

impl Ore {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        let mut targets = Vec::new();
        for t in v["targets"].as_array().ok_or_else(|| bad("targets"))? {
            targets.push((
                RuleTest::parse(&lib.shared.registry, &t["target"])?,
                parse_state(&lib.shared.registry, &t["state"])?,
            ));
        }
        Ok(Self {
            targets,
            size: java::l2i(v["size"].as_i64().unwrap_or(0)),
            discard_chance: java::d2f(v["discard_chance_on_air_exposure"].as_f64().unwrap_or(0.0)),
        })
    }

    /// Whether an ore next to air is skipped.
    fn check_air_exposure(
        &self,
        region: &Region,
        random: &mut WorldgenRandom,
        pos: [i32; 3],
    ) -> bool {
        let skip = if self.discard_chance <= 0.0 {
            true
        } else if self.discard_chance >= 1.0 {
            false
        } else {
            random.next_float() >= self.discard_chance
        };
        if skip {
            return true;
        }
        !Dir::ALL.iter().any(|d| {
            let p = d.from(pos);
            region.has(p[0], p[1], p[2], flag::AIR)
        })
    }

    /// Places a scattered ore vein.
    pub(super) fn place_scattered(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let tries = ctx.random.next_int_bounded(self.size + 1);
        for i in 0..tries {
            let max = i.min(7);
            let axis = |random: &mut WorldgenRandom| {
                let d = random.next_float() - random.next_float();
                java::f2i((d * java::i2f(max) + 0.5).floor())
            };
            let (dx, dy, dz) = (axis(ctx.random), axis(ctx.random), axis(ctx.random));
            let pos = [origin[0] + dx, origin[1] + dy, origin[2] + dz];
            let state = ctx.region.get(pos[0], pos[1], pos[2]);
            for (test, replace) in &self.targets {
                if test.test(ctx.region, state, pos[1], ctx.random) {
                    if self.check_air_exposure(ctx.region, ctx.random, pos) {
                        ctx.region.set(pos[0], pos[1], pos[2], *replace);
                    }
                    break;
                }
            }
        }
        true
    }

    /// Places an ore vein.
    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let random = &mut *ctx.random;
        let dir = random.next_float() * std::f32::consts::PI;
        let spread_xy = java::i2f(self.size) / 8.0;
        let max_radius = java::f2i(f32::midpoint(java::i2f(self.size) / 16.0 * 2.0, 1.0).ceil());
        let s = strict_sin(f64::from(dir)) * f64::from(spread_xy);
        let c = strict_cos(f64::from(dir)) * f64::from(spread_xy);
        let (ox, oy, oz) = (
            f64::from(origin[0]),
            f64::from(origin[1]),
            f64::from(origin[2]),
        );
        let (x0, x1, z0, z1) = (ox + s, ox - s, oz + c, oz - c);
        let y0 = oy + f64::from(random.next_int_bounded(3) - 2);
        let y1 = oy + f64::from(random.next_int_bounded(3) - 2);
        let ceil_spread = java::f2i(spread_xy.ceil());
        let x_start = origin[0] - ceil_spread - max_radius;
        let y_start = origin[1] - 2 - max_radius;
        let z_start = origin[2] - ceil_spread - max_radius;
        let size_xz = 2 * (ceil_spread + max_radius);
        if !any_height_matches(
            ctx.region,
            x_start,
            z_start,
            x_start + size_xz - 1,
            z_start + size_xz - 1,
            y_start,
        ) {
            return false;
        }
        self.do_place(ctx, [x0, x1, z0, z1, y0, y1], (x_start, z_start, size_xz))
    }

    fn do_place(&self, ctx: &mut Ctx, line: [f64; 6], grid: (i32, i32, i32)) -> bool {
        let (data, max_radius) = self.blob_spheres(ctx.random, line);
        let data = self.prune(data, line, max_radius);
        let heights = (ctx.region.min_y(), ctx.region.max_y());
        let columns = self.columns(&data, grid, heights);
        self.write_columns(ctx, &columns, grid)
    }
}

/// `anyHeightMatches(OCEAN_FLOOR_WG, ..., requiredMinY, MAX)`.
fn any_height_matches(
    region: &mut Region,
    min_x: i32,
    min_z: i32,
    max_x: i32,
    max_z: i32,
    min_y: i32,
) -> bool {
    for z in min_z..=max_z {
        for x in min_x..=max_x {
            if region.height(Heightmap::OceanFloorWg, x, z) >= min_y {
                return true;
            }
        }
    }
    false
}
