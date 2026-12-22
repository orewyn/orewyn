use std::path::Path;

use loam_world::provider::WorldStorage as _;
use loam_world::{Dimension, DimensionType, Formats, Strategy};

use super::*;
use crate::whole::{WholeWorld, WorldFile, WorldImage};

/// A format that keeps only chunk positions, and says that it drops block entities.
struct Positions;

fn chunk(x: i32, z: i32) -> Chunk {
    let formats = Formats {
        blocks: Strategy::Blocks { global_bits: 15 },
        biomes: Strategy::Biomes { global_bits: 6 },
    };
    Chunk::empty(ChunkPos { x, z }, Dimension::OVERWORLD, formats, 0, 0)
}

impl WorldFile for Positions {
    fn decode(&self, bytes: &[u8], _: &DimensionType) -> Result<WorldImage, String> {
        let mut image = WorldImage::default();
        for b in bytes.chunks_exact(2) {
            let c = chunk(i32::from(b[0].cast_signed()), i32::from(b[1].cast_signed()));
            image.chunks.insert(c.pos, c);
        }
        Ok(image)
    }

    fn encode(&self, image: &WorldImage, _: &DimensionType) -> Result<Vec<u8>, String> {
        image
            .chunks
            .keys()
            .flat_map(|p| [p.x, p.z])
            .map(|v| {
                i8::try_from(v)
                    .map(i8::cast_unsigned)
                    .map_err(|e| e.to_string())
            })
            .collect()
    }

    fn losses(&self, _: &Chunk) -> Vec<&'static str> {
        vec!["block entities"]
    }
}

fn open(path: &Path) -> WholeWorld<Positions> {
    let storage = WholeWorld::new(Positions);
    let dimension = DimensionType {
        id: DimensionType::OVERWORLD.to_owned(),
        extent: Dimension::OVERWORLD,
        logical_height: 384,
        has_ceiling: false,
        ambient_light: 0.0,
    };
    storage
        .open("w", path.to_str().unwrap(), &dimension)
        .unwrap();
    storage
}

#[test]
fn copies_every_chunk_and_resumes() {
    let dir = tempfile::tempdir().unwrap();
    let source = open(&dir.path().join("from"));
    let all = [chunk(0, 0), chunk(1, 0), chunk(40, 3), chunk(-40, -3)];
    source.save("w", &all[..3]).unwrap();
    let to = dir.path().join("to");

    let report = convert(&source, &open(&to), "w", |_| {}).unwrap();
    assert_eq!((report.written, report.skipped), (3, 0));
    assert_eq!(report.lost.get("block entities"), Some(&3));

    source.save("w", &all[3..]).unwrap();
    let mut last = None;
    let report = convert(&source, &open(&to), "w", |p| last = Some(p)).unwrap();
    assert_eq!((report.written, report.skipped), (1, 3));
    assert_eq!(last, Some(Progress { done: 4, total: 4 }));
    assert_eq!(open(&to).chunks("w").unwrap().len(), 4);
}
