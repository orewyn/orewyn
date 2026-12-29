//! `orewyn convert`: copies one world from one storage format to another.

use crate::model::world_storage::{WorldMeta, WorldStorage};
use std::path::Path;
use std::sync::Arc;

use crate::config::Config;
use crate::storage::{ConvertReport, Progress};
use anyhow::{Context as _, ensure};
use orewyn_shared::world::DimensionType;

use crate::instance::world_providers::biome_registry;

/// The world ID that [`open`] gives a world.
pub const WORLD: &str = "orewyn:convert";

/// One end of a conversion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct End {
    /// The storage provider, such as `vanilla:anvil`.
    pub storage: String,
    /// The `path` setting of the world.
    pub path: String,
}

/// Copies the chunks of `from` to `to`, for the dimension type `dimension`. A run that stopped
/// can be run again: chunks that `to` has are skipped.
///
/// # Errors
///
/// Fails if the data is not extracted, a provider does not exist, or reading or writing fails.
pub fn convert(
    config: &Config,
    from: &End,
    to: &End,
    dimension: &str,
    progress: impl FnMut(Progress),
) -> anyhow::Result<ConvertReport> {
    ensure!(
        !same_path(&from.path, &to.path),
        "the source and the target are the same path"
    );
    let (source, meta) = open(config, from, dimension)?;
    let (target, _) = open(config, to, dimension)?;
    if let Some(seed) = meta.seed {
        let preset = source.preset(WORLD).map_err(anyhow::Error::msg)?;
        target
            .world_ready(WORLD, seed, meta.spawn, &preset.unwrap_or_default())
            .map_err(anyhow::Error::msg)?;
        if let Some(spawn) = meta.spawn {
            target
                .keep_spawn(WORLD, spawn, meta.spawn_rotation)
                .map_err(anyhow::Error::msg)?;
        }
    }
    let report = crate::storage::convert(source.as_ref(), target.as_ref(), WORLD, progress)?;
    source.close(WORLD).map_err(anyhow::Error::msg)?;
    target.close(WORLD).map_err(anyhow::Error::msg)?;
    Ok(report)
}

/// Opens one end: its storage provider with the world at its path, and what the storage knows
/// about the world. The world ID is the one that [`crate::storage::convert()`] is given.
///
/// # Errors
///
/// Fails if the data is not extracted, the provider does not exist or the world does not open.
pub fn open(
    config: &Config,
    end: &End,
    dimension: &str,
) -> anyhow::Result<(Arc<dyn WorldStorage>, WorldMeta)> {
    let data = &config.data_dir;
    let blocks = crate::instance::vanilla::read_blocks(data)?;
    let biomes = biome_registry(&crate::instance::vanilla::load(data, &blocks)?);
    let dimension: DimensionType = crate::instance::vanilla::read_dimension_type(data, dimension)?;
    // A conversion never removes a backup of an upgrade.
    let mut worlds = config.worlds.clone();
    worlds.keep_upgrade_backup = true;
    let storage =
        crate::instance::first_party::storage(&end.storage, data, &blocks, &biomes, &worlds)?;
    let meta = storage
        .open(WORLD, &end.path, &dimension)
        .map_err(anyhow::Error::msg)
        .with_context(|| format!("opening {}", end.path))?;
    Ok((storage, meta))
}

fn same_path(a: &str, b: &str) -> bool {
    let resolve = |p: &str| std::fs::canonicalize(p).unwrap_or_else(|_| Path::new(p).to_owned());
    resolve(a) == resolve(b)
}
