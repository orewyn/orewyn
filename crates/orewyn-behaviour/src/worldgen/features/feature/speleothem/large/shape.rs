//! One large stalactite or stalagmite, and the wind that bends it.

use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::heightmap::Heightmap;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::provider::FloatProvider;
use crate::vanilla::worldgen::features::region::Region;
use crate::vanilla::worldgen::features::registry::{State, flag};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::math::{cos, sin};
use crate::vanilla::worldgen::random::RandomSource;

/// The offset that the wind gives each level of a column.
pub(super) struct Wind {
    origin_y: i32,
    speed: Option<(f64, f64)>,
    limit: i32,
}

impl Wind {
    pub(super) fn none() -> Self {
        Self {
            origin_y: 0,
            speed: None,
            limit: 0,
        }
    }

    pub(super) fn draw(ctx: &mut Ctx, origin_y: i32, speed: FloatProvider, limit: i32) -> Self {
        let speed = speed.sample(ctx.random);
        let direction = f64::from(ctx.random.next_float() * std::f32::consts::PI);
        let x = f64::from(cos(direction) * speed);
        let z = f64::from(sin(direction) * speed);
        Self {
            origin_y,
            speed: Some((x, z)),
            limit,
        }
    }

    fn offset(&self, [x, y, z]: [i32; 3]) -> [i32; 3] {
        let Some((sx, sz)) = self.speed else {
            return [x, y, z];
        };
        let dy = f64::from(self.origin_y - y);
        let shift = |s: f64| java::d2i((s * dy).floor()).max(-self.limit).min(self.limit);
        [x + shift(sx), y, z + shift(sz)]
    }
}

/// Air, water or lava.
fn hollow(region: &Region, [x, y, z]: [i32; 3]) -> bool {
    let state = region.get(x, y, z);
    let registry = &region.shared.registry;
    registry.has(state, flag::AIR)
        || matches!(registry.name(state), "minecraft:water" | "minecraft:lava")
}

/// Whether most of the circle is inside stone.
fn embedded(region: &Region, center: [i32; 3], radius: i32) -> bool {
    if hollow(region, center) {
        return false;
    }
    let step = 6.0 / java::i2f(radius);
    let mut angle = 0.0f32;
    while angle < std::f32::consts::PI * 2.0 {
        let dx = java::f2i(cos(f64::from(angle)) * java::i2f(radius));
        let dz = java::f2i(sin(f64::from(angle)) * java::i2f(radius));
        if hollow(region, [center[0] + dx, center[1], center[2] + dz]) {
            return false;
        }
        angle += step;
    }
    true
}

/// A column that is thick at its root and points towards `tip`.
pub(super) struct Cone {
    pub(super) root: [i32; 3],
    pub(super) tip: Dir,
    pub(super) radius: i32,
    pub(super) bluntness: f64,
    pub(super) scale: f64,
}

impl Cone {
    /// The height at a distance from the axis.
    fn height_at(&self, distance: f32) -> i32 {
        let radius = f64::from(self.radius);
        let r = f64::from(distance).max(self.bluntness) / radius * 0.384;
        let height = self.scale
            * (0.75 * r.powf(1.333_333_333_333_333_3)
                - r.powf(0.666_666_666_666_666_6)
                - 0.333_333_333_333_333_3 * r.ln());
        java::d2i(height.max(0.0) / 0.384 * radius)
    }

    /// Moves the root into stone, halving the radius when it does not fit.
    pub(super) fn settle(&mut self, region: &Region, wind: &Wind) -> bool {
        while self.radius > 1 {
            let mut root = self.root;
            for _ in 0..self.height_at(0.0).min(10) {
                let state = region.get(root[0], root[1], root[2]);
                if region.shared.registry.name(state) == "minecraft:lava" {
                    return false;
                }
                if embedded(region, wind.offset(root), self.radius) {
                    self.root = root;
                    return true;
                }
                root = self.tip.opposite().from(root);
            }
            self.radius /= 2;
        }
        false
    }

    pub(super) fn place(&self, ctx: &mut Ctx, wind: &Wind, base: State) {
        for dx in -self.radius..=self.radius {
            for dz in -self.radius..=self.radius {
                let distance = java::d2f(f64::from(dx * dx + dz * dz).sqrt());
                if distance > java::i2f(self.radius) {
                    continue;
                }
                let mut height = self.height_at(distance);
                if height <= 0 {
                    continue;
                }
                if f64::from(ctx.random.next_float()) < 0.2 {
                    let shorten = ctx.random.next_float() * (1.0 - 0.8) + 0.8;
                    height = java::f2i(java::i2f(height) * shorten);
                }
                let root = [self.root[0] + dx, self.root[1], self.root[2] + dz];
                self.fill(ctx, wind, base, root, height);
            }
        }
    }

    fn fill(&self, ctx: &mut Ctx, wind: &Wind, base: State, mut pos: [i32; 3], height: i32) {
        let top = if self.tip == Dir::Up {
            ctx.region.height(Heightmap::WorldSurfaceWg, pos[0], pos[2])
        } else {
            i32::MAX
        };
        let mut been_out = false;
        for _ in 0..height {
            if pos[1] >= top {
                break;
            }
            let at = wind.offset(pos);
            if hollow(ctx.region, at) {
                been_out = true;
                ctx.region.set(at[0], at[1], at[2], base);
            } else if been_out {
                let state = ctx.region.get(at[0], at[1], at[2]);
                let shared = &ctx.region.shared;
                let name = shared.registry.name(state);
                if shared
                    .blocks
                    .contains("minecraft:base_stone_overworld", name)
                {
                    break;
                }
            }
            pos = self.tip.from(pos);
        }
    }
}
