//! One column of a cluster: the pool, the base blocks and the two speleothems.

use super::cluster::{Cluster, Draw, Mode};
use super::{Tip, lava_at, water_at};
use crate::vanilla::worldgen::features::column_scan::scan_end;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::provider::{clamped_normal, random_between};
use crate::vanilla::worldgen::features::region::Region;
use crate::vanilla::worldgen::features::registry::{State, flag};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::RandomSource;

/// The surfaces of a column: the Y of the first solid block below and above.
#[derive(Clone, Copy)]
struct Surfaces {
    floor: Option<i32>,
    ceiling: Option<i32>,
}

impl Cluster {
    fn surfaces(&self, region: &Region, pos: [i32; 3]) -> Option<Surfaces> {
        let water = self.options.water;
        let inside = move |r: &Region, s: State| {
            let registry = &r.shared.registry;
            registry.has(s, flag::AIR) || (water && registry.name(s) == "minecraft:water")
        };
        let edge = |r: &Region, s: State| {
            let registry = &r.shared.registry;
            !registry.has(s, flag::AIR) && registry.name(s) != "minecraft:water"
        };
        if !inside(region, region.get(pos[0], pos[1], pos[2])) {
            return None;
        }
        Some(Surfaces {
            ceiling: scan_end(region, pos, 1, self.search_range, &inside, &edge),
            floor: scan_end(region, pos, -1, self.search_range, &inside, &edge),
        })
    }

    /// `placeColumn`: `spot` is the distance from the centre and the chance of a speleothem.
    pub(super) fn column(&self, ctx: &mut Ctx, pos: [i32; 3], spot: (i32, f64), draw: Draw) {
        let (distance, chance) = spot;
        let Some(scanned) = self.surfaces(ctx.region, pos) else {
            return;
        };
        let mut used = Surfaces {
            floor: scanned.floor.filter(|_| self.options.mode != Mode::Ceiling),
            ceiling: scanned.ceiling.filter(|_| self.options.mode != Mode::Floor),
        };
        if used.floor.is_none() && used.ceiling.is_none() {
            return;
        }
        if ctx.random.next_float() < draw.wetness
            && let Some(floor) = used.floor
            && self.can_hold_pool(ctx, [pos[0], floor, pos[2]])
        {
            used.floor = Some(floor - 1);
            if let Some(water) = ctx.region.shared.registry.default_state("minecraft:water") {
                ctx.region.set(pos[0], floor, pos[2], water);
            }
        }
        let open_height = |s: Surfaces| Some(s.ceiling? - s.floor? - 1);
        let both = self.options.mode == Mode::Both;
        let tallest = match open_height(scanned) {
            Some(h) if !both => draw.height.min(h),
            _ => draw.height,
        };
        let mut up = 0;
        let want = ctx.random.next_double() < chance;
        if let Some(ceiling) = used.ceiling
            && want
            && !lava_at(ctx.region, [pos[0], ceiling, pos[2]])
        {
            self.bases(ctx, [pos[0], ceiling, pos[2]], Dir::Up);
            let max = match used.floor {
                Some(floor) if both => draw.height.min(ceiling - floor),
                _ => tallest,
            };
            up = self.length(ctx, distance, draw.density, max);
        }
        let mut down = 0;
        let want = ctx.random.next_double() < chance;
        if let Some(floor) = used.floor
            && want
            && !lava_at(ctx.region, [pos[0], floor, pos[2]])
        {
            self.bases(ctx, [pos[0], floor, pos[2]], Dir::Down);
            down = if used.ceiling.is_some() {
                let d = self.max_difference;
                (up + random_between(ctx.random, -d, d)).max(0)
            } else {
                self.length(ctx, distance, draw.density, tallest)
            };
        }
        self.grow_both(ctx, pos, used, (up, down));
    }

    /// Fits the two lengths into the gap and grows them.
    fn grow_both(&self, ctx: &mut Ctx, pos: [i32; 3], s: Surfaces, lengths: (i32, i32)) {
        let [x, _, z] = pos;
        let (mut hanging, mut standing) = lengths;
        if let (Some(ceiling), Some(floor)) = (s.ceiling, s.floor)
            && ceiling - hanging <= floor + standing
        {
            let lowest = (ceiling - hanging).max(floor + 1);
            let highest = (floor + standing).min(ceiling - 1);
            let bottom = random_between(ctx.random, lowest, highest + 1);
            hanging = ceiling - bottom;
            standing = bottom - 1 - floor;
        }
        let water = self.options.water;
        let fits = |ctx: &Ctx, mut at: [i32; 3], dir: Dir, wanted: i32| {
            let mut length = 0;
            while length < wanted {
                let [ax, ay, az] = at;
                let ok = ctx.region.is_air(ax, ay, az) || (water && water_at_block(ctx.region, at));
                if !ok {
                    break;
                }
                length += 1;
                at = dir.from(at);
            }
            length
        };
        if let Some(ceiling) = s.ceiling {
            hanging = fits(ctx, [x, ceiling - 1, z], Dir::Down, hanging);
        }
        if let Some(floor) = s.floor {
            standing = fits(ctx, [x, floor + 1, z], Dir::Up, standing);
        }
        let merge = ctx.random.next_boolean()
            && hanging > 0
            && standing > 0
            && s.ceiling.zip(s.floor).map(|(c, f)| c - f - 1) == Some(hanging + standing);
        let how = Tip {
            merged: merge,
            attached: self.options.attached,
        };
        if let Some(ceiling) = s.ceiling {
            self.blocks
                .grow(ctx, [x, ceiling - 1, z], Dir::Down, hanging, how);
        }
        if let Some(floor) = s.floor {
            self.blocks
                .grow(ctx, [x, floor + 1, z], Dir::Up, standing, how);
        }
    }

    /// Turns the surface into base blocks.
    fn bases(&self, ctx: &mut Ctx, mut pos: [i32; 3], dir: Dir) {
        for _ in 0..self.thickness.sample(ctx.random) {
            if !self.blocks.place_base(ctx, pos) {
                return;
            }
            pos = dir.from(pos);
        }
    }

    /// `getSpeleothemHeight`: longer near the centre.
    fn length(&self, ctx: &mut Ctx, distance: i32, density: f32, max: i32) -> i32 {
        if ctx.random.next_float() > density {
            return 0;
        }
        let t = (f64::from(distance) / f64::from(self.bias_distance)).clamp(0.0, 1.0);
        let top = f64::from(max) / 2.0;
        let mean = java::d2f(top + t * (0.0 - top));
        java::f2i(clamped_normal(
            ctx.random,
            mean,
            java::i2f(self.deviation),
            (0.0, java::i2f(max)),
        ))
    }

    /// `canPlacePool`: stone or water on every side and below, and no water above.
    fn can_hold_pool(&self, ctx: &Ctx, pos: [i32; 3]) -> bool {
        let [x, y, z] = pos;
        let state = ctx.region.get(x, y, z);
        let shared = &ctx.region.shared;
        let block = shared.registry.block_index(state);
        if shared.registry.name(state) == "minecraft:water"
            || block == shared.registry.block_index(self.blocks.base)
            || block == shared.registry.block_index(self.blocks.pointed)
            || water_at(ctx.region, Dir::Up.from(pos))
        {
            return false;
        }
        Dir::HORIZONTAL.iter().chain(&[Dir::Down]).all(|d| {
            let at = d.from(pos);
            let state = ctx.region.get(at[0], at[1], at[2]);
            shared.blocks.contains(
                "minecraft:base_stone_overworld",
                shared.registry.name(state),
            ) || water_at(ctx.region, at)
        })
    }
}

fn water_at_block(region: &Region, [x, y, z]: [i32; 3]) -> bool {
    region.shared.registry.name(region.get(x, y, z)) == "minecraft:water"
}
