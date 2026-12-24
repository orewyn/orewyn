//! The data pack of the `terrain` set: every biome with an empty feature
//! list. Carvers stay. Generated from the extracted data, never committed.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde_json::{Value, json};

/// The pack's folder name; the server property names it as `file/<name>`.
pub const NAME: &str = "orewyn_terrain";

/// Writes the pack into `<world>/datapacks/` from the biomes in `data/`.
pub fn write(world: &Path, vanilla_data: &Path, data_format: u64) -> Result<()> {
    let pack = world.join("datapacks").join(NAME);
    let out = pack.join("data/minecraft/worldgen/biome");
    fs::create_dir_all(&out)?;
    fs::write(
        pack.join("pack.mcmeta"),
        json!({"pack": {
            "description": "orewyn reference chunks: no features",
            "min_format": data_format,
            "max_format": data_format,
        }})
        .to_string(),
    )?;
    let biomes = vanilla_data.join("minecraft/worldgen/biome");
    for entry in fs::read_dir(&biomes).with_context(|| format!("reading {}", biomes.display()))? {
        let path = entry?.path();
        let mut biome: Value = serde_json::from_slice(&fs::read(&path)?)
            .with_context(|| format!("parsing {}", path.display()))?;
        if let Some(features) = biome.get_mut("features").and_then(Value::as_array_mut) {
            for step in features.iter_mut() {
                *step = json!([]);
            }
        }
        fs::write(
            out.join(path.file_name().context("a biome file has no name")?),
            biome.to_string(),
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_of_every_biome_is_emptied_and_carvers_stay() {
        let dir = std::env::temp_dir().join(format!("orewyn-pack-test-{}", std::process::id()));
        let data = dir.join("data");
        fs::create_dir_all(data.join("minecraft/worldgen/biome")).unwrap();
        fs::write(
            data.join("minecraft/worldgen/biome/plains.json"),
            r#"{"features":[["a"],[],["b","c"]],"carvers":["cave"]}"#,
        )
        .unwrap();
        write(&dir.join("world"), &data, 129).unwrap();
        let pack = dir.join("world/datapacks").join(NAME);
        let biome: Value = serde_json::from_slice(
            &fs::read(pack.join("data/minecraft/worldgen/biome/plains.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(biome["features"], json!([[], [], []]));
        assert_eq!(biome["carvers"], json!(["cave"]));
        let meta = fs::read_to_string(pack.join("pack.mcmeta")).unwrap();
        assert!(meta.contains("\"min_format\":129"));
        fs::remove_dir_all(dir).unwrap();
    }
}
