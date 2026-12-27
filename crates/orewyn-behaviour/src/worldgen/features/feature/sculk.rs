//! `sculk_patch`: charges that wander from the origin, turning blocks into sculk and growing
//! veins, sensors and shriekers (`SculkSpreader` in its world generation form).

mod behaviour;
mod cursor;
mod vein;

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::provider::bad;
use crate::vanilla::worldgen::features::registry::{State, flag};
use cursor::Cursor;

const MAX_CHARGE: i32 = 1000;
const MAX_CURSORS: usize = 32;

/// The default states the spreading writes.
pub(super) struct Blocks {
    sculk: State,
    vein: State,
    sensor: State,
    shrieker: State,
    water: State,
}

/// The config of `sculk_patch`.
pub struct SculkPatch {
    charge_count: i32,
    amount_per_charge: i32,
    spread_attempts: i32,
    growth_rounds: i32,
    spread_rounds: i32,
    blocks: Blocks,
}

impl SculkPatch {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        let int = |key: &str| v[key].as_i64().map(java::l2i).ok_or_else(|| bad(key));
        let state = |name: &str| {
            lib.shared
                .registry
                .default_state(name)
                .ok_or_else(|| bad(format!("unknown block {name}")))
        };
        Ok(Self {
            charge_count: int("charge_count")?,
            amount_per_charge: int("amount_per_charge")?,
            spread_attempts: int("spread_attempts")?,
            growth_rounds: int("growth_rounds")?,
            spread_rounds: int("spread_rounds")?,
            blocks: Blocks {
                sculk: state("minecraft:sculk")?,
                vein: state("minecraft:sculk_vein")?,
                sensor: state("minecraft:sculk_sensor")?,
                shrieker: state("minecraft:sculk_shrieker")?,
                water: state("minecraft:water")?,
            },
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        if !can_spread_from(ctx, &self.blocks, origin) {
            return false;
        }
        for round in 0..self.spread_rounds + self.growth_rounds {
            let mut cursors = Vec::new();
            for _ in 0..self.charge_count {
                add_cursors(&mut cursors, origin, self.amount_per_charge);
            }
            let spread_veins = round < self.spread_rounds;
            for _ in 0..self.spread_attempts {
                cursors.retain_mut(|cursor: &mut Cursor| {
                    cursor.update(ctx, &self.blocks, origin, spread_veins);
                    cursor.charge > 0
                });
            }
        }
        true
    }
}

fn add_cursors(cursors: &mut Vec<Cursor>, origin: [i32; 3], mut charge: i32) {
    while charge > 0 {
        let current = charge.min(MAX_CHARGE);
        if cursors.len() < MAX_CURSORS {
            cursors.push(Cursor::new(origin, current));
        }
        charge -= current;
    }
}

/// Sculk itself, or an air or water source block beside a full block.
fn can_spread_from(ctx: &Ctx, blocks: &Blocks, origin: [i32; 3]) -> bool {
    let [x, y, z] = origin;
    let start = ctx.region.get(x, y, z);
    if blocks.is_behaviour(ctx.region, start) {
        return true;
    }
    let registry = &ctx.region.shared.registry;
    let open = registry.has(start, flag::AIR)
        || (registry.name(start) == "minecraft:water" && registry.has(start, flag::FLUID_SOURCE));
    open && Dir::ALL.iter().any(|dir| {
        let [x, y, z] = dir.from(origin);
        ctx.region.has(x, y, z, flag::FULL_COLLISION)
    })
}
