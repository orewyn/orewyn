use std::cell::Cell;
use std::sync::Arc;

use orewyn_shared::world::{Chunk, ChunkPos, Dimension, Formats, Strategy};

use super::{FIRST_PURGE, FrameCache};

fn chunk() -> Arc<Chunk> {
    let formats = Formats {
        blocks: Strategy::Blocks { global_bits: 4 },
        biomes: Strategy::Biomes { global_bits: 1 },
    };
    Arc::new(Chunk::empty(
        ChunkPos::default(),
        Dimension::OVERWORLD,
        formats,
        0,
        0,
    ))
}

#[test]
fn a_chunk_is_framed_once_and_a_changed_chunk_again() {
    let cache = FrameCache::default();
    let count = Cell::new(0u8);
    let build = || {
        count.set(count.get() + 1);
        Ok(vec![count.get()])
    };
    let mut first = chunk();

    assert_eq!(*cache.frame(&first, build).unwrap(), [1]);
    assert_eq!(*cache.frame(&Arc::clone(&first), build).unwrap(), [1]);

    // Changing the chunk gives it a new address, though this was its only owner.
    Arc::make_mut(&mut first).set_block(0, 0, 0, 1);
    assert_eq!(*cache.frame(&first, build).unwrap(), [2]);
}

#[test]
fn chunks_that_are_gone_do_not_pile_up() {
    let cache = FrameCache::default();

    for _ in 0..FIRST_PURGE * 8 {
        cache.frame(&chunk(), || Ok(Vec::new())).unwrap();
    }

    assert!(cache.entries.lock().unwrap().by_chunk.len() <= FIRST_PURGE);
}
