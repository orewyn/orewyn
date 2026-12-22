//! The providers that the server links in.

use std::sync::Arc;

use anyhow::Context as _;
use loam_config::Config;
use loam_plugin::{PluginId, Toggles};
use loam_vanilla_gen::provider::VanillaGenerator;
use loam_vanilla_gen::stem::Stem;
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
    worldgen(p, config, blocks, biomes)?;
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

/// The parent of the vanilla generators: `[plugins] "vanilla:worldgen" = false` turns all of
/// them off ([ADR 0137](../../../docs/adr/0137-the-vanilla-worldgen-parent-id.md)).
const WORLDGEN: &str = "vanilla:worldgen";

/// The vanilla generators that worlds name in `generator`.
fn worldgen(
    p: &mut WorldProviders,
    config: &Config,
    blocks: &Arc<BlockRegistry>,
    biomes: &BiomeRegistry,
) -> anyhow::Result<()> {
    let toggles = Toggles::new(config.plugins.toggles.iter().map(|(k, v)| (k.as_str(), *v)))?;
    for stem in Stem::ALL {
        let Some(world) = config
            .worlds
            .worlds
            .iter()
            .find(|w| w.generator.as_deref() == Some(stem.id))
        else {
            continue;
        };
        if p.generators.contains_key(stem.id) {
            continue;
        }
        anyhow::ensure!(
            enabled(&toggles, stem.id)?,
            "world `{}` has `generator = \"{}\"`, which `[plugins]` turns off",
            world.id,
            stem.id
        );
        let dir = config.data_dir.join(loam_edge::VERSION_NAME);
        p.generators.insert(
            stem.id.to_owned(),
            Arc::new(VanillaGenerator::for_stem(
                stem,
                dir,
                Arc::clone(blocks),
                biomes.clone(),
            )),
        );
    }
    Ok(())
}

/// Whether the config leaves the vanilla generator `id` on.
fn enabled(toggles: &Toggles, id: &str) -> anyhow::Result<bool> {
    let id: PluginId = id.parse()?;
    Ok(toggles.enabled_in(&id, &WORLDGEN.parse()?))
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
