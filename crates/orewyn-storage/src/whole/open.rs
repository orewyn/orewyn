//! One open world file.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use orewyn_shared::world::{Chunk, DimensionType};

use super::WorldImage;

pub(super) struct Open {
    pub(super) path: PathBuf,
    pub(super) dimension: DimensionType,
    pub(super) state: Mutex<State>,
    /// Held while the file is written, so that an older snapshot never replaces a newer one.
    pub(super) writing: Mutex<()>,
    pub(super) read_only: bool,
}

pub(super) struct State {
    pub(super) image: WorldImage,
    /// Whether [`WorldStorage::keep`] took chunks that the file does not have.
    pub(super) unwritten: bool,
}

impl Open {
    pub(super) fn writable(&self, world: &str) -> Result<(), String> {
        if self.read_only {
            return Err(format!("world `{world}` is open read-only"));
        }
        Ok(())
    }

    /// Puts chunks into the image, under its lock only for as long as that takes.
    pub(super) fn put(&self, chunks: Vec<Arc<Chunk>>) {
        let mut state = lock(&self.state);
        state.unwritten |= !chunks.is_empty();
        for chunk in chunks {
            state.image.chunks.insert(chunk.pos, chunk);
        }
    }
}

pub(super) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic in another thread leaves the data as it was written: carry on.
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
