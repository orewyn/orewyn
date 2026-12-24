//! `underwater_magma`.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::column_scan::scan_end;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::provider::bad;
use crate::vanilla::worldgen::features::region::Region;
use crate::vanilla::worldgen::features::registry::{State, flag};
use crate::vanilla::worldgen::random::RandomSource;

/// The config of `underwater_magma`.
pub struct Magma {
    search_range: i32,
    radius: i32,
    chance: f32,
}

fn is_water(region: &Region, state: State) -> bool {
    region.shared.registry.name(state) == "minecraft:water"
}

/// `isValidPlacement`: not water or air, and every face but the top one covered.
// ponytail: a face counts as covered only for solid render blocks, not for blocks whose occlusion
// shape fills one face. Upgrade path: a flag per face in `BlockReport.java`.
fn hidden(region: &Region, pos: [i32; 3]) -> bool {
    let state = region.get(pos[0], pos[1], pos[2]);
    if is_water(region, state) || region.shared.registry.has(state, flag::AIR) {
        return false;
    }
    let covers = |p: [i32; 3]| region.has(p[0], p[1], p[2], flag::SOLID_RENDER);
    covers(Dir::Down.from(pos)) && Dir::HORIZONTAL.iter().all(|d| covers(d.from(pos)))
}

impl Magma {
    pub(super) fn parse(v: &Value) -> Result<Self, DataError> {
        let int = |k: &str| v[k].as_i64().map(java::l2i).ok_or_else(|| bad(k));
        Ok(Self {
            search_range: int("floor_search_range")?,
            radius: int("placement_radius_around_floor")?,
            chance: java::d2f(
                v["placement_probability_per_valid_position"]
                    .as_f64()
                    .ok_or_else(|| bad("probability"))?,
            ),
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let [x, y, z] = origin;
        if !is_water(ctx.region, ctx.region.get(x, y, z)) {
            return false;
        }
        let edge = |r: &Region, s: State| !is_water(r, s);
        let Some(floor) = scan_end(ctx.region, origin, -1, self.search_range, &is_water, &edge)
        else {
            return false;
        };
        let Some(magma) = ctx
            .region
            .shared
            .registry
            .default_state("minecraft:magma_block")
        else {
            return false;
        };
        let r = self.radius;
        let mut placed = false;
        for dz in -r..=r {
            for dy in -r..=r {
                for dx in -r..=r {
                    let pos = [x + dx, floor + dy, z + dz];
                    if ctx.random.next_float() < self.chance && hidden(ctx.region, pos) {
                        ctx.region.set(pos[0], pos[1], pos[2], magma);
                        placed = true;
                    }
                }
            }
        }
        placed
    }
}
