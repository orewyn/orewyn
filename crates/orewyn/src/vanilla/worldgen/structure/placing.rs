//! Where the decoration of a chunk places structures: `applyBiomeDecoration` walks the
//! generation steps and, in each, every structure of that step before the step's features.

use crate::vanilla::worldgen::math::java;
use std::collections::BTreeMap;
use std::rc::Rc;

use super::geom::BBox;
use super::piece::Site;
use super::world::{Start, WorldStructures};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::terrain::TerrainGenerator;

/// The starts of one structure that reach a chunk.
#[derive(Debug)]
pub struct Placed {
    /// The generation step.
    pub step: usize,
    /// The structure's place among all structures of the step, which seeds its random source.
    pub index: usize,
    /// The starts, in the order vanilla iterates the chunk's references.
    pub starts: Vec<Rc<Start>>,
}

impl WorldStructures {
    /// The structures that decorating `chunk` places, ordered by step and index.
    ///
    /// # Errors
    /// When the data is malformed.
    pub fn placed(
        &self,
        terrain: &TerrainGenerator,
        chunk: (i32, i32),
    ) -> Result<Vec<Placed>, DataError> {
        let mut by_structure: BTreeMap<usize, Vec<Rc<Start>>> = BTreeMap::new();
        for start in self.references(terrain, chunk)? {
            by_structure.entry(start.structure).or_default().push(start);
        }
        let mut out: Vec<Placed> = by_structure
            .into_iter()
            .filter_map(|(structure, starts)| {
                let def = self.catalog.structures.get(structure)?;
                Some(Placed {
                    step: def.step,
                    index: def.step_index,
                    starts: in_set_order(&starts),
                })
            })
            .collect();
        out.sort_by_key(|p| (p.step, p.index));
        Ok(out)
    }
}

/// `StructureStart.placeInChunk`.
///
/// # Errors
/// When a piece fails.
pub fn place_in_chunk(
    start: &Start,
    ctx: &mut Ctx<'_>,
    chunk: (i32, i32),
) -> Result<(), DataError> {
    let Some(first) = start.pieces.first().map(|p| p.bounding_box()) else {
        return Ok(());
    };
    let centre = [0, 1, 2].map(|a| first.min[a] + (first.max[a] - first.min[a] + 1) / 2);
    let (x, z) = (chunk.0 * 16, chunk.1 * 16);
    let site = Site {
        chunk,
        chunk_box: BBox {
            min: [x, ctx.region.min_y() + 1, z],
            max: [x + 15, ctx.region.max_y(), z + 15],
        },
        pivot: [centre[0], first.min[1], centre[2]],
    };
    for piece in &start.pieces {
        if piece.bounding_box().intersects(&site.chunk_box) {
            piece.post_process(ctx, &site)?;
        }
    }
    match &start.after_place {
        Some(after) => after.after_place(ctx, &site, &start.pieces),
        None => Ok(()),
    }
}

/// `HashCommon.mix`, the hash of fastutil's long sets.
fn mix(key: i64) -> u64 {
    let mut h = key.cast_unsigned().wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^= h >> 32;
    h ^ (h >> 16)
}

/// The starts in the order a `LongOpenHashSet` of their packed chunks iterates them: the
/// chunk `(0, 0)` first, then the table from its last slot down. `starts` are in insertion
/// order.
// ponytail: a table that grows would break ties between colliding keys differently; a chunk
// would need more than 24 starts of one structure.
fn in_set_order(starts: &[Rc<Start>]) -> Vec<Rc<Start>> {
    let keys: Vec<i64> = starts.iter().map(|s| pack(s.chunk)).collect();
    let order = set_order(&keys);
    order.into_iter().map(|i| Rc::clone(&starts[i])).collect()
}

/// `ChunkPos.pack`.
fn pack((x, z): (i32, i32)) -> i64 {
    i64::from(x.cast_unsigned()) | (i64::from(z) << 32)
}

/// The indices of `keys` (distinct, in insertion order) in iteration order.
fn set_order(keys: &[i64]) -> Vec<usize> {
    let size = (keys.len() * 2).next_power_of_two().max(32);
    let mut table: Vec<Option<usize>> = vec![None; size];
    let mut zero = None;
    for (i, &key) in keys.iter().enumerate() {
        if key == 0 {
            zero = Some(i);
            continue;
        }
        let mut at = java::wide_index(mix(key)) & (size - 1);
        while table[at].is_some() {
            at = (at + 1) & (size - 1);
        }
        table[at] = Some(i);
    }
    zero.into_iter()
        .chain(table.into_iter().rev().flatten())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{pack, set_order};

    #[test]
    fn starts_iterate_as_fastutil_does() {
        // Printed by `new LongOpenHashSet()` under Java 25 with fastutil 8.5, keys added in
        // this order.
        let chunks = [(-3, 2), (0, 0), (5, -7), (-3, 3), (12, 40), (1, 1)];
        let keys: Vec<i64> = chunks.iter().map(|&c| pack(c)).collect();
        let order: Vec<(i32, i32)> = set_order(&keys).into_iter().map(|i| chunks[i]).collect();
        assert_eq!(order, EXPECTED);
    }

    const EXPECTED: [(i32, i32); 6] = [(0, 0), (5, -7), (1, 1), (-3, 2), (12, 40), (-3, 3)];
}
