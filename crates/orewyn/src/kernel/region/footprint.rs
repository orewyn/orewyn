//! The sections that a player keeps active.

use crate::model::Section;

/// Blocks in a chunk.
const CHUNK_BLOCKS: f64 = 16.0;

/// The lowest and the highest section that the square of `distance_chunks` chunks around the
/// position overlaps.
pub(crate) fn corners(position: [f64; 3], distance_chunks: u32) -> (Section, Section) {
    let reach = f64::from(distance_chunks) * CHUNK_BLOCKS;
    let [x, _, z] = position;
    (
        Section::of_block(x - reach, z - reach),
        Section::of_block(x + reach, z + reach),
    )
}

/// Every section that overlaps the square of `distance_chunks` chunks around
/// the position, in order.
pub fn footprint(position: [f64; 3], distance_chunks: u32) -> impl Iterator<Item = Section> {
    let (low, high) = corners(position, distance_chunks);
    (low.x..=high.x).flat_map(move |sx| (low.z..=high.z).map(move |sz| Section { x: sx, z: sz }))
}
