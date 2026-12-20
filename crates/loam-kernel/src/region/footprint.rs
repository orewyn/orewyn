//! The sections that a player keeps active.

use loam_model::Section;

/// Blocks in a chunk.
const CHUNK_BLOCKS: f64 = 16.0;

/// Every section that overlaps the square of `distance_chunks` chunks around
/// the position, in order.
pub fn footprint(position: [f64; 3], distance_chunks: u32) -> impl Iterator<Item = Section> {
    let reach = f64::from(distance_chunks) * CHUNK_BLOCKS;
    let [x, _, z] = position;
    let low = Section::of_block(x - reach, z - reach);
    let high = Section::of_block(x + reach, z + reach);
    (low.x..=high.x).flat_map(move |sx| (low.z..=high.z).map(move |sz| Section { x: sx, z: sz }))
}
