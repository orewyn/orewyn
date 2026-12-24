//! `ChunkTerrainBuilder.fillChunk`: every column of a chunk, with the surface extensions.

use super::buffer::ChunkBuffer;
use super::builder::fill_column;
use super::material::{MaterialContext, RuleEvaluator, SurfaceEnv};
use super::surface::{BlockColumn, SurfaceExtensions};
use super::{Block, NoiseChunk};
use crate::vanilla::worldgen::carver::CarvingMask;

/// The frozen ocean step's view of one column of the chunk.
struct Column<'a> {
    chunk: &'a mut ChunkBuffer,
    carving: Option<&'a CarvingMask>,
    x: i32,
    z: i32,
}

impl BlockColumn for Column<'_> {
    fn get_block(&self, y: i32) -> Block {
        self.chunk.get(self.x, y, self.z)
    }

    fn set_block(&mut self, y: i32, block: Block) {
        let (min, max) = (self.chunk.min_y(), self.chunk.max_y());
        let carved = self
            .carving
            .is_some_and(|m| m.is_carved(self.x & 15, y, self.z & 15));
        if y >= min && y <= max && !carved {
            if block.has_fluid() {
                self.chunk.mark(self.x, y, self.z);
            }
            self.chunk.set(self.x, y, self.z, block);
        }
    }
}

/// Fills the chunk of `noise` into `chunk`. `ctx` must carry the surface environment `env`
/// (and the preliminary surface of the chunk) when the rules or the frozen ocean read it.
///
/// # Errors
/// When a biome's temperature data cannot be read.
pub fn fill_chunk(
    chunk: &mut ChunkBuffer,
    noise: &mut NoiseChunk,
    carving: Option<&CarvingMask>,
    ctx: &mut MaterialContext,
    rules: &mut dyn RuleEvaluator,
    extensions: &SurfaceExtensions,
    env: &SurfaceEnv,
) -> Result<(), crate::vanilla::worldgen::data::DataError> {
    let volume = *noise.volume();
    let mut column = super::NoiseColumn::new(volume.min_y, volume.size_y);
    for x in 0..volume.size_x {
        let block_x = volume.block_x(x);
        for z in 0..volume.size_z {
            let block_z = volume.block_z(z);
            noise.prepare_column(x, z, &mut column);
            let initial_height = column.top_block_y() + 1;
            let biome = env.biome(block_x, initial_height, block_z);
            if &*biome == "minecraft:eroded_badlands" {
                extensions.extend_eroded_badlands(&mut column, block_x, block_z);
            }
            fill_column(
                chunk,
                &column,
                block_x,
                block_z,
                carving,
                noise.aquifer(),
                ctx,
                rules,
            );
            if &*biome == "minecraft:frozen_ocean" || &*biome == "minecraft:deep_frozen_ocean" {
                let temperature = env.temperature(&biome)?;
                let sea = env.system.sea_level();
                let mut view = Column {
                    chunk,
                    carving,
                    x: block_x,
                    z: block_z,
                };
                extensions.extend_frozen_ocean(
                    ctx.min_surface_level(),
                    || temperature.melts_iceberg_slightly(block_x, block_z, sea),
                    &mut view,
                    block_x,
                    block_z,
                    initial_height,
                );
            }
        }
    }
    Ok(())
}
