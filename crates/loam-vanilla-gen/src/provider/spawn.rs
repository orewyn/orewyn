//! The world spawn of the overworld: the climate search, then the walk over the chunks around it.

use std::cell::RefCell;
use std::collections::BTreeMap;

use loam_world::provider::WorldCtx;
use loam_world::{Chunk, ChunkPos, Dimension, Formats, Strategy};

use super::VanillaOverworld;
use crate::spawn::{HeightmapKind, SpawnColumns, spawn_pos_in_chunk, spiral_chunk_offsets};

/// Chunks that the walk generates when it first needs them.
struct Columns<'a> {
    generator: &'a VanillaOverworld,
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
                Dimension::OVERWORLD,
                formats,
                air,
                0,
            );
            self.generator
                .terrain_into(self.world.seed, self.world.structures, &mut chunk)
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
        Dimension::OVERWORLD.min_y
    }

    fn height(&self, kind: HeightmapKind, x: i32, z: i32) -> i32 {
        let kind = match kind {
            HeightmapKind::WorldSurface => loam_world::HeightmapKind::WorldSurface,
            HeightmapKind::OceanFloor => loam_world::HeightmapKind::OceanFloor,
            HeightmapKind::MotionBlocking => loam_world::HeightmapKind::MotionBlocking,
        };
        let value = self
            .with(x, z, |c| {
                c.heightmaps.get(kind, (x & 15) as usize, (z & 15) as usize)
            })
            .flatten()
            .unwrap_or(0);
        i32::from(value) + self.min_y()
    }

    fn has_fluid(&self, x: i32, y: i32, z: i32) -> bool {
        self.fluid_or_air(x, y, z).1
    }

    fn top_face_full(&self, x: i32, y: i32, z: i32) -> bool {
        // At the terrain status every block that is not air or a fluid is a full cube.
        let (air, fluid) = self.fluid_or_air(x, y, z);
        !air && !fluid
    }
}

/// The spawn of a seed, or `None` when no column of the 11 by 11 chunks around the climate
/// search result is dry and standable.
pub(super) fn find(
    g: &VanillaOverworld,
    world: &WorldCtx,
) -> Result<Option<(i32, i32, i32)>, String> {
    let (x, z) = g
        .with_local(world.seed, |l| l.terrain.spawn_search())?
        .map_err(|e| e.to_string())?;
    let columns = Columns {
        generator: g,
        world,
        chunks: RefCell::new(BTreeMap::new()),
    };
    Ok(spiral_chunk_offsets()
        .into_iter()
        .find_map(|(dx, dz)| spawn_pos_in_chunk(&columns, (x >> 4) + dx, (z >> 4) + dz)))
}
