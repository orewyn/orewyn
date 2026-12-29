//! The block entities of a chunk packet: their type and what of their data the client sees, which
//! is what the vanilla server sends of each type.

use crate::protocol::generated::play::clientbound::BlockEntityData;
use crate::protocol::generated::types::ChunkBlockEntity;
use crate::protocol::{Nbt, NbtCompound, OptionalNbt, Position, VarInt};
use orewyn_shared::world::{BlockEntity, BlockPos, BlockRegistry, Chunk};

use crate::edge::error::EdgeError;

/// The saved keys that name a block entity or hold what the client is not sent.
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
        // Not `orewyn:carried`: the block entity that travels with the block, and its loot.
        "piston" => matches!(
            key,
            "blockState" | "facing" | "progress" | "extending" | "source"
        ),
        "campfire" => key == "Items",
        "shelf" => key == "Items" || key == "align_items_to_bottom",
        "brushable_block" => key == "hit_direction" || key == "item",
        "trial_spawner" => key == "spawn_data",
        "vault" => key == "shared_data",
        _ => false,
    }
}

/// One entry of the packet, or `None` for data that names no known type.
fn entry(entity: &BlockEntity, reg: &BlockRegistry) -> Option<ChunkBlockEntity> {
    let data = NbtCompound::decode_stored(&mut entity.nbt.as_slice()).ok()?;
    let Some(Nbt::String(kind)) = data.get("id") else {
        return None;
    };
    let mut update = NbtCompound::new();
    for (key, value) in data.iter().filter(|(key, _)| sent(kind, key)) {
        update.insert(key, value.clone());
    }
    let empty = update.is_empty();
    let pos = entity.pos;
    Some(ChunkBlockEntity {
        packed_xz: u8::try_from(((pos.x & 15) << 4) | (pos.z & 15)).ok()?,
        y: i16::try_from(pos.y).ok()?,
        block_entity_type: VarInt(reg.block_entity_type(kind)?),
        data: OptionalNbt((!empty).then_some(Nbt::Compound(update))),
    })
}

/// The packet that tells a client that has the chunk about the block entity at `at`; `None`
/// where there is none that the client is told of.
pub(crate) fn update(
    chunk: &Chunk,
    reg: Option<&BlockRegistry>,
    [x, y, z]: [i32; 3],
) -> Result<Option<BlockEntityData>, EdgeError> {
    let at = BlockPos { x, y, z };
    let Some(sent) = reg
        .zip(chunk.block_entities.get(&at))
        .and_then(|(reg, entity)| entry(entity, reg))
    else {
        return Ok(None);
    };
    Ok(Some(BlockEntityData {
        pos: Position::new(x, y, z).map_err(|e| EdgeError::Setup(e.to_string()))?,
        block_entity_type: sent.block_entity_type,
        data: match sent.data.0 {
            Some(Nbt::Compound(c)) => c,
            _ => NbtCompound::new(),
        },
    }))
}

/// The packet with all of a block entity, as vanilla sends it to who opens its screen; `None`
/// for data that names no known type.
pub(crate) fn whole(
    nbt: &[u8],
    [x, y, z]: [i32; 3],
    reg: &BlockRegistry,
) -> Result<Option<BlockEntityData>, EdgeError> {
    let Ok(mut data) = NbtCompound::decode_stored(&mut &*nbt) else {
        return Ok(None);
    };
    let kind = data.get("id").and_then(|id| match id {
        Nbt::String(kind) => reg.block_entity_type(kind),
        _ => None,
    });
    let Some(kind) = kind else {
        return Ok(None);
    };
    let mut update = NbtCompound::new();
    for key in NEVER {
        data.remove(key);
    }
    for (key, value) in data.iter() {
        update.insert(key, value.clone());
    }
    Ok(Some(BlockEntityData {
        pos: Position::new(x, y, z).map_err(|e| EdgeError::Setup(e.to_string()))?,
        block_entity_type: VarInt(kind),
        data: update,
    }))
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
