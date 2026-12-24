//! The biome of each block of an upgraded chunk, as the vanilla server makes it when it
//! loads one: the 4x4x4 biomes of the chunk and its neighbours, zoomed with a noise of
//! the world seed.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::vanilla::worldgen::biome::{ChunkBiomes, obfuscate_seed};
use orewyn_shared::world::{BiomeRegistry, Chunk, ChunkPos};

/// Gives `chunk` the zoomed biomes. `around` holds the chunk itself (as it was read,
/// with the biome of its cell at each block) and the neighbours that are stored.
// ponytail: a missing neighbour repeats the biomes at the edge of this chunk, and the
// cells are the old ones. Vanilla generates a missing neighbour, and takes a few
// `lush_caves` cells from the current generator. Upgrade path: ask the generator.
pub(crate) fn zoom(
    chunk: &mut Chunk,
    around: &BTreeMap<ChunkPos, Chunk>,
    seed: i64,
    registry: &BiomeRegistry,
) {
    let Some(centre) = around.get(&chunk.pos) else {
        return;
    };
    let (min_y, height) = (chunk.dimension.min_y, chunk.dimension.height);
    let pos = chunk.pos;
    let cell = |qx: i32, qy: i32, qz: i32| {
        let at = ChunkPos {
            x: qx >> 2,
            z: qz >> 2,
        };
        let y = (qy * 4).clamp(min_y, min_y + height - 1);
        let id = around.get(&at).map_or_else(
            || {
                let edge = |q: i32, c: i32| (q.clamp(c * 4, c * 4 + 3)) * 4;
                centre.biome(edge(qx, pos.x), y, edge(qz, pos.z))
            },
            |c| c.biome(qx * 4, y, qz * 4),
        );
        Arc::from(
            id.and_then(|i| registry.name(i))
                .unwrap_or("minecraft:plains"),
        )
    };
    let biomes = ChunkBiomes::new((pos.x, pos.z), (min_y, height), obfuscate_seed(seed), cell);
    let mut ids: BTreeMap<Arc<str>, Option<u32>> = BTreeMap::new();
    for y in min_y..min_y + height {
        for z in pos.z * 16..pos.z * 16 + 16 {
            for x in pos.x * 16..pos.x * 16 + 16 {
                let name = biomes.biome(x, y, z);
                let id = *ids
                    .entry(Arc::clone(&name))
                    .or_insert_with(|| registry.id(&name));
                if let Some(id) = id {
                    chunk.set_biome(x, y, z, id);
                }
            }
        }
    }
}
