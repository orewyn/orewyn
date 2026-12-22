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
    // `vanilla:blocks`, the block behaviour of every world that loads chunks.
    let dir = config.data_dir.join(loam_edge::VERSION_NAME);
    p.blocks
        .push(Arc::new(loam_blocks::VanillaBlocks::load(&dir)?));
    physics(p, config, blocks)?;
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
        .any(|w| w.storage.as_deref() == Some(ANVIL));
    if !wants || p.storages.contains_key(ANVIL) {
        return Ok(());
    }
    let data_version = data_version(&config.data_dir)?;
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

/// `vanilla:physics`, for worlds that name it in `physics`.
fn physics(p: &mut WorldProviders, config: &Config, blocks: &BlockRegistry) -> anyhow::Result<()> {
    const PHYSICS: &str = "vanilla:physics";
    let wants = config
        .worlds
        .worlds
        .iter()
        .any(|w| w.physics.as_deref() == Some(PHYSICS));
    if !wants || p.physics.contains_key(PHYSICS) {
        return Ok(());
    }
    let path = config
        .data_dir
        .join(loam_edge::VERSION_NAME)
        .join("reports/collision.json");
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("reading {}: run `cargo xtask extract-data`", path.display()))?;
    let physics = loam_physics::VanillaPhysics::from_report(&text, blocks)
        .map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
    p.physics.insert(PHYSICS.to_owned(), Arc::new(physics));
    Ok(())
}

/// The `DataVersion` of the release that the vanilla data is of.
pub(crate) fn data_version(data_dir: &std::path::Path) -> anyhow::Result<i32> {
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
