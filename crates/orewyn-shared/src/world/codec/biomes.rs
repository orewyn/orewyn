//! Biomes at positions: what `orewyn:world-gen/biomes` and `host:blocks/read.fetch-biomes`
//! carry.

use crate::world::BlockPos;
use crate::world::prelude::*;

/// Positions as three little-endian `i32` each.
#[must_use]
pub fn encode_block_positions(positions: &[BlockPos]) -> Vec<u8> {
    let words = positions.iter().flat_map(|p| [p.x, p.y, p.z]);
    words.flat_map(i32::to_le_bytes).collect()
}

/// Reads [`encode_block_positions`] bytes. `None` is when they are not such bytes.
#[must_use]
pub fn decode_block_positions(bytes: &[u8]) -> Option<Vec<BlockPos>> {
    let (words, rest) = bytes.as_chunks::<4>();
    let (positions, odd) = words.as_chunks::<3>();
    (rest.is_empty() && odd.is_empty()).then(|| {
        let position = |p: &[[u8; 4]; 3]| {
            let [x, y, z] = p.map(i32::from_le_bytes);
            BlockPos { x, y, z }
        };
        positions.iter().map(position).collect()
    })
}

/// Biome IDs as a little-endian `u32` each.
#[must_use]
pub fn encode_biome_ids(ids: &[u32]) -> Vec<u8> {
    ids.iter().flat_map(|id| id.to_le_bytes()).collect()
}

/// Reads [`encode_biome_ids`] bytes. `None` is when they are not such bytes.
#[must_use]
pub fn decode_biome_ids(bytes: &[u8]) -> Option<Vec<u32>> {
    let (words, rest) = bytes.as_chunks::<4>();
    rest.is_empty()
        .then(|| words.iter().map(|id| u32::from_le_bytes(*id)).collect())
}

/// The answer from the host to a plugin: the byte 0 and [`encode_biome_ids`], or the byte 1
/// and why there are none.
#[must_use]
pub fn encode_biomes_answer(answer: &Result<Vec<u32>, String>) -> Vec<u8> {
    match answer {
        Ok(ids) => [&[0][..], &encode_biome_ids(ids)].concat(),
        Err(why) => [&[1][..], why.as_bytes()].concat(),
    }
}

/// Reads [`encode_biomes_answer`] bytes. `None` is when they are not such bytes.
#[must_use]
pub fn decode_biomes_answer(bytes: &[u8]) -> Option<Result<Vec<u32>, String>> {
    match bytes.split_first()? {
        (0, ids) => decode_biome_ids(ids).map(Ok),
        (1, why) => core::str::from_utf8(why).ok().map(|why| Err(why.into())),
        _ => None,
    }
}
