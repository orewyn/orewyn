//! The book-keeping of one chunk that [`WorldChunks`](super::WorldChunks) holds in memory.

use std::sync::{Arc, OnceLock};

use orewyn_shared::world::Chunk;
use orewyn_shared::world::poi::Point;

use super::tickets::Wants;
use super::ticking::Ticking;
use super::tiles::Place;

#[derive(Default)]
#[allow(clippy::struct_excessive_bools, reason = "four independent facts")]
pub(super) struct Entry {
    /// `None` before it is loaded, and when storage could not read it.
    pub chunk: Option<Arc<Chunk>>,
    pub loaded: bool,
    /// A chunk that storage could not read: never generated over, never saved.
    pub failed: bool,
    /// Generation or lighting steps that failed in a row.
    pub failures: u32,
    /// The first tick that may try the step again.
    pub retry_at: u64,
    /// Who wants the chunk, and at which status.
    pub wants: Wants,
    /// Its place in the order of the writing steps, while one is wanted.
    pub place: Option<Place>,
    /// Its place in [`WorldChunks::behind`]: the squared distance to the nearest viewer.
    pub queued: Option<u64>,
    /// With no viewer: the tick from which it may leave memory.
    pub leaves_at: u64,
    /// Rises with each change; a save records the version that it wrote.
    pub version: u64,
    pub saved: u64,
    /// The writer holds it: it is neither written again nor unloaded until that is done.
    pub saving: bool,
    /// The `leaves_at` for which it went to the writer as a leaving chunk.
    pub left: Option<u64>,
    pub reported: bool,
    /// Something in it changed: a copy and a read-only world keep it in memory.
    pub written: bool,
    /// The index of its points of interest, made when a query first needs it, once the chunk
    /// is at `full`. A change of a point or of a claim drops it.
    pub points: OnceLock<Vec<Point>>,
    /// The states in each section that random ticks reach, once they have looked.
    pub ticking: Option<Ticking>,
}

impl Entry {
    /// Whether storage does not have the chunk as it is now.
    pub fn is_unsaved(&self) -> bool {
        !self.failed && self.chunk.is_some() && self.version != self.saved
    }

    /// The chunk to write into: the write is noted, so that a save takes it.
    pub fn edit(&mut self) -> Option<&mut Chunk> {
        let chunk = self.chunk.as_mut()?;
        self.version += 1;
        self.written = true;
        // The caller may change any block.
        self.ticking = None;
        Some(Arc::make_mut(chunk))
    }

    /// Whether a step can still bring the chunk closer to the status that is wanted.
    pub fn is_behind(&self) -> bool {
        !self.failed
            && self
                .wants
                .status()
                .is_some_and(|w| self.chunk.as_ref().is_none_or(|c| c.status < w))
    }
}
