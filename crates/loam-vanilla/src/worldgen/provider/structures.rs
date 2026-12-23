//! The structures that reach a chunk: the beard they need from the noise step, and the data
//! that the chunk saves.

use std::sync::Arc;

use super::{Local, VanillaGenerator};
use crate::worldgen::stem::Stem;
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
                    format!("vanilla:overworld: structures: {e} (run `cargo xtask extract-data`)")
                })
            })
            .clone()
    }

    /// What the structures around `chunk` mean for it, in a world with structures; nothing in
    /// a world or a dimension without them.
    pub(super) fn shaping(
        &self,
        local: &Local,
        terrain: &TerrainGenerator,
        chunk: (i32, i32),
        structures: bool,
    ) -> Result<Around, String> {
        if !self.places_structures(structures) {
            return Ok(Around::default());
        }
        self.around(local, terrain, chunk)
    }

    /// Whether a world with the `structures` key has any in this dimension.
    pub(super) fn places_structures(&self, structures: bool) -> bool {
        structures && self.stem.id == Stem::OVERWORLD.id
    }

    /// This worker's structures, made on first use.
    pub(super) fn structures_of<'a>(
        &self,
        local: &'a Local,
    ) -> Result<&'a WorldStructures, String> {
        if let Some(made) = local.structures.get() {
            return Ok(made);
        }
        let made = WorldStructures::new(self.catalog()?);
        // Each worker owns its `Local`, so nothing else sets the cell.
        Ok(local.structures.get_or_init(|| made))
    }

    /// What the structures around `chunk` mean for it.
    fn around(
        &self,
        local: &Local,
        terrain: &TerrainGenerator,
        chunk: (i32, i32),
    ) -> Result<Around, String> {
        let structures = self.structures_of(local)?;
        let failed = |e| format!("vanilla:overworld chunk {} {}: {e}", chunk.0, chunk.1);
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
