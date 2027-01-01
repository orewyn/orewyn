//! Mobs and what acts on any entity.

use orewyn::cmd::Entity;
use orewyn::nbt::Tag;
use orewyn::prelude::*;

/// `/summon`, for a type that lives, and for a lightning bolt.
pub(crate) fn summon(
    ctx: &mut Ctx,
    world: WorldHandle,
    kind: &str,
    at: Vec3,
    data: Option<&str>,
) -> Result<(), Error> {
    let kind = kind.strip_prefix("minecraft:").unwrap_or(kind);
    if kind == "lightning_bolt" {
        return ctx.strike_lightning(world, at, false);
    }
    let data = data.map(|d| ctx.parse_snbt(d)).transpose()?;
    let data = match &data {
        None => None,
        Some(Tag::Compound(data)) => Some(data),
        Some(_) => return Err(Error::new("entity data is a compound")),
    };
    ctx.summon(world, kind, at, 0.0, data)
}

/// `/effect give`: `seconds` of -1 never end.
pub(crate) fn effect(
    ctx: &mut Ctx,
    who: &[Entity],
    effect: &str,
    seconds: i32,
    amplifier: i32,
    particles: bool,
) -> Result<(), Error> {
    let ticks = if seconds < 0 { -1 } else { seconds * 20 };
    let amplifier = u8::try_from(amplifier).unwrap_or(0);
    who.iter()
        .try_for_each(|e| ctx.add_effect_any(e.uuid, effect, amplifier, ticks, particles))
}

/// One item at the middle of a block, with the pickup delay that never ends.
pub(crate) fn item(
    ctx: &mut Ctx,
    world: WorldHandle,
    at: BlockPos,
    item: &Item,
) -> Result<(), Error> {
    let [x, y, z] = [at.x, at.y, at.z].map(f64::from);
    ctx.spawn_item(world, [x + 0.5, y, z + 0.5], [0.0; 3], item, 32_767)
}
