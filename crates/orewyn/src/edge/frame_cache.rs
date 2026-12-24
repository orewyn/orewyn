//! The framed packets of each chunk and of each entity update, built once and sent to every
//! client that sees it.
//!
//! A chunk behind an [`Arc`] never changes: a changed chunk is a new `Arc`. So the address of a
//! chunk names its content for as long as this cache holds a weak pointer to it, which keeps the
//! address from being used again. Building the packet and compressing it is most of the cost of
//! sending a chunk, and every client of an instance takes the same bytes; encryption, which
//! differs for each client, comes after.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

use orewyn_shared::world::Chunk;

/// The fewest entries before the cache looks for chunks that are gone.
const FIRST_PURGE: usize = 256;

type Frame = Arc<OnceLock<Result<Arc<[u8]>, String>>>;

#[derive(Debug)]
struct Entries<T> {
    by_chunk: BTreeMap<usize, (Weak<T>, Frame)>,
    /// Drop the entries of chunks that are gone when there are this many.
    purge_at: usize,
}

impl<T> Default for Entries<T> {
    fn default() -> Self {
        Self {
            by_chunk: BTreeMap::new(),
            purge_at: 0,
        }
    }
}

/// One frame for each live chunk that was sent.
#[derive(Debug)]
pub(crate) struct FrameCache<T = Chunk> {
    entries: Mutex<Entries<T>>,
}

impl<T> Default for FrameCache<T> {
    fn default() -> Self {
        Self {
            entries: Mutex::default(),
        }
    }
}

impl<T> FrameCache<T> {
    /// The frame of `chunk`: the one that was built before, or `build`'s. Clients that ask for
    /// the same chunk at once wait for one build.
    pub(crate) fn frame(
        &self,
        chunk: &Arc<T>,
        build: impl FnOnce() -> Result<Vec<u8>, String>,
    ) -> Result<Arc<[u8]>, String> {
        let slot = self.slot(chunk);
        slot.get_or_init(|| build().map(Arc::from)).clone()
    }

    fn slot(&self, chunk: &Arc<T>) -> Frame {
        // A panic elsewhere leaves the map whole: carry on.
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        if entries.by_chunk.len() >= entries.purge_at.max(FIRST_PURGE) {
            entries
                .by_chunk
                .retain(|_, (chunk, _)| chunk.strong_count() > 0);
            entries.purge_at = entries.by_chunk.len() * 2;
        }
        let (_, frame) = entries
            .by_chunk
            .entry(Arc::as_ptr(chunk).addr())
            .or_insert_with(|| (Arc::downgrade(chunk), Frame::default()));
        Arc::clone(frame)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "tests fail loudly")]
mod tests;
