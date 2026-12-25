//! `/place structure`: one start, placed into a copy of the running world's chunks.
//!
//! `ponytail:` the copy holds plains as its biome and only the blocks and block entities of
//! the pieces come back, not their mobs and item frames. Upgrade paths: the biomes of the
//! chunks, and the entity codec of the generator.

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::{BlockView, Built};
use orewyn_shared::world::provider::WorldCtx;

use super::VanillaGenerator;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::plot::Plot;
use crate::vanilla::worldgen::features::{Library, library_of};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::WorldgenRandom;
use crate::vanilla::worldgen::structure::{BBox, Start, place_in_chunk};

impl VanillaGenerator {
    pub(super) fn place(
        &self,
        world: &WorldCtx,
        structure: &str,
        at: [i32; 3],
        view: &dyn BlockView,
    ) -> Result<Option<Built>, String> {
        let catalog = self.catalog()?;
        let index = catalog
            .structure(structure)
            .ok_or_else(|| format!("There is no structure with type \"{structure}\""))?;
        let def = &catalog.structures[index];
        let library = library_of(&self.dir).map_err(|e| e.to_string())?;
        let centre = ChunkPos::of_block(at[0], at[2]);
        let failed = |e: DataError| format!("{}: {e}", self.stem.id);
        // As vanilla, a world without structures can have one placed.
        self.with_local(world.seed, true, |local| {
            let structures = local.structures.as_ref().ok_or("no structures")?;
            let start = structures
                .start_anywhere(local.world.borrow().terrain(), index, (centre.x, centre.z))
                .map_err(failed)?;
            let Some(start) = start else {
                return Ok(None);
            };
            let salt = (def.step_index, def.step);
            self.built(&library, &start, salt, world.seed, view)
                .map_err(failed)
        })?
    }

    /// The blocks of `start` over the running world; `None` for a start without pieces.
    fn built(
        &self,
        library: &Library,
        start: &Start,
        (index, step): (usize, usize),
        seed: i64,
        view: &dyn BlockView,
    ) -> Result<Option<Built>, DataError> {
        let Some(all) = start.piece_boxes().reduce(BBox::union) else {
            return Ok(None);
        };
        let dimension = self.stem.dimension;
        let low = ChunkPos::of_block(all.min[0], all.min[2]);
        let high = ChunkPos::of_block(all.max[0], all.max[2]);
        let chunks: Vec<ChunkPos> = (low.x..=high.x)
            .flat_map(|x| (low.z..=high.z).map(move |z| ChunkPos { x, z }))
            .collect();
        let loaded = |c: &ChunkPos| view.state([c.x * 16, dimension.min_y, c.z * 16]).is_some();
        if !chunks.iter().all(loaded) {
            return Ok(Some(Built {
                unloaded: true,
                ..Built::default()
            }));
        }
        // ponytail: every chunk of the box is copied over the whole height, on the tick; a
        // stronghold costs hundreds of MB for a moment. Upgrade path: copy what is written.
        let extent = (dimension.min_y, dimension.height);
        let centre = ChunkPos {
            x: start.chunk.0,
            z: start.chunk.1,
        };
        let of = chunks.iter().copied();
        let mut plot = Plot::copy(view, library, extent, (centre, of), |_, state| state);
        plot.region.seed = seed;
        plot.region.write_anywhere();
        let mut random = WorldgenRandom::new(0);
        for chunk in &chunks {
            // As the decoration of the chunk seeds it, so that a start placed where the
            // world generated one has the same blocks.
            let decoration = random.set_decoration_seed(seed, chunk.x * 16, chunk.z * 16);
            random.set_feature_seed(decoration, java::count(index), java::count(step));
            let mut ctx = Ctx {
                region: &mut plot.region,
                random: &mut random,
                lib: library,
            };
            place_in_chunk(start, &mut ctx, (chunk.x, chunk.z))?;
        }
        Ok(Some(plot.built(view)))
    }
}
