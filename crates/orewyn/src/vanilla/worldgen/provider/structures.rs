//! The structures that reach a chunk: the beard they need from the noise step, and the data
//! that the chunk saves once it is decorated.

use std::rc::Rc;
use std::sync::Arc;

use super::{Local, VanillaGenerator};
use crate::vanilla::worldgen::features::{ChunkData, FeatureWorld};
use crate::vanilla::worldgen::structure::{Beardifier, Catalog, WorldStructures, chunk_structures};
use crate::vanilla::worldgen::terrain::TerrainGenerator;

/// What the structures around a chunk mean for it; nothing by default.
#[derive(Default)]
pub(super) struct Around {
    pub(super) beard: Option<Beardifier>,
}

impl VanillaGenerator {
    pub(super) fn catalog(&self) -> Result<Arc<Catalog>, String> {
        self.catalog
            .get_or_init(|| {
                Catalog::load(&self.dir).map(Arc::new).map_err(|e| {
                    let id = self.stem.id;
                    format!("{id}: structures: {e} (run `cargo xtask extract-data`)")
                })
            })
            .clone()
    }

    /// The structures of a new worker state, placed by `world`; `None` in a world without them.
    pub(super) fn structures_of(
        &self,
        world: &mut FeatureWorld,
        wanted: bool,
    ) -> Result<Option<Rc<WorldStructures>>, String> {
        if !wanted {
            return Ok(None);
        }
        let structures = Rc::new(WorldStructures::new(self.catalog()?));
        world.set_structures(Rc::clone(&structures));
        Ok(Some(structures))
    }

    /// What the structures around `chunk` mean for it; nothing without structures.
    pub(super) fn shaping(
        &self,
        local: &Local,
        terrain: &TerrainGenerator,
        chunk: (i32, i32),
    ) -> Result<Around, String> {
        let Some(structures) = &local.structures else {
            return Ok(Around::default());
        };
        let id = self.stem.id;
        let failed = |e| format!("{id} chunk {} {}: {e}", chunk.0, chunk.1);
        let near = structures.references(terrain, chunk).map_err(failed)?;
        let catalog = structures.catalog();
        Ok(Around {
            beard: Beardifier::for_chunk(catalog, &near, chunk),
        })
    }

    /// The structure data that `chunk` saves, with its pieces where `data` says they settled.
    pub(super) fn saved(
        &self,
        local: &Local,
        terrain: &TerrainGenerator,
        chunk: (i32, i32),
        data: Option<&ChunkData>,
    ) -> Result<Vec<u8>, String> {
        let (Some(structures), Some(encode)) = (&local.structures, self.encode) else {
            return Ok(Vec::new());
        };
        let id = self.stem.id;
        let failed = |e| format!("{id} chunk {} {}: {e}", chunk.0, chunk.1);
        let near = structures.references(terrain, chunk).map_err(failed)?;
        let own = structures.starts(terrain, chunk).map_err(failed)?;
        for piece in own.iter().flat_map(|s| &s.pieces) {
            piece.restore(data);
        }
        Ok(encode(&chunk_structures(structures.catalog(), &own, &near)))
    }
}
