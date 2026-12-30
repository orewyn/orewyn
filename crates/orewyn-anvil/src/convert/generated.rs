//! The entities that a plugin generator put into the opaque part of a chunk, moved into the
//! chunk model as loading the saved chunk would, so that they run at once.

use orewyn_shared::world::Chunk;
use orewyn_shared::world::Shared;

use crate::ENTITIES_KEY;
use crate::wire::{Nbt, NbtCompound, NbtList, encode_to_vec};

use super::{boat, entities, minecart, placed};

/// Marks the UUIDs that are given here.
const UUID_MARK: i32 = 0x6f72_6577;

/// Takes the entities out of `chunk.opaque` into its lists. One without a UUID gets one
/// that depends on the chunk and its place in the list. One that cannot be read stays.
///
/// `ponytail:` falling blocks and primed TNT need the block registry to be read, so they
/// stay data until the chunk is loaded again. Upgrade path: give the generator a codec.
pub fn take_entities(chunk: &mut Chunk) {
    let mut input = chunk.opaque.as_slice();
    let Ok(mut rest) = NbtCompound::decode_stored(&mut input) else {
        return;
    };
    let Some(Nbt::List(list)) = rest.get(ENTITIES_KEY) else {
        return;
    };
    let pos = chunk.pos;
    let named = (0..).zip(list.items()).map(|(at, item)| {
        let Some(entity) = item.as_compound().filter(|e| e.get("UUID").is_none()) else {
            return item.clone();
        };
        let mut entity = entity.clone();
        entity.insert("UUID", Nbt::IntArray(vec![pos.x, pos.z, at, UUID_MARK]));
        Nbt::Compound(entity)
    });
    let Ok(named) = NbtList::new(named.collect()) else {
        return;
    };
    rest.insert(ENTITIES_KEY, Nbt::List(named));
    if let Some(found) = entities::read(&mut rest) {
        chunk
            .entities
            .get_or_insert_default()
            .make_mut()
            .extend(found);
    }
    if let Some(found) = minecart::read(&mut rest) {
        chunk.minecarts.get_or_insert_default().extend(found);
    }
    if let Some(found) = boat::read(&mut rest) {
        chunk.boats.get_or_insert_default().extend(found);
    }
    if let Some(found) = placed::read(&mut rest) {
        chunk
            .placed
            .get_or_insert_default()
            .make_mut()
            .extend(found);
    }
    if matches!(rest.get(ENTITIES_KEY), Some(Nbt::List(left)) if left.items().is_empty()) {
        rest.remove(ENTITIES_KEY);
    }
    let empty = rest.is_empty();
    chunk.opaque = if empty {
        Shared::default()
    } else {
        encode_to_vec(&rest).into()
    };
}
