//! `vegetation_patch` and `waterlogged_vegetation_patch`.

use crate::vanilla::worldgen::math::java;
use std::sync::Arc;

use serde_json::Value;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::blockset::BlockSet;
use crate::vanilla::worldgen::features::java_set::java_set_order;
use crate::vanilla::worldgen::features::library::{Library, PlacedFeature};
use crate::vanilla::worldgen::features::placed::place_placed;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::provider::{IntProvider, bad};
use crate::vanilla::worldgen::features::state_provider::StateProvider;
use crate::vanilla::worldgen::random::RandomSource;

/// The config of a vegetation patch.
pub struct Patch {
    replaceable: BlockSet,
    ground: StateProvider,
    vegetation: Arc<PlacedFeature>,
    /// Towards the surface: down for a floor, up for a ceiling.
    inwards: Dir,
    depth: IntProvider,
    extra_bottom_chance: f32,
    vertical_range: i32,
    vegetation_chance: f32,
    xz_radius: IntProvider,
    extra_edge_chance: f32,
    waterlogged: bool,
}

impl Patch {
    pub(super) fn parse(lib: &Library, ty: &str, v: &Value) -> Result<Self, DataError> {
        let float = |k: &str| v[k].as_f64().map(java::d2f).ok_or_else(|| bad(k));
        Ok(Self {
            replaceable: BlockSet::parse(&v["replaceable"])?,
            ground: StateProvider::parse(lib, &v["ground_state"])?,
            vegetation: lib.placed_from(&v["vegetation_feature"])?,
            inwards: match v["surface"].as_str() {
                Some("floor") => Dir::Down,
                Some("ceiling") => Dir::Up,
                _ => return Err(bad("surface")),
            },
            depth: IntProvider::parse(&v["depth"])?,
            extra_bottom_chance: float("extra_bottom_block_chance")?,
            vertical_range: java::l2i(
                v["vertical_range"]
                    .as_i64()
                    .ok_or_else(|| bad("vertical_range"))?,
            ),
            vegetation_chance: float("vegetation_chance")?,
            xz_radius: IntProvider::parse(&v["xz_radius"])?,
            extra_edge_chance: float("extra_edge_column_chance")?,
            waterlogged: ty == "waterlogged_vegetation_patch",
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let x_radius = self.xz_radius.sample(ctx.random) + 1;
        let z_radius = self.xz_radius.sample(ctx.random) + 1;
        let mut surface = self.ground_patch(ctx, origin, x_radius, z_radius);
        if self.waterlogged {
            surface = flood(ctx, &surface);
        }
        for &pos in &surface {
            if self.vegetation_chance > 0.0 && ctx.random.next_float() < self.vegetation_chance {
                self.vegetate(ctx, pos);
            }
        }
        !surface.is_empty()
    }

    /// The ground positions, in the order Java's `HashSet` yields them.
    fn ground_patch(
        &self,
        ctx: &mut Ctx,
        origin: [i32; 3],
        x_radius: i32,
        z_radius: i32,
    ) -> Vec<[i32; 3]> {
        let mut surface = Vec::new();
        for dx in -x_radius..=x_radius {
            let x_edge = dx.abs() == x_radius;
            for dz in -z_radius..=z_radius {
                let z_edge = dz.abs() == z_radius;
                if x_edge && z_edge {
                    continue;
                }
                if (x_edge || z_edge)
                    && (self.extra_edge_chance == 0.0
                        || ctx.random.next_float() > self.extra_edge_chance)
                {
                    continue;
                }
                let start = [origin[0] + dx, origin[1], origin[2] + dz];
                surface.extend(self.column(ctx, start));
            }
        }
        java_set_order(&surface)
    }

    /// Finds the surface in one column and covers it with ground.
    fn column(&self, ctx: &mut Ctx, mut pos: [i32; 3]) -> Option<[i32; 3]> {
        let air = |ctx: &Ctx, p: [i32; 3]| ctx.region.is_air(p[0], p[1], p[2]);
        let outwards = self.inwards.opposite();
        for _ in 0..self.vertical_range {
            if !air(ctx, pos) {
                break;
            }
            pos = self.inwards.from(pos);
        }
        for _ in 0..self.vertical_range {
            if air(ctx, pos) {
                break;
            }
            pos = outwards.from(pos);
        }
        let below = self.inwards.from(pos);
        if !air(ctx, pos) || !ctx.region.is_sturdy(below, outwards) {
            return None;
        }
        let mut depth = self.depth.sample(ctx.random);
        if self.extra_bottom_chance > 0.0 && ctx.random.next_float() < self.extra_bottom_chance {
            depth += 1;
        }
        self.place_ground(ctx, below, depth).then_some(below)
    }

    fn place_ground(&self, ctx: &mut Ctx, mut pos: [i32; 3], depth: i32) -> bool {
        for i in 0..depth {
            let state = self.ground.get(ctx.region, ctx.random, pos);
            let below = ctx.region.get(pos[0], pos[1], pos[2]);
            let shared = &ctx.region.shared;
            if shared.registry.block_index(state) != shared.registry.block_index(below) {
                if !self.replaceable.contains(shared, below) {
                    return i != 0;
                }
                ctx.region.set(pos[0], pos[1], pos[2], state);
                pos = self.inwards.from(pos);
            }
        }
        true
    }

    fn vegetate(&self, ctx: &mut Ctx, pos: [i32; 3]) {
        // A waterlogged patch plants one block lower, inside the water.
        let at = if self.waterlogged {
            [pos[0], pos[1] - 1, pos[2]]
        } else {
            pos
        };
        let start = self.inwards.opposite().from(at);
        if place_placed(ctx, &self.vegetation, start, None) && self.waterlogged {
            let state = ctx.region.get(pos[0], pos[1], pos[2]);
            let wet = ctx
                .region
                .shared
                .registry
                .with(state, "waterlogged", "true");
            if wet != state {
                ctx.region.set(pos[0], pos[1], pos[2], wet);
            }
        }
    }
}

/// `WaterloggedVegetationPatchFeature`: the enclosed ground positions become water.
fn flood(ctx: &mut Ctx, surface: &[[i32; 3]]) -> Vec<[i32; 3]> {
    let around = [Dir::North, Dir::East, Dir::South, Dir::West, Dir::Down];
    let enclosed: Vec<[i32; 3]> = surface
        .iter()
        .copied()
        .filter(|&p| {
            around
                .iter()
                .all(|d| ctx.region.is_sturdy(d.from(p), d.opposite()))
        })
        .collect();
    let enclosed = java_set_order(&enclosed);
    if let Some(water) = ctx.region.shared.registry.default_state("minecraft:water") {
        for &[x, y, z] in &enclosed {
            ctx.region.set(x, y, z, water);
        }
    }
    enclosed
}
