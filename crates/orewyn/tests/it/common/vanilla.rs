//! The extracted vanilla data that tests compare against (`cargo xtask extract-data`).

use std::path::PathBuf;

use orewyn_shared::world::BiomeRegistry;

/// `data/vanilla/<version>` of the version that the instance speaks.
pub fn dir() -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/vanilla/26.4.1"
    ))
}

/// The biomes of the data, with the IDs that the instance gives them.
pub fn biomes() -> BiomeRegistry {
    let mut names: Vec<String> = std::fs::read_dir(dir().join("data/minecraft/worldgen/biome"))
        .expect("run `cargo xtask extract-data`")
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            Some(format!("minecraft:{}", name.strip_suffix(".json")?))
        })
        .collect();
    names.sort();
    BiomeRegistry::new(names)
}
