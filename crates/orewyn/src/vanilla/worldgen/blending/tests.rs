use crate::model::world_storage::{WorldMeta, WorldStorage};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use orewyn_shared::world::provider::{OldChunk, OldChunks};
use orewyn_shared::world::{BiomeRegistry, Chunk, ChunkPos, DimensionType};

use super::OldTerrain;
use super::data::cell;
use super::order::iteration_order;

#[test]
fn a_column_sits_on_an_edge_of_its_chunk() {
    let cells: Vec<(i32, i32)> = (0..16).map(cell).collect();
    let west_then_north = [(3, 0), (2, 0), (1, 0), (0, 0), (0, 1), (0, 2), (0, 3)];
    assert_eq!(cells[..7], west_then_north);
    let south_then_east = [
        (0, 4),
        (1, 4),
        (2, 4),
        (3, 4),
        (4, 4),
        (4, 3),
        (4, 2),
        (4, 1),
        (4, 0),
    ];
    assert_eq!(cells[7..], south_then_east);
}

/// What Java's `Long2ObjectOpenHashMap` gives for the same keys.
#[test]
fn old_chunks_come_in_the_order_of_vanillas_map() {
    assert_eq!(iteration_order(&[]), Vec::<usize>::new());
    // The zero key comes first.
    assert_eq!(iteration_order(&[(1, 0), (0, 0)])[0], 1);
}

/// A storage whose old chunks cannot be read.
#[derive(Default)]
struct Broken(AtomicUsize);

impl OldChunks for Broken {
    fn old_chunk(&self, _: &str, _: ChunkPos) -> Result<Option<OldChunk>, String> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Err("broken".to_owned())
    }
}

impl WorldStorage for Broken {
    fn open(&self, _: &str, _: &str, _: &DimensionType) -> Result<WorldMeta, String> {
        Ok(WorldMeta::default())
    }

    fn load(&self, _: &str, chunks: &[ChunkPos]) -> Result<Vec<Option<Chunk>>, String> {
        Ok(chunks.iter().map(|_| None).collect())
    }

    fn save(&self, _: &str, _: &[Chunk]) -> Result<(), String> {
        Ok(())
    }

    fn close(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn a_chunk_that_cannot_be_read_counts_as_new_and_is_asked_for_once() {
    let storage = Arc::new(Broken::default());
    let shared = Arc::clone(&storage);
    let as_storage: Arc<dyn WorldStorage> = shared;
    let biomes = BiomeRegistry::new(Vec::<String>::new());
    let old = OldTerrain::new(as_storage, "world".to_owned(), "".as_ref(), biomes);
    assert!(old.chunk((0, 0)).is_none());
    assert!(old.data((0, 0)).is_ok_and(|data| data.is_none()));
    assert_eq!(storage.0.load(Ordering::Relaxed), 1);
}
