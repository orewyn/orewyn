//! The `noise` status of one chunk.

use std::sync::Arc;

use super::super::material::MaterialContext;
use super::super::{Bound, ChunkBuffer, NoiseChunk, fill_chunk};
use super::TerrainGenerator;
use crate::vanilla::worldgen::biome::ChunkBiomes;
use crate::vanilla::worldgen::blending;
use crate::vanilla::worldgen::carver::{ChunkPos, generate_carving_mask};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::structure::Beardifier;
use crate::vanilla::worldgen::volume::Volume;

impl TerrainGenerator {
    /// Like [`Self::generate_with_biomes`], with the terrain shaped around structures.
    ///
    /// # Errors
    /// When the data of a rule or a biome is missing or malformed.
    pub fn generate_bearded(
        &self,
        cx: i32,
        cz: i32,
        beard: Option<&Beardifier>,
    ) -> Result<(ChunkBuffer, Arc<ChunkBiomes>), DataError> {
        if let Some(layers) = &self.layers {
            let biomes = Arc::new(self.chunk_biomes(cx, cz));
            return Ok((layers.chunk(self.stem.dimension), biomes));
        }
        // The biomes of the 3 by 3 chunks around are read too, each with its own blender.
        for (dx, dz) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
            self.blender((cx + dx, cz + dz))?;
        }
        let blender = self.blender((cx, cz))?;
        blending::with(blender, || self.noise_terrain(cx, cz, beard))
    }

    /// The terrain of [`Self::generate_bearded`] for a world with noise.
    fn noise_terrain(
        &self,
        cx: i32,
        cz: i32,
        beard: Option<&Beardifier>,
    ) -> Result<(ChunkBuffer, Arc<ChunkBiomes>), DataError> {
        let anchors = self.anchors();
        let volume = Volume::new(
            [16, java::index(anchors.height), 16],
            [cx * 16, anchors.min_y, cz * 16],
        );
        let aquifer = self.aquifer(&volume);
        let mut noise = NoiseChunk::with_beard(volume, &self.final_density, aquifer, beard);
        let carving = generate_carving_mask(
            self.seed,
            ChunkPos { x: cx, z: cz },
            anchors,
            (anchors.min_y, anchors.min_y + anchors.height - 1),
            7,
            |source| self.carvers_of(source),
        );
        let carving = carving.map(|mut mask| {
            let blender = blending::current();
            if let Some(keep) = blender.as_ref().and_then(|b| b.carve_filter()) {
                mask.retain(keep);
            }
            mask
        });
        let (env, biomes) = self.env(cx, cz)?;
        let mut ctx = MaterialContext::with_env(Arc::clone(&env));
        let surface = Volume::new([16, 1, 16], [cx * 16, 0, cz * 16]);
        let levels = Bound::sample_volume(&self.chunk_surface_level, &surface);
        ctx.set_preliminary_surface(levels, surface);
        ctx.set_chunk(volume);
        let mut evaluator = self.rule.compile(&mut ctx);
        let mut chunk = ChunkBuffer::new(anchors.min_y, java::index(anchors.height));
        fill_chunk(
            &mut chunk,
            &mut noise,
            carving.as_ref(),
            &mut ctx,
            evaluator.as_mut(),
            &self.extensions,
            &env,
        )?;
        Ok((chunk, biomes))
    }
}
