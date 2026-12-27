//! The biomes of a chunk that the client has, as a `chunks_biomes` packet.

use crate::protocol::generated::play::clientbound::ChunksBiomes;
use crate::protocol::generated::types::ChunkBiomeData;
use crate::protocol::{PrefixedBytes, PrefixedVec};
use orewyn_shared::world::Chunk;

use super::{bad, write_container};
use crate::edge::error::EdgeError;

/// The biomes of every section of a chunk, from the lowest up.
pub(crate) fn packet(chunk: &Chunk) -> Result<ChunksBiomes, EdgeError> {
    let mut buffer = Vec::new();
    for section in &chunk.sections {
        write_container(&mut buffer, &section.biomes);
    }
    let data = ChunkBiomeData {
        pos: i64::from(chunk.pos.x) & 0xffff_ffff | (i64::from(chunk.pos.z) << 32),
        buffer: PrefixedBytes::new(buffer).map_err(|_| bad("biomes"))?,
    };
    Ok(ChunksBiomes {
        chunks: PrefixedVec::new(vec![data]).map_err(|_| bad("biomes"))?,
    })
}
