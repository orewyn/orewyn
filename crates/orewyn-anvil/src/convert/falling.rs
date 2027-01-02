//! The falling blocks and primed TNT in the entity list of a chunk. Every other entity stays
//! in the opaque part.

use crate::wire::{Nbt, NbtCompound, encode_to_vec};
use orewyn_shared::world::{BlockRegistry, SavedFall};

use super::registries::{block_palette, block_state};
use super::{ChunkCodec, entity_list};

mod tnt;
use crate::entity::{Entity, Family};
use crate::error::AnvilError;

const ID: &str = "minecraft:falling_block";
const TNT: &str = "minecraft:tnt";

/// Takes the falling blocks out of the entity list. An entity that cannot be read, such as one
/// of an unknown block, stays where it is.
pub(super) fn read(
    codec: &ChunkCodec,
    chunk: &mut NbtCompound,
    what: &str,
) -> Option<Vec<SavedFall>> {
    entity_list::take(chunk, |c| fall(&codec.registries.blocks, c, what))
}

pub(crate) fn fall(blocks: &BlockRegistry, nbt: &NbtCompound, what: &str) -> Option<SavedFall> {
    if nbt.get("id").and_then(Nbt::as_str) == Some(TNT) {
        return tnt::read(blocks, nbt, what);
    }
    let mut entity = Entity::decode(nbt);
    if entity.id.as_deref() != Some(ID) {
        return None;
    }
    let Family::FallingBlock(block) = &mut entity.family else {
        return None;
    };
    let state = block_state(blocks, block.block_state.as_ref()?, what).ok()?;
    let time = u32::try_from(block.time.unwrap_or_default()).unwrap_or_default();
    let position = entity.base.pos?;
    let motion = entity.base.motion.unwrap_or_default();
    Some(SavedFall {
        state,
        position: position.into(),
        motion: motion.into(),
        time,
        fuse: None,
        nbt: encode_to_vec(&entity.encode()),
    })
}

/// Puts the falling blocks back into the entity list.
pub(super) fn write(
    codec: &ChunkCodec,
    falls: Option<&[SavedFall]>,
    out: &mut NbtCompound,
    what: &str,
) -> Result<(), AnvilError> {
    entity_list::append(falls, out, what, |fall| {
        compound(&codec.registries.blocks, fall, what)
    })
}

pub(crate) fn compound(
    blocks: &BlockRegistry,
    fall: &SavedFall,
    what: &str,
) -> Result<NbtCompound, AnvilError> {
    let mut entity = entity_list::loaded(&fall.nbt, what, "a falling block")?;
    entity.id = Some(if fall.fuse.is_some() { TNT } else { ID }.to_owned());
    entity.base.pos = Some(fall.position.into());
    entity.base.motion = Some(fall.motion.into());
    if let Some(fuse) = fall.fuse {
        return tnt::write(blocks, fall, fuse, entity.encode());
    }
    if !matches!(entity.family, Family::FallingBlock(_)) {
        entity.family = Family::FallingBlock(Box::default());
    }
    if let Family::FallingBlock(block) = &mut entity.family {
        block.block_state = block_palette(blocks, &[fall.state])?.pop();
        block.time = Some(i32::try_from(fall.time).unwrap_or(i32::MAX));
    }
    Ok(entity.encode())
}
