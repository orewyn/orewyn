//! The test plugin of spawners: it runs each spawner by the `SpawnData` and the
//! `MaxNearbyEntities` of its block entity, one mob in each tick, with no delay. It also
//! runs the two weighted pressure plates, whose power is the number of entities on them: all
//! of them on the light one, the living ones on the heavy one.
#![no_std]

use orewyn::blocks::{Level, Pressing};
use orewyn::chunks::tag::{Compound, Tag};
use orewyn::nbt;
use orewyn::prelude::*;

/// The level event of the smoke and flames of a spawn.
const SMOKE: i32 = 2004;
/// How far to each side the plugin counts.
const REACH: f64 = 8.0;

#[orewyn::plugin(id = "test:spawner")]
#[derive(Default)]
struct Spawner;

fn compound<'a>(of: &'a Compound, name: &str) -> Option<&'a Compound> {
    match of.get(name) {
        Some(Tag::Compound(found)) => Some(found),
        _ => None,
    }
}

/// The light range of one limit of `custom_spawn_rules`; any light without one.
fn limit(rules: &Compound, name: &str) -> (u8, u8) {
    match rules.get(name) {
        Some(Tag::Int(level)) => {
            let level = u8::try_from(*level).unwrap_or(15);
            (level, level)
        }
        _ => (0, 15),
    }
}

fn spawn(level: &mut Level<'_>, at: BlockPos) -> Result<(), Error> {
    let Some(nbt) = level.block_entity(at)? else {
        return Ok(());
    };
    let Ok(spawner) = nbt::read_unnamed(&nbt) else {
        return Ok(());
    };
    let Some(data) = compound(&spawner, "SpawnData") else {
        return Ok(());
    };
    let Some(entity) = compound(data, "entity") else {
        return Ok(());
    };
    let Some(Tag::String(id)) = entity.get("id") else {
        return Ok(());
    };
    let kind = id.strip_prefix("minecraft:").unwrap_or(id);
    let most = match spawner.get("MaxNearbyEntities") {
        Some(Tag::Short(most)) => u32::try_from(*most).unwrap_or(0),
        // A command writes a number without a suffix as an int.
        Some(Tag::Int(most)) => u32::try_from(*most).unwrap_or(0),
        _ => 6,
    };
    let [x, y, z] = [at.x, at.y, at.z].map(f64::from);
    let low = [x - REACH, y - REACH, z - REACH];
    let high = [x + REACH, y + REACH, z + REACH];
    if level.count_entities(kind, low, high)? >= most {
        return Ok(());
    }
    let light = compound(data, "custom_spawn_rules")
        .map(|rules| ["block_light_limit", "sky_light_limit"].map(|name| limit(rules, name)));
    let data = (entity.len() > 1).then_some(entity);
    // The first of the places to the east that has room.
    for east in 1..=4 {
        let feet = [x + f64::from(east) + 0.5, y, z + 0.5];
        if level.spawn_natural(kind, feet, 0.0, data, light)? {
            level.effect(at, SMOKE, 0)?;
            break;
        }
    }
    Ok(())
}

fn weigh(ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) -> Result<(), Error> {
    for (plate, which) in [("light", Pressing::All), ("heavy", Pressing::Living)] {
        let name = format!("minecraft:{plate}_weighted_pressure_plate[power=0]");
        let BlockState(off) = ctx.block_state(&name)?;
        let here = level.get(at).and_then(|state| state.0.checked_sub(off));
        if here.is_some_and(|power| power <= 15) {
            let on = level.entities_on(at, which, [0.0625, 0.0, 0.0625], [0.9375, 0.25, 0.9375])?;
            level.set(at, BlockState(off + on.min(15)))?;
        }
    }
    Ok(())
}

#[orewyn::handlers]
impl Spawner {
    #[orewyn::entity_inside]
    fn pressed(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) {
        if let Err(why) = weigh(ctx, level, at) {
            ctx.info(format!("no weight: {why}"));
        }
    }

    #[orewyn::block_entity_tick]
    fn tick(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) {
        if let Err(why) = spawn(level, at) {
            ctx.info(format!("no spawn: {why}"));
        }
    }
}
