//! The world spawn: the climate search for the origin chunk (`NoiseSpawnFinder`), and the
//! spiral over the chunks around it that picks the first standable column.

mod finder;
mod world_spawn;

#[cfg(test)]
mod tests;

pub use finder::{SpawnTargetPoint, find_spawn_position, parse_spawn_targets};
pub use world_spawn::{
    HeightmapKind, SpawnColumns, level_respawn_pos, spawn_pos_in_chunk, spiral_chunk_offsets,
};
