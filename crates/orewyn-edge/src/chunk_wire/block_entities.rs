//! The block entities of a chunk packet: their type and what of their data the client sees,
//! which is each type's `getUpdateTag` in the vanilla server.

use orewyn_protocol::generated::types::ChunkBlockEntity;
use orewyn_protocol::{Nbt, NbtCompound, OptionalNbt, VarInt};
use orewyn_world::{BlockEntity, BlockRegistry, Chunk};

/// The saved keys that name a block entity or hold what `getUpdateTag` leaves out.
const NEVER: [&str; 6] = ["id", "x", "y", "z", "components", "keepPacked"];

/// Whether the client sees the saved key `key` of a block entity of type `kind`. Most types
/// send nothing, so a loot table and its seed never leave the server.
// ponytail: a trial spawner and a vault send what is saved of their live state, and nothing
// runs them yet. Upgrade path: build their update tags when they tick.
fn sent(kind: &str, key: &str) -> bool {
    if NEVER.contains(&key) {
        return false;
    }
    match kind.trim_start_matches("minecraft:") {
        "banner"
        | "beacon"
        | "conduit"
        | "creaking_heart"
        | "decorated_pot"
        | "end_gateway"
        | "hanging_sign"
        | "jigsaw"
        | "sign"
        | "skull"
        | "structure_block"
        | "test_block"
        | "test_instance_block" => true,
        "mob_spawner" => key != "SpawnPotentials",
        "campfire" => key == "Items",
        "shelf" => key == "Items" || key == "align_items_to_bottom",
        "brushable_block" => key == "hit_direction" || key == "item",
        "trial_spawner" => key == "spawn_data",
        "vault" => key == "shared_data",
        _ => false,
    }
}

/// The type of a block entity and what of its data the client sees, or `None` for data that
/// names no known type.
fn tag(entity: &BlockEntity, reg: &BlockRegistry) -> Option<(VarInt, Option<NbtCompound>)> {
    let data = NbtCompound::decode_stored(&mut entity.nbt.as_slice()).ok()?;
    let Some(Nbt::String(kind)) = data.get("id") else {
        return None;
    };
    let mut update = NbtCompound::new();
    for (key, value) in data.iter().filter(|(key, _)| sent(kind, key)) {
        update.insert(key, value.clone());
    }
    let empty = update.iter().next().is_none();
    Some((
        VarInt(reg.block_entity_type(kind)?),
        (!empty).then_some(update),
    ))
}

/// The update of a block entity whose client sees any of its data.
pub(crate) fn update(entity: &BlockEntity, reg: &BlockRegistry) -> Option<(VarInt, NbtCompound)> {
    let (kind, data) = tag(entity, reg)?;
    Some((kind, data?))
}

/// One entry of the chunk packet.
fn entry(entity: &BlockEntity, reg: &BlockRegistry) -> Option<ChunkBlockEntity> {
    let (block_entity_type, data) = tag(entity, reg)?;
    let pos = entity.pos;
    Some(ChunkBlockEntity {
        packed_xz: u8::try_from(((pos.x & 15) << 4) | (pos.z & 15)).ok()?,
        y: i16::try_from(pos.y).ok()?,
        block_entity_type,
        data: OptionalNbt(data.map(Nbt::Compound)),
    })
}

/// The block entities of `chunk` that the client is told of.
pub(super) fn list(chunk: &Chunk, reg: Option<&BlockRegistry>) -> Vec<ChunkBlockEntity> {
    let Some(reg) = reg else {
        return Vec::new();
    };
    chunk
        .block_entities
        .values()
        .filter_map(|entity| entry(entity, reg))
        .collect()
}
