//! The ring positions of the strongholds (`ChunkGeneratorStructureState`).

use std::collections::BTreeSet;

use crate::biome::SearchMemory;
use crate::random::{LegacyRandom, RandomSource};
use crate::terrain::TerrainGenerator;

/// The search radius of the biome nudge, in quarts (112 blocks).
const SEARCH: i32 = 28;

/// `findBiomeHorizontal`: a random one, by reservoir, of the quart positions at y 0 around
/// `(x, z)` whose biome is preferred, as a block position.
fn find_biome(
    terrain: &TerrainGenerator,
    (x, z): (i32, i32),
    preferred: &BTreeSet<String>,
    random: &mut LegacyRandom,
    memory: &mut SearchMemory,
) -> Option<(i32, i32)> {
    let (cx, cz) = (x >> 2, z >> 2);
    let mut result = None;
    let mut found = 0;
    for dz in -SEARCH..=SEARCH {
        for dx in -SEARCH..=SEARCH {
            let (qx, qz) = (cx + dx, cz + dz);
            if preferred.contains(&*terrain.biome_with_memory(qx, 0, qz, memory)) {
                if result.is_none() || random.next_int_bounded(found + 1) == 0 {
                    result = Some((qx * 4, qz * 4));
                }
                found += 1;
            }
        }
    }
    result
}

/// `generateRingPositions`: the chunk of each of the `count` positions.
#[must_use]
pub fn ring_positions(
    terrain: &TerrainGenerator,
    (distance, spread, count): (i32, i32, i32),
    preferred: &BTreeSet<String>,
) -> Vec<(i32, i32)> {
    let mut random = LegacyRandom::new(terrain.seed());
    let mut angle = random.next_double() * std::f64::consts::PI * 2.0;
    let (mut in_circle, mut circle, mut spread) = (0, 0, spread);
    let mut out = Vec::new();
    // Vanilla searches the positions on worker threads whose search memory lives on; this
    // keeps one for all of them.
    let mut memory = SearchMemory::default();
    for i in 0..count {
        let dist = f64::from(4 * distance + distance * circle * 6)
            + (random.next_double() - 0.5) * (f64::from(distance) * 2.5);
        // `Math.round`: half up.
        let x = (angle.cos() * dist + 0.5).floor() as i32;
        let z = (angle.sin() * dist + 0.5).floor() as i32;
        let mut search = random.fork();
        let found = find_biome(
            terrain,
            (x * 16 + 8, z * 16 + 8),
            preferred,
            &mut search,
            &mut memory,
        );
        out.push(found.map_or((x, z), |(bx, bz)| (bx >> 4, bz >> 4)));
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
    out
}
