//! `spike`: ice spikes.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::blockset::parse_state;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::predicate::BlockPredicate;
use crate::vanilla::worldgen::features::registry::State;
use crate::vanilla::worldgen::random::RandomSource;

/// The config of `spike`.
pub struct Spike {
    state: State,
    can_place_on: BlockPredicate,
    can_replace: BlockPredicate,
}

impl Spike {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        let registry = &lib.shared.registry;
        Ok(Self {
            state: parse_state(registry, &v["state"])?,
            can_place_on: BlockPredicate::parse(registry, &v["can_place_on"])?,
            can_replace: BlockPredicate::parse(registry, &v["can_replace"])?,
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, mut origin: [i32; 3]) -> bool {
        while ctx.region.is_air(origin[0], origin[1], origin[2])
            && origin[1] > ctx.region.min_y() + 2
        {
            origin[1] -= 1;
        }
        if !self.can_place_on.test(ctx.region, origin) {
            return false;
        }
        origin[1] += ctx.random.next_int_bounded(4);
        let height = ctx.random.next_int_bounded(4) + 7;
        let width = height / 4 + ctx.random.next_int_bounded(2);
        if width > 1 && ctx.random.next_int_bounded(60) == 0 {
            origin[1] += 10 + ctx.random.next_int_bounded(30);
        }
        self.cone(ctx, origin, height, width);
        self.pillar(ctx, origin, width.clamp(1, 2) - 1);
        true
    }

    fn fill(&self, ctx: &mut Ctx, pos: [i32; 3]) {
        if ctx.region.is_air(pos[0], pos[1], pos[2]) || self.can_replace.test(ctx.region, pos) {
            ctx.region.set(pos[0], pos[1], pos[2], self.state);
        }
    }

    fn cone(&self, ctx: &mut Ctx, [x, y, z]: [i32; 3], height: i32, width: i32) {
        for dy in 0..height {
            let scale = (1.0 - java::i2f(dy) / java::i2f(height)) * java::i2f(width);
            let reach = java::f2i(scale.ceil());
            for dx in -reach..=reach {
                for dz in -reach..=reach {
                    if !in_disc(ctx, [dx, dz], reach, scale) {
                        continue;
                    }
                    self.fill(ctx, [x + dx, y + dy, z + dz]);
                    if dy != 0 && reach > 1 {
                        self.fill(ctx, [x + dx, y - dy, z + dz]);
                    }
                }
            }
        }
    }

    /// The broken column below the cone, down to the ground.
    fn pillar(&self, ctx: &mut Ctx, [x, y, z]: [i32; 3], width: i32) {
        for dx in -width..=width {
            for dz in -width..=width {
                let mut at = [x + dx, y - 1, z + dz];
                let mut run = 50;
                if dx.abs() == 1 && dz.abs() == 1 {
                    run = ctx.random.next_int_bounded(5);
                }
                while at[1] > 50 {
                    let here = ctx.region.get(at[0], at[1], at[2]);
                    if !ctx.region.is_air(at[0], at[1], at[2])
                        && !self.can_replace.test(ctx.region, at)
                        && here != self.state
                    {
                        break;
                    }
                    ctx.region.set(at[0], at[1], at[2], self.state);
                    at[1] -= 1;
                    run -= 1;
                    if run <= 0 {
                        at[1] -= ctx.random.next_int_bounded(5) + 1;
                        run = ctx.random.next_int_bounded(5);
                    }
                }
            }
        }
    }
}

/// Whether a layer of the cone takes the cell at an offset from its centre. The cells on the
/// edge of its square are left out at random.
fn in_disc(ctx: &mut Ctx, [dx, dz]: [i32; 2], reach: i32, scale: f32) -> bool {
    let fx = java::i2f(dx.abs()) - 0.25;
    let fz = java::i2f(dz.abs()) - 0.25;
    if (dx != 0 || dz != 0) && fx * fx + fz * fz > scale * scale {
        return false;
    }
    let edge = dx.abs() == reach || dz.abs() == reach;
    !(edge && ctx.random.next_float() > 0.75)
}
