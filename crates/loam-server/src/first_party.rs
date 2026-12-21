//! The providers that the server links in.

use std::sync::Arc;

use anyhow::Context as _;
use loam_config::Config;
use loam_world::{BiomeRegistry, BlockRegistry, Dimension};

use crate::world_providers::WorldProviders;

/// Adds the first-party providers that a world names and the caller did not give.
pub(crate) fn add(
    p: &mut WorldProviders,
    config: &Config,
    blocks: &Arc<BlockRegistry>,
    biomes: &BiomeRegistry,
) -> anyhow::Result<()> {
    const LIGHT: &str = "vanilla:lighting";
    anvil(p, config, blocks, biomes)?;
    overworld(p, config, blocks, biomes);
    let wants = config
        .worlds
        .worlds
        .iter()
        .any(|w| w.lighting.as_deref() == Some(LIGHT));
    // Temporary worlds with a generator light what it makes.
    let wants = wants || !config.templates.templates.is_empty();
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

/// `vanilla:anvil`, for worlds that name it in `storage`.
fn anvil(
    p: &mut WorldProviders,
    config: &Config,
    blocks: &BlockRegistry,
    biomes: &BiomeRegistry,
) -> anyhow::Result<()> {
    const ANVIL: &str = "vanilla:anvil";
    let wants = config
        .worlds
        .worlds
        .iter()
        .any(|w| w.storage.as_deref() == Some(ANVIL))
        || config
            .templates
            .templates
            .iter()
            .any(|t| t.storage == ANVIL);
    if !wants || p.storages.contains_key(ANVIL) {
        return Ok(());
    }
    let path = config
        .data_dir
        .join(loam_edge::VERSION_NAME)
        .join("version.json");
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("reading {}: run `cargo xtask extract-data`", path.display()))?;
    let info: serde_json::Value =
        serde_json::from_str(&text).with_context(|| path.display().to_string())?;
    let data_version = info["world_version"]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .with_context(|| format!("{} has no `world_version`", path.display()))?;
    let codec = loam_anvil::ChunkCodec {
        registries: loam_anvil::Registries {
            blocks: blocks.clone(),
            biomes: biomes.clone(),
        },
        dimension: Dimension::OVERWORLD,
        data_version,
    };
    p.storages.insert(
        ANVIL.to_owned(),
        Arc::new(loam_anvil::AnvilStorage::new(codec)),
    );
    Ok(())
}
