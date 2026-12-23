//! The decorated chunk of [`crate::worldgen::features::FeatureWorld`] in the chunk model.

use loam_world::{Chunk, HeightmapKind};

use super::{Local, VanillaGenerator, convert};
use crate::worldgen::data::DataError;
use crate::worldgen::features::Heightmap;

impl VanillaGenerator {
    /// Fills `chunk` with the terrain, features, biomes and heightmaps of its position.
    pub(super) fn decorated_into(
        &self,
        seed: i64,
        structures: bool,
        chunk: &mut Chunk,
    ) -> Result<(), String> {
        self.with_local(seed, structures, |local| {
            self.decorate_local(local, structures, chunk)
        })?
    }

    fn decorate_local(
        &self,
        local: &Local,
        structures: bool,
        chunk: &mut Chunk,
    ) -> Result<(), String> {
        let id = self.stem.id;
        let (cx, cz) = (chunk.pos.x, chunk.pos.z);
        let mut world = local.world.borrow_mut();
        // The structure data of this chunk is saved with it, whether or not its terrain is kept.
        let saved = self
            .shaping(local, world.terrain(), (cx, cz), structures)?
            .saved;
        let mut failed = None;
        world
            .generate_alone(cx, cz, &mut |world, pos| {
                let key = (local.seed, structures, pos);
                if let Some(chunk) = self.kept.get(&key) {
                    return Ok(chunk);
                }
                let terrain = world.terrain();
                let around = self.shaping(local, terrain, pos, structures).map_err(|e| {
                    failed = Some(e);
                    DataError::invalid("structures")
                })?;
                let (buffer, biomes) =
                    terrain.generate_bearded(pos.0, pos.1, around.beard.as_ref())?;
                let chunk = world.undecorated(pos, &buffer, biomes);
                self.kept.put(key, &chunk);
                Ok(chunk)
            })
            .map_err(|e| failed.unwrap_or_else(|| format!("{id} chunk {cx} {cz}: {e}")))?;
        let air = self.blocks.state_id("minecraft:air", &[]).ok_or("no air")?;
        let extent = chunk.dimension;
        let heights = extent.min_y..=extent.min_y + extent.height - 1;
        // Feature states are the block state IDs of the vanilla report.
        convert::states_into(chunk, heights, air, |x, y, z| Ok(world.state(x, y, z)))?;
        let data = world
            .region()
            .chunk((cx, cz))
            .ok_or_else(|| format!("{id}: chunk {cx} {cz} was not generated"))?;
        convert::biomes(chunk, data.biomes(), &self.biomes)?;
        if let Some(encode) = self.encode_entity {
            convert::block_entities(chunk, data, encode);
        }
        for (kind, map) in MAPS {
            let heights = world
                .region()
                .fresh_heights((cx, cz), map)
                .ok_or_else(|| format!("{id}: no heights for chunk {cx} {cz}"))?;
            let mut out = [0_u16; 256];
            for (to, from) in out.iter_mut().zip(heights) {
                *to = u16::try_from(from).unwrap_or(0);
            }
            chunk.heightmaps.set_map(kind, out);
        }
        chunk.opaque = saved;
        Ok(())
    }
}

/// The chunk model's heightmaps and the vanilla predicate of each.
const MAPS: [(HeightmapKind, Heightmap); 6] = [
    (HeightmapKind::WorldSurfaceWg, Heightmap::WorldSurfaceWg),
    (HeightmapKind::WorldSurface, Heightmap::WorldSurface),
    (HeightmapKind::OceanFloorWg, Heightmap::OceanFloorWg),
    (HeightmapKind::OceanFloor, Heightmap::OceanFloor),
    (HeightmapKind::MotionBlocking, Heightmap::MotionBlocking),
    (
        HeightmapKind::MotionBlockingNoLeaves,
        Heightmap::MotionBlockingNoLeaves,
    ),
];
