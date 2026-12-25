#![no_main]

use std::sync::{Arc, LazyLock};

use libfuzzer_sys::fuzz_target;
use orewyn::storage::anvil::{ChunkCodec, Registries};
use orewyn::storage::{Slime, WorldFile as _, zstd};
use orewyn::storage::upgrade::VanillaUpgrade;
use orewyn_shared::world::{BiomeRegistry, BlockRegistry, Dimension, DimensionType};

const VERSION: i32 = 5141;

static SLIME: LazyLock<Option<(Slime, DimensionType)>> = LazyLock::new(|| {
    let report = r#"{"minecraft:air": {"states": [{"id": 0, "default": true}]}}"#;
    let codec = ChunkCodec {
        registries: Registries {
            blocks: BlockRegistry::from_report(report).ok()?,
            biomes: BiomeRegistry::new(vec!["minecraft:plains".to_owned()]),
        },
        dimension: Dimension::OVERWORLD,
        data_version: VERSION,
    };
    let dimension = DimensionType {
        id: DimensionType::OVERWORLD.to_owned(),
        extent: Dimension {
            min_y: 0,
            height: 16,
            sky_light: true,
        },
        logical_height: 16,
        has_ceiling: false,
        ambient_light: 0.0,
    };
    let upgrader = Arc::new(VanillaUpgrade::new(VERSION));
    Some((Slime::new(codec, upgrader), dimension))
});

// Any bytes as a Slime file, and as the chunk data of one so that the chunk parser is reached
// behind the compression. A world that reads must write and read again.
fuzz_target!(|data: &[u8]| {
    let Some((slime, dimension)) = SLIME.as_ref() else {
        return;
    };
    check(slime, dimension, data);
    let Some((&flags, chunks)) = data.split_first() else {
        return;
    };
    // The same chunk data behind the header of each version that is read.
    for header in [&[12][..], &[13]] {
        let mut file = vec![0xb1, 0x0b];
        file.extend(header);
        file.extend(VERSION.to_be_bytes());
        if header == [13] {
            file.push(flags);
        }
        for part in [chunks, &[]] {
            let Ok(packed) = zstd::compress(part) else {
                return;
            };
            for size in [packed.len(), part.len()] {
                file.extend(u32::try_from(size).unwrap_or(0).to_be_bytes());
            }
            file.extend(packed);
        }
        check(slime, dimension, &file);
    }
});

fn check(slime: &Slime, dimension: &DimensionType, bytes: &[u8]) {
    let Ok(world) = slime.decode(bytes, dimension) else {
        return;
    };
    let Ok(written) = slime.encode(&world, dimension) else {
        return;
    };
    assert!(slime.decode(&written, dimension).is_ok());
}
