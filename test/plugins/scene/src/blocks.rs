//! Blocks as `/setblock` and `/fill` write them: `name[properties]{nbt}`, and after it
//! `replace <name>` to change only the blocks of one kind, and `strict` to leave the
//! neighbours as they are.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn::blocks::BlockEntity;
use orewyn::nbt::{self, Tag};
use orewyn::prelude::*;

pub(crate) fn set(
    ctx: &mut Ctx,
    world: WorldHandle,
    from: BlockPos,
    to: BlockPos,
    text: &str,
) -> Result<(), Error> {
    let (text, updates) = match text.strip_suffix(" strict") {
        Some(text) => (text, false),
        None => (text, true),
    };
    let (text, only) = match text.split_once(" replace ") {
        Some((text, only)) => (text, Some(only)),
        None => (text, None),
    };
    let (block, data) = text.split_at(text.find('{').unwrap_or(text.len()));
    let state = state(ctx, block)?;
    let mut positions = positions(from, to);
    if let Some(only) = only {
        positions = of_kind(ctx, world, positions, only)?;
    }
    let blocks: Vec<_> = positions.iter().map(|&at| (at, state)).collect();
    ctx.set_blocks(world, &blocks, updates)?;
    let Some(kind) = ctx.block_entity_type(state)? else {
        return Ok(());
    };
    if data.is_empty() {
        return Ok(());
    }
    let Tag::Compound(mut data) = ctx.parse_snbt(data)? else {
        return Err(Error::new("block data is a compound"));
    };
    data.insert("id".into(), Tag::String(kind));
    let nbt = nbt::write_unnamed(&data);
    let entities: Vec<_> = positions
        .iter()
        .map(|&at| BlockEntity {
            at,
            nbt: nbt.clone(),
        })
        .collect();
    ctx.set_block_entities(world, &entities)
}

/// The state of `name[properties]`; the properties that are not named have their defaults.
fn state(ctx: &Ctx, text: &str) -> Result<BlockState, Error> {
    let Some((name, given)) = text.split_once('[') else {
        return named(ctx, text);
    };
    let full = ctx.block_state_name(named(ctx, name)?)?;
    let (name, defaults) = full.split_once('[').unwrap_or((&full, ""));
    let given: Vec<_> = pairs(given).collect();
    let properties: Vec<String> = pairs(defaults)
        .map(|(key, value)| {
            let value = given.iter().find(|(k, _)| *k == key).map_or(value, |g| g.1);
            format!("{key}={value}")
        })
        .collect();
    if let Some((key, _)) = given
        .iter()
        .find(|(k, _)| !pairs(defaults).any(|d| d.0 == *k))
    {
        return Err(Error::new(format!("{name} has no property {key}")));
    }
    ctx.block_state(&format!("{name}[{}]", properties.join(",")))
}

/// The default state of a block, whose name can leave out `minecraft:`.
fn named(ctx: &Ctx, name: &str) -> Result<BlockState, Error> {
    if name.contains(':') {
        return ctx.block_state(name);
    }
    ctx.block_state(&format!("minecraft:{name}"))
}

fn pairs(properties: &str) -> impl Iterator<Item = (&str, &str)> {
    properties
        .trim_end_matches(']')
        .split(',')
        .filter_map(|p| p.split_once('='))
}

fn positions(from: BlockPos, to: BlockPos) -> Vec<BlockPos> {
    let range = |a: i32, b: i32| a.min(b)..=a.max(b);
    range(from.y, to.y)
        .flat_map(|y| range(from.z, to.z).map(move |z| (y, z)))
        .flat_map(|(y, z)| range(from.x, to.x).map(move |x| BlockPos { x, y, z }))
        .collect()
}

/// Those of `positions` whose block is `name`, in any state.
fn of_kind(
    ctx: &Ctx,
    world: WorldHandle,
    positions: Vec<BlockPos>,
    name: &str,
) -> Result<Vec<BlockPos>, Error> {
    let wanted = ctx.block_state_name(named(ctx, name)?)?;
    let wanted = wanted.split('[').next().unwrap_or_default();
    let states = ctx.blocks(world, &positions)?;
    let mut out = Vec::new();
    for (at, state) in positions.into_iter().zip(states) {
        let Some(state) = state else { continue };
        if ctx.block_state_name(state)?.split('[').next() == Some(wanted) {
            out.push(at);
        }
    }
    Ok(out)
}

/// A chest with one stick whose custom data is two strings of `length`: more text than
/// `parse_snbt` takes in one call, so the value is built here.
pub(crate) fn stuffed(
    ctx: &mut Ctx,
    world: WorldHandle,
    at: BlockPos,
    length: i32,
) -> Result<(), Error> {
    let chest = named(ctx, "chest")?;
    ctx.set_blocks(world, &[(at, chest)], true)?;
    let long = Tag::String("x".repeat(usize::try_from(length).unwrap_or(0)));
    let data = compound([("a", long.clone()), ("b", long)]);
    let item = compound([
        ("Slot", Tag::Byte(0)),
        ("id", Tag::String("minecraft:stick".into())),
        ("count", Tag::Int(1)),
        ("components", compound([("minecraft:custom_data", data)])),
    ]);
    let Tag::Compound(entity) = compound([
        ("id", Tag::String("minecraft:chest".into())),
        ("Items", Tag::List(alloc::vec![item])),
    ]) else {
        return Err(Error::new("block data is a compound"));
    };
    let nbt = nbt::write_unnamed(&entity);
    ctx.set_block_entities(world, &[BlockEntity { at, nbt }])
}

fn compound<const N: usize>(entries: [(&str, Tag); N]) -> Tag {
    Tag::Compound(entries.map(|(k, v)| (k.into(), v)).into_iter().collect())
}

/// One item into a slot of the container at `at`.
pub(crate) fn put(
    ctx: &mut Ctx,
    world: WorldHandle,
    at: BlockPos,
    slot: i32,
    item: Item,
) -> Result<(), Error> {
    let slot = u8::try_from(slot).map_err(|error| Error::new(format!("slot {slot}: {error}")))?;
    ctx.set_container(world, at, &[(slot, Some(item))])
}
