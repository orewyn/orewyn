//! The structures that reach a chunk: the beard they need from the noise step, and the data
//! that the chunk saves.

use std::sync::Arc;

use super::{Local, VanillaOverworld};
use crate::structure::{Beardifier, Catalog, WorldStructures, chunk_structures};

/// What the structures around a chunk mean for it; nothing by default.
#[derive(Default)]
pub(super) struct Around {
    pub(super) beard: Option<Beardifier>,
    /// The opaque part of the chunk; empty for none.
    pub(super) saved: Vec<u8>,
}

impl VanillaOverworld {
    fn catalog(&self) -> Result<Arc<Catalog>, String> {
        self.catalog
            .get_or_init(|| {
                Catalog::load(&self.dir).map(Arc::new).map_err(|e| {
                    format!("vanilla:overworld: structures: {e} (run `cargo xtask extract-data`)")
                })
            })
            .clone()
    }

    /// What the structures around `chunk` mean for it.
    pub(super) fn around(&self, local: &Local, chunk: (i32, i32)) -> Result<Around, String> {
        if local.structures.get().is_none() {
            let made = WorldStructures::new(self.catalog()?);
            // Each worker owns its `Local`, so nothing else sets the cell.
            let _ = local.structures.set(made);
        }
        let Some(structures) = local.structures.get() else {
            return Ok(Around::default());
        };
        let failed = |e| format!("vanilla:overworld chunk {} {}: {e}", chunk.0, chunk.1);
        let near = structures
            .references(&local.terrain, chunk)
            .map_err(failed)?;
        let catalog = structures.catalog();
        let saved = match self.encode {
            Some(encode) => {
                let own = structures.starts(&local.terrain, chunk).map_err(failed)?;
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
