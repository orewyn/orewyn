//! The bite that some bergs have taken out of them.

use super::Berg;
use super::blocks::{ellipse_distance, is_iceberg, name, radius_round, radius_steep, set};
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::random::RandomSource;

/// One side's offset of the cut from the berg's centre.
fn offset(ctx: &mut Ctx, width: i32) -> i32 {
    let near = ctx.random.next_int_bounded((width / 2 - 2).max(1));
    if ctx.random.next_boolean() {
        width / 2 + 1 - ctx.random.next_int_bounded((width - width / 2 - 1).max(1))
    } else {
        near
    }
}

/// Cuts a part out of the iceberg.
pub(super) fn cut_out(ctx: &mut Ctx, berg: &Berg) {
    let sign_x = if ctx.random.next_boolean() { -1 } else { 1 };
    let sign_z = if ctx.random.next_boolean() { -1 } else { 1 };
    let mut x = offset(ctx, berg.width);
    let mut z = offset(ctx, berg.width);
    if berg.ellipse {
        x = ctx.random.next_int_bounded((berg.a - 5).max(1));
        z = x;
    }
    let local = (sign_x * x, sign_z * z);
    let angle = if berg.ellipse {
        berg.angle + std::f64::consts::PI / 2.0
    } else {
        ctx.random.next_double() * 2.0 * std::f64::consts::PI
    };
    for dy in 0..berg.over - 3 {
        let radius = radius_round(ctx, dy, berg.over, berg.width);
        carve(ctx, berg, (radius, dy, false), angle, local);
    }
    // Vanilla draws the bottom of the loop again on every step.
    let mut dy = -1;
    while dy > -berg.over + ctx.random.next_int_bounded(5) {
        let radius = radius_steep(ctx, -dy, berg.over, berg.width);
        carve(ctx, berg, (radius, dy, true), angle, local);
        dy -= 1;
    }
}

/// Cuts one level; `level` is the radius, height and whether it is under water.
fn carve(ctx: &mut Ctx, berg: &Berg, level: (i32, i32, bool), angle: f64, local: (i32, i32)) {
    let (radius, dy, under_water) = level;
    let a = radius + 1 + berg.a / 3;
    let c = (radius - 3).min(3) + berg.c / 2 - 1;
    for dx in -a..a {
        for dz in -a..a {
            if ellipse_distance(dx - local.0, dz - local.1, a, c, angle) >= 0.0 {
                continue;
            }
            let pos = [
                berg.origin[0] + dx,
                berg.origin[1] + dy,
                berg.origin[2] + dz,
            ];
            if !is_iceberg(name(ctx, pos)) {
                continue;
            }
            if under_water {
                set(ctx, pos, "minecraft:water");
            } else {
                set(ctx, pos, "minecraft:air");
                let above = [pos[0], pos[1] + 1, pos[2]];
                if name(ctx, above) == "minecraft:snow" {
                    set(ctx, above, "minecraft:air");
                }
            }
        }
    }
}
