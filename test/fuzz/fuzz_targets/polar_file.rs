#![no_main]

use std::sync::{Arc, LazyLock};

use libfuzzer_sys::fuzz_target;
use orewyn::storage::{Polar, WorldFile};
use orewyn_shared::world::provider::WorldUpgrader;
use orewyn_shared::world::{BiomeRegistry, BlockRegistry, Dimension, DimensionType};

struct Same;

impl WorldUpgrader for Same {
    fn upgrade(&self, _: &str, _: i32, nbt: &[u8]) -> Result<Vec<u8>, String> {
        Ok(nbt.to_vec())
    }
}

static POLAR: LazyLock<Polar> = LazyLock::new(|| {
    let report = r#"{"minecraft:air":{"states":[{"id":0,"default":true}]},
        "minecraft:stone":{"states":[{"id":1,"default":true}]}}"#;
    let blocks = BlockRegistry::from_report(report).unwrap();
    let biomes = BiomeRegistry::new(vec!["minecraft:plains".into()]);
    Polar::new(blocks, biomes, 5141, Arc::new(Same))
});

// Any bytes as a Polar file: reading never panics, and what is read can be written and read.
// A file that starts without the magic number is the body of an uncompressed version 8 file,
// so that the fuzzer gets past the header and the zstd checksum.
fuzz_target!(|data: &[u8]| {
    let dimension = DimensionType {
        id: DimensionType::OVERWORLD.into(),
        extent: Dimension {
            min_y: 0,
            height: 16,
            sky_light: true,
        },
        logical_height: 16,
        has_ceiling: false,
        ambient_light: 0.0,
    };
    let mut file = Vec::new();
    if !data.starts_with(b"Polr") {
        // Version 8, DataVersion 5141, no compression.
        file.extend_from_slice(b"Polr\x00\x08\x95\x28\x00");
        orewyn::protocol::write_len(&mut file, data.len());
    }
    file.extend_from_slice(data);
    if let Ok(image) = POLAR.decode(&file, &dimension) {
        let out = POLAR.encode(&image, &dimension).expect("what was read");
        POLAR.decode(&out, &dimension).expect("what was written");
    }
});
