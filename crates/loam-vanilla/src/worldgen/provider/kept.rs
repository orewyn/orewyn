//! The undecorated chunks that the features step has made, shared by the workers: each chunk
//! is read by the decoration of the 25 chunks around it, and its terrain costs far more than
//! keeping it.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};

use crate::worldgen::features::ChunkData;

/// Seed, whether structures shape the terrain, and position.
pub(super) type Key = (i64, bool, (i32, i32));

/// The most chunks kept, about 80 MB for the overworld.
// ponytail: blocks are kept as 32-bit state IDs and the oldest goes first. Upgrade path: 16-bit
// IDs, and a kernel step that holds the `carvers` chunks of the neighbours itself.
const MOST: usize = 192;

#[derive(Default)]
struct Inner {
    chunks: BTreeMap<Key, Arc<ChunkData>>,
    /// The keys, oldest first.
    order: VecDeque<Key>,
}

#[derive(Default)]
pub(super) struct Kept(Mutex<Inner>);

impl Kept {
    /// A copy of a kept chunk, for decoration to write into.
    pub(super) fn get(&self, key: &Key) -> Option<ChunkData> {
        let inner = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let found = inner.chunks.get(key).map(Arc::clone);
        // Copy outside the lock.
        drop(inner);
        found.map(|chunk| ChunkData::clone(&chunk))
    }

    pub(super) fn put(&self, key: Key, chunk: &ChunkData) {
        let chunk = Arc::new(chunk.clone());
        let mut inner = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if inner.chunks.insert(key, chunk).is_none() {
            inner.order.push_back(key);
        }
        while inner.order.len() > MOST {
            if let Some(old) = inner.order.pop_front() {
                inner.chunks.remove(&old);
            }
        }
    }
}
