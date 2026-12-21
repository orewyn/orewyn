//! The packets of chunks that are shared: each is encoded once and the bytes are reused while the
//! same chunk object lives ([ADR 0129](../../../docs/adr/0129-the-shared-chunk-packet-cache.md)).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, Weak};

use loam_world::{BlockRegistry, Chunk};

use crate::chunk_wire::level_chunk;
use crate::error::EdgeError;
use crate::io::encode;

/// Entries after which the ones whose chunk is gone are dropped.
const SWEEP_AT: usize = 1024;

type Entry = (Weak<Chunk>, Arc<[u8]>);

#[derive(Debug, Default)]
struct Entries {
    /// By the address of the chunk; the weak reference keeps the address from being reused.
    by_chunk: BTreeMap<usize, Entry>,
    sweep_at: usize,
}

/// The encoded `level_chunk_with_light` packets of live chunks.
// ponytail: an entry is per chunk object, not per light state. Upgrade path: none needed until
// light updates in 0.2.1.
#[derive(Debug, Default)]
pub(crate) struct ChunkCache(Mutex<Entries>);

impl ChunkCache {
    /// The payload of the packet of `chunk`.
    pub(crate) fn packet(
        &self,
        chunk: &Arc<Chunk>,
        reg: Option<&BlockRegistry>,
    ) -> Result<Arc<[u8]>, EdgeError> {
        let key = Arc::as_ptr(chunk) as usize;
        let lock = || {
            self.0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        };
        if let Some((weak, bytes)) = lock().by_chunk.get(&key)
            && std::ptr::eq(weak.as_ptr(), Arc::as_ptr(chunk))
        {
            return Ok(Arc::clone(bytes));
        }
        let bytes: Arc<[u8]> = encode(&level_chunk(chunk, reg)?).into();
        let mut entries = lock();
        if entries.by_chunk.len() >= entries.sweep_at.max(SWEEP_AT) {
            entries.by_chunk.retain(|_, (w, _)| w.strong_count() > 0);
            entries.sweep_at = entries.by_chunk.len() * 2;
        }
        entries
            .by_chunk
            .insert(key, (Arc::downgrade(chunk), Arc::clone(&bytes)));
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use loam_world::{ChunkPos, Dimension, Formats, Strategy};

    use super::*;

    fn chunk() -> Chunk {
        let formats = Formats {
            blocks: Strategy::Blocks { global_bits: 15 },
            biomes: Strategy::Biomes { global_bits: 7 },
        };
        Chunk::empty(ChunkPos { x: 0, z: 0 }, Dimension::OVERWORLD, formats, 0, 0)
    }

    #[test]
    fn a_shared_chunk_is_encoded_once_and_a_written_one_again() {
        let cache = ChunkCache::default();
        let mut mine = Arc::new(chunk());
        let first = cache.packet(&mine, None).unwrap();
        assert!(Arc::ptr_eq(&first, &cache.packet(&mine, None).unwrap()));
        Arc::make_mut(&mut mine).set_block(1, 2, 3, 1);
        let second = cache.packet(&mine, None).unwrap();
        assert_ne!(first, second);
    }
}
