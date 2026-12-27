//! The points that shape a geode, and the layers they make.

use super::Geode;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::registry::flag;
use crate::vanilla::worldgen::noise::{Noise, NoiseStack, NormalNoise};
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// What the draws before the block loop decide.
pub(super) struct Shape {
    points: Vec<([i32; 3], i32)>,
    cracks: Vec<[i32; 3]>,
    noise: NoiseStack,
    /// The thresholds of the inner air, inner, middle and outer layers.
    thresholds: [f64; 4],
    crack_threshold: f64,
    has_crack: bool,
}

/// `1 / sqrt(distance squared + offset)`.
fn pull(a: [i32; 3], b: [i32; 3], offset: i32) -> f64 {
    let squared: i32 = (0..3).map(|i| (a[i] - b[i]) * (a[i] - b[i])).sum();
    1.0 / (f64::from(squared) + f64::from(offset)).sqrt()
}

impl Shape {
    /// `None` when too many points are in air or invalid blocks.
    pub(super) fn draw(geode: &Geode, ctx: &mut Ctx, origin: [i32; 3]) -> Option<Self> {
        let count = geode.points.sample(ctx.random);
        let noise =
            NormalNoise::create_parity(-4, &[1.0])?.create(&mut LegacyRandom::new(ctx.region.seed));
        let adjust = f64::from(count) / f64::from(geode.wall_distance.max_inclusive());
        let [filling, inner, middle, outer] = geode.layers;
        let thresholds = [
            1.0 / filling.sqrt(),
            1.0 / (inner + adjust).sqrt(),
            1.0 / (middle + adjust).sqrt(),
            1.0 / (outer + adjust).sqrt(),
        ];
        let extra = if count > 3 { adjust } else { 0.0 };
        let crack_threshold =
            1.0 / (geode.crack_size + ctx.random.next_double() / 2.0 + extra).sqrt();
        let has_crack = f64::from(ctx.random.next_float()) < geode.crack_chance;
        let points = points(geode, ctx, origin, count)?;
        let cracks = if has_crack {
            crack_points(ctx, origin, count)
        } else {
            Vec::new()
        };
        Some(Self {
            points,
            cracks,
            noise,
            thresholds,
            crack_threshold,
            has_crack,
        })
    }
}

fn points(
    geode: &Geode,
    ctx: &mut Ctx,
    origin: [i32; 3],
    count: i32,
) -> Option<Vec<([i32; 3], i32)>> {
    let mut points = Vec::new();
    let mut invalid = 0;
    for _ in 0..count {
        let x = geode.wall_distance.sample(ctx.random);
        let y = geode.wall_distance.sample(ctx.random);
        let z = geode.wall_distance.sample(ctx.random);
        let pos = [origin[0] + x, origin[1] + y, origin[2] + z];
        let state = ctx.region.get(pos[0], pos[1], pos[2]);
        if ctx.region.shared.registry.has(state, flag::AIR)
            || geode.invalid.contains(&ctx.region.shared, state)
        {
            invalid += 1;
            if invalid > geode.invalid_threshold {
                return None;
            }
        }
        points.push((pos, geode.point_offset.sample(ctx.random)));
    }
    Some(points)
}

fn crack_points(ctx: &mut Ctx, origin: [i32; 3], count: i32) -> Vec<[i32; 3]> {
    let side = ctx.random.next_int_bounded(4);
    let far = count * 2 + 1;
    let (dx, dz) = match side {
        0 => (far, 0),
        1 => (0, far),
        2 => (far, far),
        _ => (0, 0),
    };
    [7, 5, 1]
        .iter()
        .map(|dy| [origin[0] + dx, origin[1] + dy, origin[2] + dz])
        .collect()
}

impl Geode {
    /// Builds the layers; returns where crystals may grow.
    pub(super) fn shell(&self, ctx: &mut Ctx, shape: &Shape, origin: [i32; 3]) -> Vec<[i32; 3]> {
        let (min, max) = self.offsets;
        let mut crystals = Vec::new();
        for dz in min..=max {
            for dy in min..=max {
                for dx in min..=max {
                    let pos = [origin[0] + dx, origin[1] + dy, origin[2] + dz];
                    self.cell(ctx, shape, pos, &mut crystals);
                }
            }
        }
        crystals
    }

    fn cell(&self, ctx: &mut Ctx, shape: &Shape, pos: [i32; 3], crystals: &mut Vec<[i32; 3]>) {
        let [x, y, z] = pos.map(f64::from);
        let jitter = f64::from(shape.noise.get3(x, y, z)) * self.noise_multiplier;
        let mut density = 0.0;
        for &(point, offset) in &shape.points {
            density += pull(pos, point, offset) + jitter;
        }
        let [air, inner, middle, outer] = shape.thresholds;
        if density < outer {
            return;
        }
        if density >= air {
            let state = self.filling.get(ctx.region, ctx.random, pos);
            self.safe_set(ctx, pos, state);
            return;
        }
        let mut crack = 0.0;
        for &point in &shape.cracks {
            crack += pull(pos, point, self.crack_offset) + jitter;
        }
        if shape.has_crack && crack >= shape.crack_threshold {
            // ponytail: fluids next to the crack get no tick. Upgrade path: scheduled ticks.
            self.safe_set(ctx, pos, 0);
        } else if density >= inner {
            self.inner_cell(ctx, pos, crystals);
        } else {
            let provider = if density >= middle {
                &self.middle
            } else {
                &self.outer
            };
            let state = provider.get(ctx.region, ctx.random, pos);
            self.safe_set(ctx, pos, state);
        }
    }

    fn inner_cell(&self, ctx: &mut Ctx, pos: [i32; 3], crystals: &mut Vec<[i32; 3]>) {
        let alternate = ctx.random.next_float() < self.alternate_chance;
        let provider = if alternate {
            &self.alternate_inner
        } else {
            &self.inner
        };
        let state = provider.get(ctx.region, ctx.random, pos);
        self.safe_set(ctx, pos, state);
        if (!self.require_alternate || alternate) && ctx.random.next_float() < self.potential_chance
        {
            crystals.push(pos);
        }
    }
}
