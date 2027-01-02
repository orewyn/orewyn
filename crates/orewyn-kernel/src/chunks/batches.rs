//! How the chunks of a save are cut into storage calls.

use std::sync::Arc;

use orewyn_shared::world::ChunkPos;

use super::world::WorldChunks;
use super::writer::Batch;
use crate::model::saving::Saving;

/// The most chunks of one region that one storage call saves. A storage call syncs the files
/// that it writes, so a full region takes two calls, which two threads can encode.
const SAVE_BATCH: usize = 512;

impl WorldChunks {
    /// The changed ones of these chunks (or of all), in the batches that storage takes. Each
    /// holds chunks of one region, unless the format takes more.
    pub(super) fn batches(&self, only: Option<&[ChunkPos]>, again: bool) -> Vec<Batch> {
        let Some(storage) = &self.providers.storage else {
            return Vec::new();
        };
        if self.settings.read_only || self.backing_up {
            return Vec::new();
        }
        let mut snapshot = self.dirty(only, again);
        // A format that rewrites whole files takes them all at once.
        let whole = storage.saves_whole() || storage.rewrites_regions();
        if !whole {
            snapshot.sort_by_key(|(p, _, _)| (p.x >> 5, p.z >> 5));
        }
        snapshot
            .chunk_by(|(a, ..), (b, ..)| whole || (a.x >> 5, a.z >> 5) == (b.x >> 5, b.z >> 5))
            .flat_map(|region| region.chunks(if whole { region.len() } else { SAVE_BATCH }))
            .map(|part| Batch {
                chunks: part
                    .iter()
                    .map(|(p, _, c)| Saving {
                        chunk: Arc::clone(c),
                        held: self.held(*p),
                    })
                    .collect(),
                versions: part.iter().map(|(p, v, _)| (*p, *v)).collect(),
            })
            .collect()
    }
}
