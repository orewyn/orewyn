//! The ring positions of the strongholds (`ChunkGeneratorStructureState`).
//!
//! A position is a seat on a ring, which the seed alone decides, moved to a preferred biome
//! within 112 blocks. The move reads 57 by 57 biomes, so a position is moved when a caller
//! needs it, and a chunk asks only the seats near it.

use crate::vanilla::worldgen::math::java;
use std::cell::Cell;
use std::collections::BTreeSet;

use crate::vanilla::worldgen::biome::SearchMemory;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};
use crate::vanilla::worldgen::terrain::TerrainGenerator;

/// The search radius of the biome nudge, in quarts (112 blocks).
const SEARCH: i32 = 28;

/// How far, in chunks, the nudge moves a position: from the middle of the seat chunk by 26
/// quarts down to 30 quarts up.
pub(super) const NUDGE: i32 = (SEARCH * 4 + 8) >> 4;

/// `findBiomeHorizontal`: a random one, by reservoir, of the quart positions at y 0 around
/// `(x, z)` whose biome is preferred, as a block position.
fn find_biome(
    terrain: &TerrainGenerator,
    (x, z): (i32, i32),
    preferred: &BTreeSet<String>,
    random: &mut LegacyRandom,
) -> Option<(i32, i32)> {
    let (cx, cz) = (x >> 2, z >> 2);
    let mut result = None;
    let mut found = 0;
    // Vanilla searches each position on a worker thread whose search memory lives on from
    // whatever the thread did before; here each search starts with an empty one.
    let mut memory = SearchMemory::default();
    let mut probe = terrain.biome_probe();
    for dz in -SEARCH..=SEARCH {
        for dx in -SEARCH..=SEARCH {
            let (qx, qz) = (cx + dx, cz + dz);
            if preferred.contains(&*probe.biome_with_memory(qx, 0, qz, &mut memory)) {
                if result.is_none() || random.next_int_bounded(found + 1) == 0 {
                    result = Some((qx * 4, qz * 4));
                }
                found += 1;
            }
        }
    }
    result
}

/// One position: its seat chunk, the random of its nudge, and its chunk once it is known.
struct Seat {
    chunk: (i32, i32),
    search: LegacyRandom,
    moved: Cell<Option<(i32, i32)>>,
}

/// The ring positions of one placement and one seed.
pub struct Rings {
    seats: Vec<Seat>,
    preferred: BTreeSet<String>,
}

impl Rings {
    /// `generateRingPositions` up to the biome search: the seats of the `count` positions.
    #[must_use]
    pub fn new(
        seed: i64,
        (distance, spread, count): (i32, i32, i32),
        preferred: &BTreeSet<String>,
    ) -> Self {
        let mut random = LegacyRandom::new(seed);
        let mut angle = random.next_double() * std::f64::consts::PI * 2.0;
        let (mut in_circle, mut circle, mut spread) = (0, 0, spread);
        let mut seats = Vec::new();
        for i in 0..count {
            let dist = f64::from(4 * distance + distance * circle * 6)
                + (random.next_double() - 0.5) * (f64::from(distance) * 2.5);
            // `Math.round`: half up.
            let x = java::d2i((angle.cos() * dist + 0.5).floor());
            let z = java::d2i((angle.sin() * dist + 0.5).floor());
            seats.push(Seat {
                chunk: (x, z),
                search: random.fork(),
                moved: Cell::new(None),
            });
            angle += std::f64::consts::PI * 2.0 / f64::from(spread);
            in_circle += 1;
            if in_circle == spread {
                circle += 1;
                in_circle = 0;
                spread += 2 * spread / (circle + 1);
                spread = spread.min(count - i);
                angle += random.next_double() * std::f64::consts::PI * 2.0;
            }
        }
        Self {
            seats,
            preferred: preferred.clone(),
        }
    }

    /// The number of positions.
    #[must_use]
    pub fn len(&self) -> usize {
        self.seats.len()
    }

    /// Whether there is no position.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.seats.is_empty()
    }

    /// The seat chunk of position `index`; its chunk is at most [`NUDGE`] chunks away on
    /// each axis.
    #[must_use]
    pub fn seat(&self, index: usize) -> Option<(i32, i32)> {
        self.seats.get(index).map(|s| s.chunk)
    }

    /// The chunk of position `index`, moved to a preferred biome on the first call.
    #[must_use]
    pub fn chunk(&self, terrain: &TerrainGenerator, index: usize) -> Option<(i32, i32)> {
        let seat = self.seats.get(index)?;
        if let Some(moved) = seat.moved.get() {
            return Some(moved);
        }
        let (x, z) = seat.chunk;
        let middle = (x * 16 + 8, z * 16 + 8);
        let found = find_biome(terrain, middle, &self.preferred, &mut seat.search.clone());
        let moved = found.map_or((x, z), |(bx, bz)| (bx >> 4, bz >> 4));
        seat.moved.set(Some(moved));
        Some(moved)
    }

    /// Whether `chunk` is the chunk of a position. Only the seats within reach are moved.
    #[must_use]
    pub fn holds(&self, terrain: &TerrainGenerator, chunk: (i32, i32)) -> bool {
        let near =
            |s: &Seat| (s.chunk.0 - chunk.0).abs() <= NUDGE && (s.chunk.1 - chunk.1).abs() <= NUDGE;
        (0..self.seats.len())
            .filter(|i| near(&self.seats[*i]))
            .any(|i| self.chunk(terrain, i) == Some(chunk))
    }

    /// The chunk of every position, in order.
    #[must_use]
    pub fn all(&self, terrain: &TerrainGenerator) -> Vec<(i32, i32)> {
        (0..self.seats.len())
            .filter_map(|i| self.chunk(terrain, i))
            .collect()
    }
}

/// `generateRingPositions`: the chunk of each of the `count` positions.
#[must_use]
pub fn ring_positions(
    terrain: &TerrainGenerator,
    shape: (i32, i32, i32),
    preferred: &BTreeSet<String>,
) -> Vec<(i32, i32)> {
    Rings::new(terrain.seed(), shape, preferred).all(terrain)
}
