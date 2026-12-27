//! The block entities of the chunks that the client was sent. The chunk model keeps their data
//! as bytes, here a compound of the type ID and what the server sent.

use std::collections::BTreeMap;

use crate::protocol::generated::play::clientbound::{BlockEntityData, LevelChunkWithLight};
use crate::protocol::{Nbt, NbtCompound, encode_to_vec};
use orewyn_shared::world::{BlockEntity, BlockPos, Chunk, ChunkPos};

use crate::tools::testclient::client::TestClient;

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
            (
                pos,
                held(pos, sent.block_entity_type.0, sent.data.0.clone()),
            )
        })
        .collect()
}

fn held(pos: BlockPos, kind: i32, data: Option<Nbt>) -> BlockEntity {
    let mut held = NbtCompound::new().with("type", Nbt::Int(kind));
    if let Some(data) = data {
        held.insert("data", data);
    }
    let nbt = encode_to_vec(&held);
    BlockEntity { pos, nbt }
}

/// Keeps what a `BlockEntityData` packet says about a chunk that the client has.
pub(crate) fn apply(chunks: &mut BTreeMap<ChunkPos, Chunk>, p: &BlockEntityData) {
    let pos = BlockPos {
        x: p.pos.x(),
        y: p.pos.y(),
        z: p.pos.z(),
    };
    if let Some(chunk) = chunks.get_mut(&ChunkPos::of_block(pos.x, pos.z)) {
        let data = p.data.iter().next().map(|_| Nbt::Compound(p.data.clone()));
        let entity = held(pos, p.block_entity_type.0, data);
        chunk.block_entities.insert(pos, entity);
    }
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
