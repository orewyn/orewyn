//! The served chunk without its features: the terrain step alone.

use orewyn_shared::world::Chunk;

use super::{VanillaGenerator, convert};

impl VanillaGenerator {
    /// Fills `chunk` with the terrain, biomes and heightmaps of its position.
    pub(super) fn terrain_into(
        &self,
        seed: i64,
        structures: bool,
        chunk: &mut Chunk,
    ) -> Result<(), String> {
        let (cx, cz) = (chunk.pos.x, chunk.pos.z);
        let failed = |e| format!("{} chunk {cx} {cz}: {e}", self.stem.id);
        let (buffer, biomes, saved) = self.with_local(seed, structures, |local| {
            let world = local.world.borrow();
            let around = self.shaping(local, world.terrain(), (cx, cz))?;
            world
                .terrain()
                .generate_bearded(cx, cz, around.beard.as_ref())
                .map_err(failed)
                .and_then(|(buffer, biomes)| {
                    let saved = self.saved(local, world.terrain(), (cx, cz), None)?;
                    Ok((buffer, biomes, saved))
                })
        })??;
        convert::fill(chunk, &buffer, &biomes, &self.blocks, &self.biomes)?;
        chunk.prime_heightmaps(&self.blocks);
        chunk.opaque = saved;
        Ok(())
    }
}
