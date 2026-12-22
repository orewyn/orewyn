//! The providers that the server links in.

use std::path::Path;
use std::sync::Arc;

use anyhow::Context as _;
use loam_config::Config;
use loam_world::provider::WorldStorage;
use loam_world::{BiomeRegistry, BlockRegistry, Dimension};

use crate::world_providers::WorldProviders;

const ANVIL: &str = "vanilla:anvil";
const SLIME: &str = "slime:storage";
const STORAGES: [&str; 2] = [ANVIL, SLIME];

/// Adds the first-party providers that a world names and the caller did not give.
pub(crate) fn add(
    p: &mut WorldProviders,
    config: &Config,
    blocks: &Arc<BlockRegistry>,
    biomes: &BiomeRegistry,
) -> anyhow::Result<()> {
    const LIGHT: &str = "vanilla:lighting";
    storages(p, config, blocks, biomes)?;
    overworld(p, config, blocks, biomes);
    let wants = config
        .worlds
        .worlds
        .iter()
        .any(|w| w.lighting.as_deref() == Some(LIGHT));
    if wants && !p.lightings.contains_key(LIGHT) {
        let path = config
            .data_dir
            .join(loam_edge::VERSION_NAME)
            .join("reports/light.json");
        let text = std::fs::read_to_string(&path).with_context(|| {
            format!("reading {}: run `cargo xtask extract-data`", path.display())
        })?;
        let props = loam_light::LightProps::from_report(&text)
            .map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
        p.lightings.insert(
            LIGHT.to_owned(),
            Arc::new(loam_light::VanillaLighting::new(Arc::new(props))),
        );
    }
    Ok(())
}

/// `vanilla:overworld`, for worlds that name it in `generator`.
fn overworld(
    p: &mut WorldProviders,
    config: &Config,
    blocks: &Arc<BlockRegistry>,
    biomes: &BiomeRegistry,
) {
    const OVERWORLD: &str = "vanilla:overworld";
    let wants = config
        .worlds
        .worlds
        .iter()
        .any(|w| w.generator.as_deref() == Some(OVERWORLD));
    if wants && !p.generators.contains_key(OVERWORLD) {
        let dir = config.data_dir.join(loam_edge::VERSION_NAME);
        p.generators.insert(
            OVERWORLD.to_owned(),
            Arc::new(loam_vanilla_gen::provider::VanillaOverworld::new(
                dir,
                Arc::clone(blocks),
                biomes.clone(),
            )),
        );
    }
}

/// The storage providers, for worlds that name one in `storage`.
fn storages(
    p: &mut WorldProviders,
    config: &Config,
    blocks: &BlockRegistry,
    biomes: &BiomeRegistry,
) -> anyhow::Result<()> {
    for id in STORAGES {
        let wants = config
            .worlds
            .worlds
            .iter()
            .any(|w| w.storage.as_deref() == Some(id));
        if wants && !p.storages.contains_key(id) {
            p.storages.insert(
                id.to_owned(),
                storage(id, &config.data_dir, blocks, biomes)?,
            );
        }
    }
    Ok(())
}

/// The first-party storage provider `id`, for worlds and for the converter.
pub(crate) fn storage(
    id: &str,
    data_dir: &Path,
    blocks: &BlockRegistry,
    biomes: &BiomeRegistry,
) -> anyhow::Result<Arc<dyn WorldStorage>> {
    anyhow::ensure!(
        STORAGES.contains(&id),
        "no storage provider has the ID `{id}`"
    );
    let codec = loam_anvil::ChunkCodec {
        registries: loam_anvil::Registries {
            blocks: blocks.clone(),
            biomes: biomes.clone(),
        },
        dimension: Dimension::OVERWORLD,
        data_version: data_version(data_dir)?,
    };
    Ok(match id {
        SLIME => {
            let upgrader = Arc::new(loam_upgrade::VanillaUpgrade::new(codec.data_version));
            Arc::new(loam_storage::WholeWorld::new(loam_storage::Slime::new(
                codec, upgrader,
            )))
        }
        _ => Arc::new(loam_anvil::AnvilStorage::new(codec)),
    })
}

/// The `DataVersion` of the extracted data.
fn data_version(data_dir: &Path) -> anyhow::Result<i32> {
    let path = data_dir.join(loam_edge::VERSION_NAME).join("version.json");
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("reading {}: run `cargo xtask extract-data`", path.display()))?;
    let info: serde_json::Value =
        serde_json::from_str(&text).with_context(|| path.display().to_string())?;
    info["world_version"]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .with_context(|| format!("{} has no `world_version`", path.display()))
}
