//! The claims of points of interest. The records travel in the opaque part under [`POI_KEY`];
//! the chunk holds how many tickets of each are taken.

use std::collections::BTreeMap;

use orewyn_shared::world::poi::points_in;
use orewyn_shared::world::{BlockPos, Chunk};

use super::ChunkCodec;
use crate::protocol::{Nbt, NbtCompound};
use crate::storage::anvil::poi::PoiChunk;
use crate::storage::anvil::sidecar::POI_KEY;

/// The stored points of a chunk; `None` if it has none or orewyn cannot read them.
fn stored(chunk: &NbtCompound) -> Option<PoiChunk> {
    let sections = chunk.get(POI_KEY)?.clone();
    PoiChunk::decode(&NbtCompound::new().with("Sections", sections), "poi").ok()
}

pub(super) fn claims(chunk: &NbtCompound) -> BTreeMap<BlockPos, i32> {
    stored(chunk).map_or_else(BTreeMap::new, |points| points.claims())
}

/// Brings the records of `out` up to the blocks and claims of `chunk`. A chunk with neither
/// records nor claims gets none, and what orewyn cannot read is left as it is.
pub(super) fn write(codec: &ChunkCodec, chunk: &Chunk, out: &mut NbtCompound) {
    let mut held = match stored(out) {
        Some(held) => held,
        None if out.get(POI_KEY).is_none() && !chunk.claims.is_empty() => PoiChunk::default(),
        None => return,
    };
    let points = points_in(chunk, &codec.registries.blocks, |_| true);
    if held.set_points(&points)
        && let Some(Nbt::Compound(sections)) = held.encode().remove("Sections")
    {
        out.insert(POI_KEY, Nbt::Compound(sections));
    }
}
