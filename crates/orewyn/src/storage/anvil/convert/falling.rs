//! The falling blocks in the entity list of a chunk, which travels under
//! [`ENTITIES_KEY`]. Every other entity stays in the opaque part.

use crate::protocol::{Nbt, NbtCompound, NbtList, encode_to_vec};
use orewyn_shared::world::SavedFall;

use super::{ChunkCodec, bad};
use crate::storage::anvil::ENTITIES_KEY;
use crate::storage::anvil::entity::{Entity, Family};
use crate::storage::anvil::error::AnvilError;

const ID: &str = "minecraft:falling_block";

/// Takes the falling blocks out of the entity list. An entity that cannot be read, such as one
/// of an unknown block, stays where it is.
pub(super) fn read(
    codec: &ChunkCodec,
    chunk: &mut NbtCompound,
    what: &str,
) -> Option<Vec<SavedFall>> {
    let Some(Nbt::List(list)) = chunk.get(ENTITIES_KEY) else {
        return None;
    };
    let mut falls = Vec::new();
    let mut others = Vec::new();
    for item in list.items() {
        match item.as_compound().and_then(|c| fall(codec, c, what)) {
            Some(f) => falls.push(f),
            None => others.push(item.clone()),
        }
    }
    if falls.is_empty() {
        return None;
    }
    // A subset of a list of compounds is one too.
    chunk.insert(ENTITIES_KEY, Nbt::List(NbtList::new(others).ok()?));
    Some(falls)
}

fn fall(codec: &ChunkCodec, nbt: &NbtCompound, what: &str) -> Option<SavedFall> {
    let mut entity = Entity::decode(nbt);
    if entity.id.as_deref() != Some(ID) {
        return None;
    }
    let Family::FallingBlock(block) = &mut entity.family else {
        return None;
    };
    let state = codec
        .registries
        .block_state(block.block_state.as_ref()?, what)
        .ok()?;
    let time = u32::try_from(block.time.unwrap_or_default()).unwrap_or_default();
    let position = entity.base.pos?;
    let motion = entity.base.motion.unwrap_or_default();
    Some(SavedFall {
        state,
        position,
        motion,
        time,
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
    let Some(falls) = falls else {
        return Ok(());
    };
    let mut items = match out.get(ENTITIES_KEY) {
        Some(Nbt::List(list)) => list.items().to_vec(),
        _ => Vec::new(),
    };
    for fall in falls {
        items.push(Nbt::Compound(compound(codec, fall, what)?));
    }
    let list = NbtList::new(items).map_err(|e| bad(what, e.to_string()))?;
    out.insert(ENTITIES_KEY, Nbt::List(list));
    Ok(())
}

fn compound(codec: &ChunkCodec, fall: &SavedFall, what: &str) -> Result<NbtCompound, AnvilError> {
    let mut entity = if fall.nbt.is_empty() {
        Entity::default()
    } else {
        let mut input = fall.nbt.as_slice();
        let nbt = NbtCompound::decode_stored(&mut input)
            .map_err(|e| bad(what, format!("a falling block: {e}")))?;
        Entity::decode(&nbt)
    };
    entity.id = Some(ID.to_owned());
    entity.base.pos = Some(fall.position);
    entity.base.motion = Some(fall.motion);
    if !matches!(entity.family, Family::FallingBlock(_)) {
        entity.family = Family::FallingBlock(Box::default());
    }
    if let Family::FallingBlock(block) = &mut entity.family {
        block.block_state = codec.registries.block_palette(&[fall.state])?.pop();
        block.time = Some(i32::try_from(fall.time).unwrap_or(i32::MAX));
    }
    Ok(entity.encode())
}
