//! The bytes of chunk data, as the three engine contracts carry them.
//!
//! The contract language has `list<u8>` and no records, so chunks, lists of chunks and the
//! small tables travel as bytes in the formats of this module. All numbers are little-endian.
//! Every reader checks its lengths: any input gives a value or an error, never a panic.

mod chunk;
mod light;
mod lists;
mod reader;
mod ticks;

pub use chunk::{decode_chunk, encode_chunk};
pub use light::{decode_light, encode_light};
pub use lists::{
    Neighbour, WorldMeta, decode_chunk_list, decode_loaded, decode_neighbours, decode_positions,
    decode_spawn, encode_chunk_list, encode_loaded, encode_neighbours, encode_positions,
    encode_spawn,
};

/// The version byte that starts a chunk in contract bytes.
pub const CHUNK_FORMAT: u8 = 2;
