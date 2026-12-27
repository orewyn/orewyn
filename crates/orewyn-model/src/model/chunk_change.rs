//! What changed in a chunk that a client has.

/// What changed in a chunk that the client has, to show it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChunkChange {
    /// The chunk as it is now, for a client that has not been sent it yet.
    #[serde(with = "crate::model::chunk_bytes::one")]
    pub chunk: std::sync::Arc<orewyn_shared::world::Chunk>,
    /// The new state of each changed block, in position order.
    pub blocks: Vec<([i32; 3], u32)>,
    /// The blocks whose block entity changed; `chunk` holds the new data.
    pub entities: Vec<[i32; 3]>,
    /// The light sections that changed, as bits: 0 is the section below the world.
    pub sky_light: u64,
    /// The same for block light.
    pub block_light: u64,
    /// Whether biomes changed; `chunk` holds them.
    pub biomes: bool,
}
