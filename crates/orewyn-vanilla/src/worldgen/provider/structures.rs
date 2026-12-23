//! The structures that reach a chunk: the beard they need from the noise step, and the data
//! that the chunk saves.

use std::rc::Rc;
use std::sync::Arc;

use super::{Local, VanillaGenerator};
use crate::worldgen::features::FeatureWorld;
use crate::worldgen::structure::{Beardifier, Catalog, WorldStructures, chunk_structures};
use crate::worldgen::terrain::TerrainGenerator;

/// What the structures around a chunk mean for it; nothing by default.
#[derive(Default)]
pub(super) struct Around {
    pub(super) beard: Option<Beardifier>,
    /// The opaque part of the chunk; empty for none.
    pub(super) saved: Vec<u8>,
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
        let saved = match self.encode {
            Some(encode) => {
                let own = structures.starts(terrain, chunk).map_err(failed)?;
                encode(&chunk_structures(catalog, &own, &near))
            }
            None => Vec::new(),
        };
        Ok(Around {
            beard: Beardifier::for_chunk(catalog, &near, chunk),
            saved,
        })
    }
}
