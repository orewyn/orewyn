//! The body of a berg: radii, distances and blocks.

use super::{Berg, Iceberg};
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::registry::flag;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::math::{strict_cos, strict_sin};
use crate::vanilla::worldgen::random::RandomSource;

pub(super) fn radius_round(ctx: &mut Ctx, dy: i32, height: i32, width: i32) -> i32 {
    let k = 3.5 - ctx.random.next_float();
    let mut scale = (1.0 - java::i2f(dy * dy) / (java::i2f(height) * k)) * java::i2f(width);
    if height > 15 + ctx.random.next_int_bounded(5) {
        let low = if dy < 3 + ctx.random.next_int_bounded(6) {
            dy / 2
        } else {
            dy
        };
        scale = (1.0 - java::i2f(low) / (java::i2f(height) * k * 0.4)) * java::i2f(width);
    }
    java::f2i((scale / 2.0).ceil())
}

pub(super) fn radius_steep(ctx: &mut Ctx, dy: i32, height: i32, width: i32) -> i32 {
    let k = 1.0 + ctx.random.next_float() / 2.0;
    let scale = (1.0 - java::i2f(dy) / (java::i2f(height) * k)) * java::i2f(width);
    java::f2i((scale / 2.0).ceil())
}

pub(super) fn ellipse_distance(dx: i32, dz: i32, a: i32, c: i32, angle: f64) -> f64 {
    let (x, z) = (f64::from(dx), f64::from(dz));
    let (cos, sin) = (strict_cos(angle), strict_sin(angle));
    let along = (x * cos - z * sin) / f64::from(a);
    let across = (x * sin + z * cos) / f64::from(c);
    along * along + across * across - 1.0
}

pub(super) fn is_iceberg(name: &str) -> bool {
    matches!(
        name,
        "minecraft:packed_ice" | "minecraft:snow_block" | "minecraft:blue_ice"
    )
}

pub(super) fn name<'a>(ctx: &'a Ctx, [x, y, z]: [i32; 3]) -> &'a str {
    ctx.region.shared.registry.name(ctx.region.get(x, y, z))
}

pub(super) fn set(ctx: &mut Ctx, [x, y, z]: [i32; 3], block: &str) {
    if let Some(state) = ctx.region.shared.registry.default_state(block) {
        ctx.region.set(x, y, z, state);
    }
}

impl Iceberg {
    /// The part above the water.
    pub(super) fn body(&self, ctx: &mut Ctx, berg: &Berg) {
        let a = if berg.ellipse { berg.a } else { 11 };
        for dx in -a..a {
            for dz in -a..a {
                for dy in 0..berg.over {
                    let radius = if berg.ellipse {
                        let scale = (1.0 - java::i2f(dy * dy) / java::i2f(berg.over))
                            * java::i2f(berg.width);
                        java::f2i((scale / 2.0).ceil())
                    } else {
                        radius_round(ctx, dy, berg.over, berg.width)
                    };
                    if berg.ellipse || dx < radius {
                        self.block(ctx, berg, [dx, dy, dz], (berg.over, radius, a));
                    }
                }
            }
        }
    }

    /// The part below the water.
    pub(super) fn keel(&self, ctx: &mut Ctx, berg: &Berg) {
        let a = if berg.ellipse { berg.a } else { 11 };
        for dx in -a..a {
            for dz in -a..a {
                for dy in (-berg.under + 1..0).rev() {
                    let wide = if berg.ellipse {
                        let shrink = 1.0 - java::i2f(dy * dy) / (java::i2f(berg.under) * 8.0);
                        java::f2i((java::i2f(a) * shrink).ceil())
                    } else {
                        a
                    };
                    let radius = radius_steep(ctx, -dy, berg.under, berg.width);
                    if dx < radius {
                        self.block(ctx, berg, [dx, dy, dz], (berg.under, radius, wide));
                    }
                }
            }
        }
    }

    /// Places one block of an iceberg: `shape` is the height, radius and half axis at this level.
    fn block(&self, ctx: &mut Ctx, berg: &Berg, at: [i32; 3], shape: (i32, i32, i32)) {
        let [dx, dy, dz] = at;
        let (height, radius, a) = shape;
        let distance = if berg.ellipse {
            let mut c = berg.c;
            if dy > 0 && height - dy <= 3 {
                c -= 4 - (height - dy);
            }
            ellipse_distance(dx, dz, a, c, berg.angle)
        } else {
            let off = 10.0 * ctx.random.next_float().clamp(0.2, 0.8) / java::i2f(radius);
            f64::from(off) + f64::from(dx * dx) + f64::from(dz * dz) - f64::from(radius * radius)
        };
        if distance >= 0.0 {
            return;
        }
        let limit = if berg.ellipse {
            -0.5
        } else {
            f64::from(-6 - ctx.random.next_int_bounded(3))
        };
        if distance > limit && ctx.random.next_double() > 0.9 {
            return;
        }
        let pos = [
            berg.origin[0] + dx,
            berg.origin[1] + dy,
            berg.origin[2] + dz,
        ];
        self.ice(ctx, berg, pos, height - dy, height);
    }

    fn ice(&self, ctx: &mut Ctx, berg: &Berg, pos: [i32; 3], below_top: i32, height: i32) {
        let [x, y, z] = pos;
        let water = name(ctx, pos) == "minecraft:water";
        let open = ctx.region.has(x, y, z, flag::AIR)
            || water
            || matches!(name(ctx, pos), "minecraft:snow_block" | "minecraft:ice");
        if !open {
            return;
        }
        let random = !berg.ellipse || ctx.random.next_double() > 0.05;
        let divisor = if berg.ellipse { 3 } else { 2 };
        if berg.snow_on_top
            && !water
            && f64::from(below_top)
                <= f64::from(ctx.random.next_int_bounded((height / divisor).max(1)))
                    + f64::from(height) * 0.6
            && random
        {
            set(ctx, pos, "minecraft:snow_block");
        } else {
            ctx.region.set(x, y, z, self.state);
        }
    }

    /// Removes overhangs and lone pillars.
    pub(super) fn smooth(ctx: &mut Ctx, berg: &Berg) {
        let a = if berg.ellipse { berg.a } else { berg.width / 2 };
        for dx in -a..=a {
            for dz in -a..=a {
                for dy in 0..=berg.over {
                    let pos = [
                        berg.origin[0] + dx,
                        berg.origin[1] + dy,
                        berg.origin[2] + dz,
                    ];
                    smooth_at(ctx, pos);
                }
            }
        }
    }
}

fn smooth_at(ctx: &mut Ctx, pos: [i32; 3]) {
    let [x, y, z] = pos;
    let here = name(ctx, pos);
    let ice = is_iceberg(here);
    if !ice && here != "minecraft:snow" {
        return;
    }
    if ctx.region.is_air(x, y - 1, z) {
        set(ctx, pos, "minecraft:air");
        set(ctx, [x, y + 1, z], "minecraft:air");
    } else if ice {
        let open = [[x - 1, y, z], [x + 1, y, z], [x, y, z - 1], [x, y, z + 1]]
            .iter()
            .filter(|&&p| !is_iceberg(name(ctx, p)))
            .count();
        if open >= 3 {
            set(ctx, pos, "minecraft:air");
        }
    }
}
