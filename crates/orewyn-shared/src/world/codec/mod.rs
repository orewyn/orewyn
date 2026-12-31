//! The bytes of chunk data, as the world generator contract carries them.
//!
//! The contract language has `list<u8>` and no records. So chunks, lists of chunks and the small
//! tables travel as bytes in the formats of this module. All numbers are little-endian. Every
//! reader checks its lengths: any input gives a value or an error, never a panic.

mod biomes;
mod bulk;
mod chunk;
mod context;
mod light;
mod lists;
mod reader;
mod search;
mod ticks;

pub use biomes::{
    decode_biome_ids, decode_biomes_answer, decode_block_positions, encode_biome_ids,
    encode_biomes_answer, encode_block_positions,
};
pub use bulk::{decode_bulk, encode_bulk};
pub use chunk::{decode_chunk, encode_chunk};
pub use context::{
    decode_area, decode_chunks, decode_world, encode_area, encode_chunks, encode_world,
};
pub use light::{decode_light, encode_light};
pub use lists::{
    Neighbour, decode_neighbours, decode_positions, decode_spawn, encode_neighbours,
    encode_positions, encode_spawn,
};
pub use search::{
    decode_built, decode_found, decode_nearest, decode_old_chunk, encode_built, encode_found,
    encode_nearest, encode_old_chunk,
};

/// The version byte that starts a chunk in contract bytes.
pub const CHUNK_FORMAT: u8 = 2;
