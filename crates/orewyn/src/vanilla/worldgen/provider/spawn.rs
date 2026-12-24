//! The world spawn: the climate search and the walk over the chunks around it, or under a
//! ceiling the first floor that a player can stand on. Vanilla walks finished chunks, so the
//! walk reads decorated ones: a player can spawn on a tree.

use crate::vanilla::worldgen::math::java;
use std::cell::RefCell;
use std::collections::BTreeMap;

use orewyn_shared::world::provider::WorldCtx;
use orewyn_shared::world::{Chunk, ChunkPos, Formats, Strategy};

use super::VanillaGenerator;
use crate::vanilla::worldgen::features::flag;
use crate::vanilla::worldgen::spawn::{
    HeightmapKind, SpawnColumns, spawn_pos_in_chunk, spiral_chunk_offsets,
};
use crate::vanilla::worldgen::terrain::TerrainGenerator;

/// Chunks that the walk generates when it first needs them.
struct Columns<'a> {
    generator: &'a VanillaGenerator,
    world: &'a WorldCtx,
    chunks: RefCell<BTreeMap<(i32, i32), Option<Chunk>>>,
}

impl Columns<'_> {
    fn with<T>(&self, x: i32, z: i32, f: impl FnOnce(&Chunk) -> T) -> Option<T> {
        let key = (x >> 4, z >> 4);
        let mut chunks = self.chunks.borrow_mut();
        let chunk = chunks.entry(key).or_insert_with(|| {
            let formats = Formats {
                blocks: Strategy::Blocks {
                    global_bits: self.generator.blocks.global_bits(),
                },
                biomes: Strategy::Biomes {
                    global_bits: self.generator.biomes.global_bits(),
                },
            };
            let air = self.generator.blocks.state_id("minecraft:air", &[])?;
            let mut chunk = Chunk::empty(
                ChunkPos { x: key.0, z: key.1 },
                self.generator.stem.dimension,
                formats,
                air,
                0,
            );
            let (seed, structures) = (self.world.seed, self.world.structures);
            // Under a ceiling the search wants the bare terrain: any block that is neither
            // air nor fluid is a floor there.
            if self.generator.stem.ceiling {
                self.generator.terrain_into(seed, structures, &mut chunk)
            } else {
                self.generator.decorated_into(seed, structures, &mut chunk)
            }
            .ok()?;
            Some(chunk)
        });
        chunk.as_ref().map(f)
    }

    fn fluid_or_air(&self, x: i32, y: i32, z: i32) -> (bool, bool) {
        let name = self
            .with(x, z, |c| {
                c.block(x, y, z)
                    .and_then(|id| self.generator.blocks.block_name(id).map(str::to_owned))
            })
            .flatten()
            .unwrap_or_else(|| "minecraft:air".to_owned());
        let air = matches!(name.as_str(), "minecraft:air" | "minecraft:cave_air");
        let fluid = matches!(name.as_str(), "minecraft:water" | "minecraft:lava");
        (air, fluid)
    }
}

impl SpawnColumns for Columns<'_> {
    fn min_y(&self) -> i32 {
        self.generator.stem.dimension.min_y
    }

    fn height(&self, kind: HeightmapKind, x: i32, z: i32) -> i32 {
        let kind = match kind {
            HeightmapKind::WorldSurface => orewyn_shared::world::HeightmapKind::WorldSurface,
            HeightmapKind::OceanFloor => orewyn_shared::world::HeightmapKind::OceanFloor,
            HeightmapKind::MotionBlocking => orewyn_shared::world::HeightmapKind::MotionBlocking,
        };
        let value = self
            .with(x, z, |c| {
                c.heightmaps
                    .get(kind, java::index(x & 15), java::index(z & 15))
            })
            .flatten()
            .unwrap_or(0);
        i32::from(value) + self.min_y()
    }

    fn has_fluid(&self, x: i32, y: i32, z: i32) -> bool {
        self.fluid_or_air(x, y, z).1
    }

    fn top_face_full(&self, x: i32, y: i32, z: i32) -> bool {
        // ponytail: a full cube, so that grass, flowers and soul sand do not count. A top
        // slab has a full top face too. Upgrade path: a top face flag in `BlockReport.java`.
        self.with(x, z, |c| c.block(x, y, z))
            .flatten()
            .is_some_and(|state| {
                let (seed, structures) = (self.world.seed, self.world.structures);
                self.generator
                    .with_local(seed, structures, |local| {
                        let world = local.world.borrow();
                        world.registry().has(state, flag::FULL_COLLISION)
                    })
                    .unwrap_or(false)
            })
    }
}

/// `PlayerSpawnFinder` needs an open sky, so under a ceiling orewyn takes the highest floor below the
/// bedrock that has two blocks of air above it.
// ponytail: vanilla never makes a world spawn in a ceiling dimension, so there is nothing to
// match. Upgrade path: the portal position, when portals exist.
fn under_ceiling(columns: &Columns<'_>, top: i32) -> Option<(i32, i32, i32)> {
    let air = |x, y, z| columns.fluid_or_air(x, y, z).0;
    let floor = |x, y, z| {
        let (air, fluid) = columns.fluid_or_air(x, y, z);
        !air && !fluid
    };
    spiral_chunk_offsets().into_iter().find_map(|(dx, dz)| {
        let (x, z) = (dx * 16 + 8, dz * 16 + 8);
        (columns.min_y()..top - 2)
            .rev()
            .find(|&y| floor(x, y, z) && air(x, y + 1, z) && air(x, y + 2, z))
            .map(|y| (x, y + 1, z))
    })
}

/// The spawn of a seed, or `None` when no column of the 11 by 11 chunks around the climate
/// search result is dry and standable.
pub(super) fn find(
    g: &VanillaGenerator,
    world: &WorldCtx,
) -> Result<Option<(i32, i32, i32)>, String> {
    let seed = world.seed;
    let columns = Columns {
        generator: g,
        world,
        chunks: RefCell::new(BTreeMap::new()),
    };
    if g.stem.ceiling {
        let anchors = g.with_terrain(seed, TerrainGenerator::anchors)?;
        return Ok(under_ceiling(&columns, anchors.min_y + anchors.height));
    }
    let (x, z) = g
        .with_terrain(seed, TerrainGenerator::spawn_search)?
        .map_err(|e| e.to_string())?;
    Ok(spiral_chunk_offsets()
        .into_iter()
        .find_map(|(dx, dz)| spawn_pos_in_chunk(&columns, (x >> 4) + dx, (z >> 4) + dz)))
}
