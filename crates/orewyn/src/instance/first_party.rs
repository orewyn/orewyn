//! The providers that the server links in.

use crate::instance::vanilla::{extracted, json};
use crate::model::world_storage::WorldStorage;
use std::path::Path;
use std::sync::Arc;

use crate::config::{Config, FLAT_GENERATOR, RegionCompression, WorldSettings};
use crate::flat::FlatGenerator;
use crate::storage::anvil::{Compression, LinearRegion, RegionFile, RegionFormat};
use anyhow::Context as _;
use orewyn_shared::world::behaviour::BlockBehaviour;
use orewyn_shared::world::physics::Physics;
use orewyn_shared::world::{BiomeRegistry, BlockRegistry, Dimension};

use crate::instance::tagged::Tagged;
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
    tagged: &mut Tagged,
) -> anyhow::Result<()> {
    const LIGHT: &str = "vanilla:lighting";
    storages(p, config, blocks, biomes)?;
    let behaviour = behaviour(config, blocks, biomes, tags)?;
    tagged.blocks = Some(Arc::clone(&behaviour));
    p.blocks.push(behaviour);
    if !p.physics.contains_key(PHYSICS) {
        let physics = vanilla_physics(config, blocks, tags)?;
        tagged.physics = Some(Arc::clone(&physics));
        p.physics.insert(PHYSICS.to_owned(), physics);
    }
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
        let text = extracted(&path)?;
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
            let worlds = &config.worlds;
            let storage = storage(id, &config.data_dir, blocks, biomes, worlds)?;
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
    worlds: &WorldSettings,
) -> anyhow::Result<Arc<dyn WorldStorage>> {
    anyhow::ensure!(
        STORAGES.contains(&id),
        "no storage provider has the ID `{id}`"
    );
    let version = data_version(data_dir)?;
    let upgrader = Arc::new(crate::storage::upgrade::VanillaUpgrade::new(version));
    let codec = || chunk_codec(blocks, biomes, version);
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
            let anvil = anvil_storage(data_dir, blocks, biomes, worlds)?;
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
    worlds: &WorldSettings,
) -> anyhow::Result<crate::storage::anvil::AnvilStorage> {
    let version = data_version(data_dir)?;
    let upgrade = crate::storage::anvil::Upgrade::new(
        Arc::new(crate::storage::upgrade::VanillaUpgrade::new(version)),
        worlds.keep_upgrade_backup,
    );
    let compression = match worlds.region_file_compression {
        RegionCompression::Deflate => Compression::Zlib,
        RegionCompression::Lz4 => Compression::Lz4,
        RegionCompression::None => Compression::None,
    };
    Ok(
        crate::storage::anvil::AnvilStorage::new(chunk_codec(blocks, biomes, version))
            .with_upgrade(upgrade)
            .with_allowed_links(worlds.allowed_links.clone())
            .with_compression(compression)
            .with_clock(Arc::new(crate::clock::SystemClock)),
    )
}

/// The chunk codec of the built-in storages, for one extracted version.
fn chunk_codec(
    blocks: &BlockRegistry,
    biomes: &BiomeRegistry,
    data_version: i32,
) -> crate::storage::anvil::ChunkCodec {
    crate::storage::anvil::ChunkCodec {
        registries: crate::storage::anvil::Registries {
            blocks: blocks.clone(),
            biomes: biomes.clone(),
        },
        dimension: Dimension::OVERWORLD,
        data_version,
    }
}

/// `vanilla:blocks`, with what `[plugins]` leaves of it.
pub(super) fn behaviour(
    config: &Config,
    blocks: &Arc<BlockRegistry>,
    biomes: &BiomeRegistry,
    tags: &orewyn_datapack::Tags,
) -> anyhow::Result<Arc<dyn BlockBehaviour>> {
    let behaviour = block_behaviour::vanilla(config, blocks, biomes, tags)?;
    Ok(Arc::new(behaviour))
}

/// `vanilla:physics`: what worlds name in `physics`, and what stops falling blocks.
pub(super) fn vanilla_physics(
    config: &Config,
    blocks: &BlockRegistry,
    tags: &orewyn_datapack::Tags,
) -> anyhow::Result<Arc<dyn Physics>> {
    let path = config
        .data_dir
        .join(crate::version::VERSION_NAME)
        .join("reports/collision.json");
    let text = extracted(&path)?;
    let physics = crate::vanilla::physics::VanillaPhysics::from_report(&text, blocks)
        .map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
    let climbable = tags.members("block", "climbable").unwrap_or_default();
    Ok(Arc::new(physics.with_climbable(blocks, climbable)))
}

/// The `DataVersion` of the release that the vanilla data is of.
pub(crate) fn data_version(data_dir: &Path) -> anyhow::Result<i32> {
    let path = data_dir
        .join(crate::version::VERSION_NAME)
        .join("version.json");
    let info = json(&path)?;
    info["world_version"]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .with_context(|| format!("{} has no `world_version`", path.display()))
}
