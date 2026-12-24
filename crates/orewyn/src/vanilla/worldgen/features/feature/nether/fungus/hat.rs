//! `HugeFungusFeature.placeHat` and the weeping vines that hang from a crimson hat.

use super::Fungus;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::provider::next_int;
use crate::vanilla::worldgen::features::registry::{State, flag};
use crate::vanilla::worldgen::random::RandomSource;

/// The chances of a hat block: decoration, hat and vines under it.
type Chances = (f32, f32, f32);

/// Where a block sits in its hat.
#[derive(Clone, Copy)]
struct Cell {
    inside: bool,
    corner: bool,
    /// In the lowest three layers, which drip.
    low: bool,
}

impl Fungus {
    pub(super) fn place_hat(&self, ctx: &mut Ctx, origin: [i32; 3], height: i32, huge: bool) {
        let registry = &ctx.region.shared.registry;
        let wart = registry.name(self.hat) == "minecraft:nether_wart_block";
        let hat_height = (ctx.random.next_int_bounded(1 + height / 3) + 5).min(height);
        let start = height - hat_height;
        for y in start..=height {
            let mut reach: i32 = if y < height - ctx.random.next_int_bounded(3) {
                2
            } else {
                1
            };
            if hat_height > 8 && y < start + 4 {
                reach = 3;
            }
            if huge {
                reach += 1;
            }
            for dx in -reach..=reach {
                for dz in -reach..=reach {
                    let (edge_x, edge_z) = (dx.abs() == reach, dz.abs() == reach);
                    let cell = Cell {
                        inside: !edge_x && !edge_z && y != height,
                        corner: edge_x && edge_z,
                        low: y < start + 3,
                    };
                    let pos = [origin[0] + dx, origin[1] + y, origin[2] + dz];
                    if Self::can_be_replaced(ctx, pos) {
                        self.hat_block(ctx, pos, cell, wart);
                    }
                }
            }
        }
    }

    fn hat_block(&self, ctx: &mut Ctx, pos: [i32; 3], cell: Cell, wart: bool) {
        let vines = |chance: f32| if wart { chance } else { 0.0 };
        if cell.low {
            if !cell.inside {
                self.drop_block(ctx, pos, wart);
            }
            return;
        }
        let chances = if cell.inside {
            (0.1, 0.2, vines(0.1))
        } else if cell.corner {
            (0.01, 0.7, vines(0.083))
        } else {
            (5.0e-4, 0.98, vines(0.07))
        };
        self.roll_block(ctx, pos, chances);
    }

    /// `placeHatBlock`.
    fn roll_block(&self, ctx: &mut Ctx, pos: [i32; 3], (decor, hat, vine): Chances) {
        let [x, y, z] = pos;
        if ctx.random.next_float() < decor {
            ctx.region.set(x, y, z, self.decor);
        } else if ctx.random.next_float() < hat {
            ctx.region.set(x, y, z, self.hat);
            if ctx.random.next_float() < vine {
                hang_vines(ctx, pos);
            }
        }
    }

    /// `placeHatDropBlock`: the ragged rim that hangs under the hat.
    fn drop_block(&self, ctx: &mut Ctx, pos: [i32; 3], wart: bool) {
        let [x, y, z] = pos;
        let registry = &ctx.region.shared.registry;
        let below = ctx.region.get(x, y - 1, z);
        if registry.block_index(below) == registry.block_index(self.hat) {
            ctx.region.set(x, y, z, self.hat);
        } else if f64::from(ctx.random.next_float()) < 0.15 {
            ctx.region.set(x, y, z, self.hat);
            if wart && ctx.random.next_int_bounded(11) == 0 {
                hang_vines(ctx, pos);
            }
        }
    }
}

/// `tryPlaceWeepingVines`: a column of weeping vines down from under a hat block.
fn hang_vines(ctx: &mut Ctx, [x, y, z]: [i32; 3]) {
    let empty = |ctx: &Ctx, y: i32| ctx.region.has(x, y, z, flag::AIR);
    let mut at = y - 1;
    if !empty(ctx, at) {
        return;
    }
    let mut length = next_int(ctx.random, 1, 5);
    if ctx.random.next_int_bounded(7) == 0 {
        length *= 2;
    }
    let registry = &ctx.region.shared.registry;
    let block = |name: &str| -> State { registry.default_state(name).unwrap_or(0) };
    let head = block("minecraft:weeping_vines");
    let body = block("minecraft:weeping_vines_plant");
    for i in 0..=length {
        if empty(ctx, at) {
            if i == length || !empty(ctx, at - 1) {
                let age = next_int(ctx.random, 23, 25).to_string();
                let head = ctx.region.shared.registry.with(head, "age", &age);
                ctx.region.set(x, at, z, head);
                break;
            }
            ctx.region.set(x, at, z, body);
        }
        at -= 1;
    }
}
