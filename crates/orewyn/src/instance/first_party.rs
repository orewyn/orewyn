//! The providers that the server links in.

use crate::model::world_storage::WorldStorage;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::config::{Config, FLAT_GENERATOR};
use crate::flat::FlatGenerator;
use crate::storage::anvil::{LinearRegion, RegionFile, RegionFormat};
use anyhow::Context as _;
use orewyn_shared::world::{BiomeRegistry, BlockRegistry, Dimension};

use crate::instance::world_providers::WorldProviders;

mod block_behaviour;

pub(crate) const ANVIL: &str = "vanilla:anvil";
const LINEAR: &str = "linear:storage";
const SLIME: &str = "slime:storage";
const POLAR: &str = "polar:storage";
pub(crate) const PHYSICS: &str = "vanilla:physics";
const STORAGES: [&str; 4] = [ANVIL, LINEAR, POLAR, SLIME];

/// Adds the first-party providers that a world names and the caller did not give.
pub(crate) fn add(
    p: &mut WorldProviders,
    config: &Config,
    blocks: &Arc<BlockRegistry>,
    biomes: &BiomeRegistry,
    tags: &orewyn_datapack::Tags,
) -> anyhow::Result<()> {
    const LIGHT: &str = "vanilla:lighting";
    storages(p, config, blocks, biomes)?;
    let behaviour = block_behaviour::vanilla(config, blocks, biomes, tags)?;
    p.blocks.push(Arc::new(behaviour));
    physics(p, config, blocks)?;
    worldgen(p, blocks, biomes);
    let wants = config
        .worlds
        .worlds
        .iter()
        .any(|w| w.lighting.as_deref() == Some(LIGHT));
    // Temporary worlds with a generator light what it makes.
    let wants = wants || !config.templates.templates.is_empty() || config.worlds.max_saved > 0;
    if wants && !p.lightings.contains_key(LIGHT) {
        let path = config
            .data_dir
            .join(crate::version::VERSION_NAME)
            .join("reports/light.json");
        let text = std::fs::read_to_string(&path).with_context(|| {
            format!("reading {}: run `cargo xtask extract-data`", path.display())
        })?;
        let props = crate::vanilla::light::LightProps::from_report(&text)
            .map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
        p.lightings.insert(
            LIGHT.to_owned(),
            Arc::new(crate::vanilla::light::VanillaLighting::new(Arc::new(props))),
        );
    }
    Ok(())
}

/// The generator of the core.
fn worldgen(p: &mut WorldProviders, blocks: &Arc<BlockRegistry>, biomes: &BiomeRegistry) {
    p.generators
        .entry(FLAT_GENERATOR.to_owned())
        .or_insert_with(|| Arc::new(FlatGenerator::new(Arc::clone(blocks), biomes.clone())));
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
            || config.templates.templates.iter().any(|t| t.storage == id)
            // Saved worlds are Anvil worlds.
            || (id == ANVIL && config.worlds.max_saved > 0);
        if wants && !p.storages.contains_key(id) {
            let keep = config.worlds.keep_upgrade_backup;
            let links = &config.worlds.allowed_links;
            let storage = storage(id, &config.data_dir, blocks, biomes, keep, links)?;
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
    allowed_links: &[PathBuf],
) -> anyhow::Result<Arc<dyn WorldStorage>> {
    anyhow::ensure!(
        STORAGES.contains(&id),
        "no storage provider has the ID `{id}`"
    );
    let version = data_version(data_dir)?;
    let upgrader = Arc::new(crate::storage::upgrade::VanillaUpgrade::new(version));
    let codec = || crate::storage::anvil::ChunkCodec {
        registries: crate::storage::anvil::Registries {
            blocks: blocks.clone(),
            biomes: biomes.clone(),
        },
        dimension: Dimension::OVERWORLD,
        data_version: version,
    };
    Ok(match id {
        SLIME => {
            let slime = crate::storage::Slime::new(codec(), upgrader);
            Arc::new(crate::storage::WholeWorld::new(slime))
        }
        POLAR => {
            let polar =
                crate::storage::Polar::new(blocks.clone(), biomes.clone(), version, upgrader);
            Arc::new(crate::storage::WholeWorld::new(polar))
        }
        _ => {
            let format = folder_format(id).unwrap_or(RegionFile::FORMAT);
            let anvil =
                anvil_storage(data_dir, blocks, biomes, keep_upgrade_backup, allowed_links)?;
            Arc::new(anvil.with_region_format(format))
        }
    })
}

/// The region format of a storage that keeps a world as a vanilla folder, or `None`.
pub(crate) fn folder_format(id: &str) -> Option<RegionFormat> {
    match id {
        ANVIL => Some(RegionFile::FORMAT),
        LINEAR => Some(LinearRegion::FORMAT),
        _ => None,
    }
}

/// Whether a built-in storage, whose `path` names files, has this ID.
pub(crate) fn stores_files(id: &str) -> bool {
    STORAGES.contains(&id)
}

/// `vanilla:anvil` for the extracted version, with `vanilla:upgrade` for older worlds.
pub(crate) fn anvil_storage(
    data_dir: &Path,
    blocks: &BlockRegistry,
    biomes: &BiomeRegistry,
    keep_upgrade_backup: bool,
    allowed_links: &[PathBuf],
) -> anyhow::Result<crate::storage::anvil::AnvilStorage> {
    let version = data_version(data_dir)?;
    let codec = crate::storage::anvil::ChunkCodec {
        registries: crate::storage::anvil::Registries {
            blocks: blocks.clone(),
            biomes: biomes.clone(),
        },
        dimension: Dimension::OVERWORLD,
        data_version: version,
    };
    let upgrade = crate::storage::anvil::Upgrade::new(
        Arc::new(crate::storage::upgrade::VanillaUpgrade::new(version)),
        keep_upgrade_backup,
    );
    Ok(crate::storage::anvil::AnvilStorage::new(codec)
        .with_upgrade(upgrade)
        .with_allowed_links(allowed_links.to_vec()))
}

/// `vanilla:physics`: what worlds name in `physics`, and what stops falling blocks.
fn physics(p: &mut WorldProviders, config: &Config, blocks: &BlockRegistry) -> anyhow::Result<()> {
    if p.physics.contains_key(PHYSICS) {
        return Ok(());
    }
    let path = config
        .data_dir
        .join(crate::version::VERSION_NAME)
        .join("reports/collision.json");
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("reading {}: run `cargo xtask extract-data`", path.display()))?;
    let physics = crate::vanilla::physics::VanillaPhysics::from_report(&text, blocks)
        .map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
    p.physics.insert(PHYSICS.to_owned(), Arc::new(physics));
    Ok(())
}

/// The `DataVersion` of the release that the vanilla data is of.
pub(crate) fn data_version(data_dir: &Path) -> anyhow::Result<i32> {
    let path = data_dir
        .join(crate::version::VERSION_NAME)
        .join("version.json");
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("reading {}: run `cargo xtask extract-data`", path.display()))?;
    let info: serde_json::Value =
        serde_json::from_str(&text).with_context(|| path.display().to_string())?;
    info["world_version"]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .with_context(|| format!("{} has no `world_version`", path.display()))
}
