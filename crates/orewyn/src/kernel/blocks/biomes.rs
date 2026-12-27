//! Biomes that plugins set.

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::Pos;

use crate::kernel::chunks::Write;
use crate::kernel::tick::State;

impl State {
    /// Sets the biomes that a plugin asked for.
    pub(crate) fn write_biomes(&mut self, world: &str, biomes: &[(Pos, u32)]) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        chunks.load_for_write(&self.pool, biomes.iter().map(|(p, _)| *p));
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        for (pos, biome) in biomes {
            if let Some(Write::Biome(pos, biome)) = chunks.hold(Write::Biome(*pos, *biome))
                && chunks.set_biome(pos, biome)
            {
                changed.biomes.insert(ChunkPos::of_block(pos[0], pos[2]));
            }
        }
    }
}
