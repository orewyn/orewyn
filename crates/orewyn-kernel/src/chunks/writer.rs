//! The thread that writes the chunks of one world to storage, so that no tick waits for a disk
//! ([ADR-2953](../../../../docs/adr/ADR-2953-chunks-are-saved-beside-the-ticks.md)).

use std::io;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

use orewyn_shared::world::ChunkPos;

use crate::kernel::tick::pool::spawn_thread;
use crate::model::saving::Saving;
use crate::model::world_storage::WorldStorage;

/// The chunks of one storage call. With none, it is a commit of what storage kept.
pub(super) struct Batch {
    pub chunks: Vec<Saving>,
    /// The version of each chunk that is written.
    pub versions: Vec<(ChunkPos, u64)>,
}

impl Batch {
    pub(super) const fn commit() -> Self {
        Self {
            chunks: Vec::new(),
            versions: Vec::new(),
        }
    }
}

/// What storage said about one batch.
pub(super) struct Done {
    pub versions: Vec<(ChunkPos, u64)>,
    pub result: Result<(), String>,
}

/// Batches go in, and come back done in the same order. Dropping it waits for every batch
/// that it holds.
// ponytail: one thread writes all batches of a world in turn. Upgrade path: one for each
// region file.
pub(super) struct Writer {
    batches: Option<Sender<Batch>>,
    /// Behind a lock only because a world is read from other threads; one thread takes from it.
    done: Mutex<Receiver<Done>>,
    thread: Option<JoinHandle<()>>,
}

impl Writer {
    pub(super) fn start(storage: Arc<dyn WorldStorage>, world: String) -> io::Result<Self> {
        let (batches, inbox) = channel::<Batch>();
        let (outbox, done) = channel();
        let thread = spawn_thread("orewyn-chunk-writer", move || {
            for batch in inbox {
                let result = if batch.chunks.is_empty() {
                    storage.commit(&world)
                } else {
                    storage.save_shared(&world, &batch.chunks)
                };
                let done = Done {
                    result,
                    versions: batch.versions,
                };
                if outbox.send(done).is_err() {
                    break;
                }
            }
        })?;
        Ok(Self {
            batches: Some(batches),
            done: Mutex::new(done),
            thread: Some(thread),
        })
    }

    pub(super) fn send(&self, batch: Batch) {
        // A thread that is gone shows when its results are asked for.
        if let Some(batches) = &self.batches {
            let _ = batches.send(batch);
        }
    }

    /// The next batch that is done: waited for, or only if there is one. An error when the
    /// thread is gone, which only a panic of the storage does.
    pub(super) fn next(&self, wait: bool) -> Result<Option<Done>, ()> {
        use std::sync::mpsc::TryRecvError;
        let inbox = self.done.lock().unwrap_or_else(PoisonError::into_inner);
        if wait {
            return inbox.recv().map(Some).map_err(|_| ());
        }
        match inbox.try_recv() {
            Ok(done) => Ok(Some(done)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(()),
        }
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.batches = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
