use super::*;
use crate::model::saving::Held;
use orewyn_shared::world::{Dimension, Formats, Strategy};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A format whose file is always one byte over the limit.
struct Huge;

impl WorldFile for Huge {
    fn decode(&self, _: &[u8], _: &DimensionType) -> Result<WorldImage, String> {
        Ok(WorldImage::default())
    }

    fn encode(&self, _: &WorldImage, _: &DimensionType) -> Result<Vec<u8>, String> {
        Ok(vec![0; usize::try_from(MAX_WORLD).unwrap() + 1])
    }
}

fn overworld() -> DimensionType {
    DimensionType {
        id: DimensionType::OVERWORLD.into(),
        extent: Dimension::OVERWORLD,
        logical_height: 384,
        has_ceiling: false,
        ambient_light: 0.0,
    }
}

#[test]
fn a_world_file_over_the_limit_is_not_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    // Sparse: it takes no disk.
    std::fs::File::create(&path)
        .unwrap()
        .set_len(MAX_WORLD + 1)
        .unwrap();
    let error = WholeWorld::new(Huge)
        .open_read_only("w", path.to_str().unwrap(), &overworld())
        .unwrap_err();
    assert!(error.contains("size limit"), "{error}");
}

#[test]
fn a_world_that_could_not_be_read_back_is_not_written() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let storage = WholeWorld::new(Huge);
    let dimension = overworld();
    storage
        .open("w", path.to_str().unwrap(), &dimension)
        .unwrap();
    let error = storage.save("w", &[]).unwrap_err();
    assert!(error.contains("size limit"), "{error}");
    assert!(!path.exists());
}

/// A format that counts its writes, and keeps one waiting while a test holds the gate.
#[derive(Default, Clone)]
struct Gated(Arc<Gate>);

#[derive(Default)]
struct Gate {
    held: Mutex<()>,
    writes: AtomicUsize,
}

impl WorldFile for Gated {
    fn decode(&self, _: &[u8], _: &DimensionType) -> Result<WorldImage, String> {
        Ok(WorldImage::default())
    }

    fn encode(&self, image: &WorldImage, _: &DimensionType) -> Result<Vec<u8>, String> {
        let _open = self.0.held.lock().unwrap();
        self.0.writes.fetch_add(1, Ordering::Relaxed);
        Ok(vec![u8::try_from(image.chunks.len()).unwrap()])
    }
}

fn saving(x: i32) -> Saving {
    let formats = Formats {
        blocks: Strategy::Blocks { global_bits: 9 },
        biomes: Strategy::Biomes { global_bits: 1 },
    };
    let pos = ChunkPos { x, z: 0 };
    Saving {
        chunk: Arc::new(Chunk::empty(pos, Dimension::OVERWORLD, formats, 0, 0)),
        held: Held::default(),
    }
}

#[test]
fn what_is_kept_is_shared_and_written_at_the_next_commit_only() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let format = Gated::default();
    let storage = WholeWorld::new(format.clone());
    storage
        .open("w", path.to_str().unwrap(), &overworld())
        .unwrap();
    let kept = saving(0);
    storage.keep("w", std::slice::from_ref(&kept)).unwrap();
    assert!(!path.exists());
    let loaded = storage.load_shared("w", &[kept.chunk.pos]).unwrap();
    assert!(Arc::ptr_eq(loaded[0].as_ref().unwrap(), &kept.chunk));
    storage.commit("w").unwrap();
    storage.commit("w").unwrap();
    assert_eq!(format.0.writes.load(Ordering::Relaxed), 1);
    assert_eq!(std::fs::read(&path).unwrap(), [1]);
}

#[test]
fn a_write_of_the_file_keeps_no_load_or_keep_waiting() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let format = Gated::default();
    let storage = WholeWorld::new(format.clone());
    storage
        .open("w", path.to_str().unwrap(), &overworld())
        .unwrap();
    storage.keep("w", &[saving(0)]).unwrap();
    let gate = format.0.held.lock().unwrap();
    std::thread::scope(|scope| {
        let commit = scope.spawn(|| storage.commit("w"));
        storage.keep("w", &[saving(1)]).unwrap();
        let at = ChunkPos { x: 1, z: 0 };
        assert!(storage.load_shared("w", &[at]).unwrap()[0].is_some());
        drop(gate);
        commit.join().unwrap().unwrap();
    });
    // What came during the write is in the next one, or was in that one.
    storage.close("w").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), [2]);
}
