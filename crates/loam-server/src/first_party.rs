//! The providers that the server links in.

use std::path::Path;
use std::sync::Arc;

use anyhow::Context as _;
use loam_config::Config;
use loam_plugin::{PluginId, Toggles};
use loam_vanilla::worldgen::provider::VanillaGenerator;
use loam_vanilla::worldgen::stem::Stem;
use loam_world::provider::WorldStorage;
use loam_world::{BiomeRegistry, BlockRegistry, Dimension};

use crate::world_providers::WorldProviders;

const ANVIL: &str = "vanilla:anvil";
const SLIME: &str = "slime:storage";
const POLAR: &str = "polar:storage";
const STORAGES: [&str; 3] = [ANVIL, POLAR, SLIME];

/// Adds the first-party providers that a world names and the caller did not give.
pub(crate) fn add(
    p: &mut WorldProviders,
    config: &Config,
    blocks: &Arc<BlockRegistry>,
    biomes: &BiomeRegistry,
) -> anyhow::Result<()> {
    const LIGHT: &str = "vanilla:lighting";
    storages(p, config, blocks, biomes)?;
    // `vanilla:blocks`, the block behaviour of every world that loads chunks.
    let dir = config.data_dir.join(loam_edge::VERSION_NAME);
    p.blocks
        .push(Arc::new(loam_vanilla::blocks::VanillaBlocks::load(&dir)?));
    physics(p, config, blocks)?;
    worldgen(p, config, blocks, biomes)?;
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
        let props = loam_vanilla::light::LightProps::from_report(&text)
            .map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
        p.lightings.insert(
            LIGHT.to_owned(),
            Arc::new(loam_vanilla::light::VanillaLighting::new(Arc::new(props))),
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
            Arc::new(
                VanillaGenerator::for_stem(stem, dir, Arc::clone(blocks), biomes.clone())
                    .saving_structures(loam_storage::anvil::structures_opaque)
                    .saving_block_entities(loam_storage::anvil::block_entity_nbt),
            ),
        );
    }
    Ok(())
}

/// Whether the config leaves the vanilla generator `id` on.
fn enabled(toggles: &Toggles, id: &str) -> anyhow::Result<bool> {
    let id: PluginId = id.parse()?;
    Ok(toggles.enabled_in(&id, &WORLDGEN.parse()?))
}

/// The first-party storage providers that worlds name in `storage`.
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
            .any(|w| w.storage.as_deref() == Some(id))
            || config.templates.templates.iter().any(|t| t.storage == id);
        if wants && !p.storages.contains_key(id) {
            let keep = config.worlds.keep_upgrade_backup;
            let storage = storage(id, &config.data_dir, blocks, biomes, keep)?;
            p.storages.insert(id.to_owned(), storage);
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
    keep_upgrade_backup: bool,
) -> anyhow::Result<Arc<dyn WorldStorage>> {
    anyhow::ensure!(
        STORAGES.contains(&id),
        "no storage provider has the ID `{id}`"
    );
    let version = data_version(data_dir)?;
    let upgrader = Arc::new(loam_storage::upgrade::VanillaUpgrade::new(version));
    let codec = || loam_storage::anvil::ChunkCodec {
        registries: loam_storage::anvil::Registries {
            blocks: blocks.clone(),
            biomes: biomes.clone(),
        },
        dimension: Dimension::OVERWORLD,
        data_version: version,
    };
    Ok(match id {
        SLIME => {
            let slime = loam_storage::Slime::new(codec(), upgrader);
            Arc::new(loam_storage::WholeWorld::new(slime))
        }
        POLAR => {
            let polar = loam_storage::Polar::new(blocks.clone(), biomes.clone(), version, upgrader);
            Arc::new(loam_storage::WholeWorld::new(polar))
        }
        _ => Arc::new(anvil_storage(
            data_dir,
            blocks,
            biomes,
            keep_upgrade_backup,
        )?),
    })
}

/// `vanilla:anvil` for the extracted version, with `vanilla:upgrade` for older worlds.
pub(crate) fn anvil_storage(
    data_dir: &Path,
    blocks: &BlockRegistry,
    biomes: &BiomeRegistry,
    keep_upgrade_backup: bool,
) -> anyhow::Result<loam_storage::anvil::AnvilStorage> {
    let version = data_version(data_dir)?;
    let codec = loam_storage::anvil::ChunkCodec {
        registries: loam_storage::anvil::Registries {
            blocks: blocks.clone(),
            biomes: biomes.clone(),
        },
        dimension: Dimension::OVERWORLD,
        data_version: version,
    };
    let upgrade = loam_storage::anvil::Upgrade::new(
        Arc::new(loam_storage::upgrade::VanillaUpgrade::new(version)),
        keep_upgrade_backup,
    );
    Ok(loam_storage::anvil::AnvilStorage::new(codec).with_upgrade(upgrade))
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
    let physics = loam_vanilla::physics::VanillaPhysics::from_report(&text, blocks)
        .map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
    p.physics.insert(PHYSICS.to_owned(), Arc::new(physics));
    Ok(())
}

/// The `DataVersion` of the release that the vanilla data is of.
pub(crate) fn data_version(data_dir: &Path) -> anyhow::Result<i32> {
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
