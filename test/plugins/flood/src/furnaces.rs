//! The furnaces of the `world:furnaces` benchmark: each gets a stack to smelt and fuel that
//! outlasts the run.

use alloc::vec::Vec;

use orewyn::blocks::BlockEntity;
use orewyn::prelude::*;

/// Adds a string tag named `name` to a network NBT compound.
fn string(out: &mut Vec<u8>, name: &str, value: &str) {
    named(out, 8, name);
    out.extend(u16::try_from(value.len()).unwrap_or(0).to_be_bytes());
    out.extend(value.as_bytes());
}

fn named(out: &mut Vec<u8>, tag: u8, name: &str) {
    out.push(tag);
    out.extend(u16::try_from(name.len()).unwrap_or(0).to_be_bytes());
    out.extend(name.as_bytes());
}

/// A furnace with 64 raw iron and 64 coal, as network NBT.
fn loaded() -> Vec<u8> {
    let items = ["minecraft:raw_iron", "minecraft:coal"];
    let mut out = Vec::from([10]);
    string(&mut out, "id", "minecraft:furnace");
    named(&mut out, 9, "Items");
    out.push(10);
    out.extend(2i32.to_be_bytes());
    for (slot, item) in (0u8..).zip(items) {
        named(&mut out, 1, "Slot");
        out.push(slot);
        string(&mut out, "id", item);
        named(&mut out, 3, "count");
        out.extend(64i32.to_be_bytes());
        out.push(0);
    }
    out.push(0);
    out
}

/// Places a lit-to-be furnace at each of `at`.
pub(crate) fn place(ctx: &mut Ctx, world: &str, at: &[[i32; 3]]) -> Result<(), Error> {
    let world = ctx.world(world)?;
    let state = ctx.block_state("minecraft:furnace")?;
    let blocks: Vec<_> = at.iter().map(|at| (*at, state)).collect();
    ctx.set_blocks(world, &blocks, true)?;
    let nbt = loaded();
    let entities: Vec<_> = at
        .iter()
        .map(|at| BlockEntity {
            at: (*at).into(),
            nbt: nbt.clone(),
        })
        .collect();
    ctx.set_block_entities(world, &entities)
}
