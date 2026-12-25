//! Primed TNT, which vanilla saves with its fuse and the block that it shows.

use orewyn_shared::world::{BlockRegistry, SavedFall};

use super::super::bad;
use super::super::registries::{block_palette, block_state};
use crate::storage::anvil::entity::Entity;
use crate::storage::anvil::error::AnvilError;
use crate::wire::{Nbt, NbtCompound, encode_to_vec};

pub(super) fn read(blocks: &BlockRegistry, nbt: &NbtCompound, what: &str) -> Option<SavedFall> {
    let entity = Entity::decode(nbt);
    let fallback = Nbt::String("minecraft:tnt".to_owned());
    let shown = nbt.get("block_state").unwrap_or(&fallback);
    let shown = block_state(blocks, shown, what).ok()?;
    let fuse = match nbt.get("fuse") {
        Some(&Nbt::Short(fuse)) => u16::try_from(fuse).unwrap_or(0),
        _ => 80,
    };
    Some(SavedFall {
        state: shown,
        position: entity.base.pos?,
        motion: entity.base.motion.unwrap_or_default(),
        time: 0,
        fuse: Some(fuse),
        nbt: encode_to_vec(&entity.encode()),
    })
}

pub(super) fn write(
    blocks: &BlockRegistry,
    fall: &SavedFall,
    fuse: u16,
    mut nbt: NbtCompound,
) -> Result<NbtCompound, AnvilError> {
    let block = block_palette(blocks, &[fall.state])?.pop();
    let block = block.ok_or_else(|| bad("primed TNT", "it has no block".to_owned()))?;
    nbt.insert("block_state", block);
    let fuse = i16::try_from(fuse).unwrap_or(i16::MAX);
    nbt.insert("fuse", Nbt::Short(fuse));
    Ok(nbt)
}
