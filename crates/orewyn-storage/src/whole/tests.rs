use super::*;
use orewyn_shared::world::Dimension;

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
