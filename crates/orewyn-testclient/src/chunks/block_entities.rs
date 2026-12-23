//! The block entities of the chunks that the client was sent. The chunk model keeps their data
//! as bytes, here a compound of the type ID and what the server sent.

use std::collections::BTreeMap;

use orewyn_protocol::generated::play::clientbound::LevelChunkWithLight;
use orewyn_protocol::{Nbt, NbtCompound, encode_to_vec};
use orewyn_world::{BlockEntity, BlockPos, ChunkPos};

use crate::client::TestClient;

pub(super) fn decode(p: &LevelChunkWithLight) -> BTreeMap<BlockPos, BlockEntity> {
    p.chunk
        .block_entities
        .iter()
        .map(|sent| {
            let pos = BlockPos {
                x: p.x * 16 + i32::from(sent.packed_xz >> 4),
                y: i32::from(sent.y),
                z: p.z * 16 + i32::from(sent.packed_xz & 15),
            };
            let mut held = NbtCompound::new().with("type", Nbt::Int(sent.block_entity_type.0));
            if let Some(data) = &sent.data.0 {
                held.insert("data", data.clone());
            }
            let nbt = encode_to_vec(&held);
            (pos, BlockEntity { pos, nbt })
        })
        .collect()
}

impl TestClient {
    /// The block entity that a chunk packet put at a position: its type ID in the registry
    /// and its data, if the server sent any.
    #[must_use]
    pub fn block_entity_at(&self, x: i32, y: i32, z: i32) -> Option<(i32, Option<Nbt>)> {
        let chunk = self.view.chunks.get(&ChunkPos::of_block(x, z))?;
        let entity = chunk.block_entities.get(&BlockPos { x, y, z })?;
        let held = NbtCompound::decode_stored(&mut entity.nbt.as_slice()).ok()?;
        match held.get("type") {
            Some(Nbt::Int(kind)) => Some((*kind, held.get("data").cloned())),
            _ => None,
        }
    }
}
