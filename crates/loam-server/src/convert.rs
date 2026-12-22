//! `loam-server convert`: copies one world from one storage format to another.

use std::path::Path;

use anyhow::{Context as _, ensure};
use loam_config::Config;
use loam_storage::{ConvertReport, Progress};
use loam_world::DimensionType;

use crate::world_providers::biome_registry;

/// The world ID that both storages open.
const WORLD: &str = "loam:convert";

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
    let data = &config.data_dir;
    let blocks = crate::vanilla::read_blocks(data)?;
    let biomes = biome_registry(&crate::vanilla::load(data)?);
    let dimension: DimensionType = crate::vanilla::read_dimension_type(data, dimension)?;
    let source = crate::first_party::storage(&from.storage, data, &blocks, &biomes)?;
    let target = crate::first_party::storage(&to.storage, data, &blocks, &biomes)?;
    let meta = source
        .open(WORLD, &from.path, &dimension)
        .map_err(anyhow::Error::msg)
        .with_context(|| format!("opening {}", from.path))?;
    target
        .open(WORLD, &to.path, &dimension)
        .map_err(anyhow::Error::msg)
        .with_context(|| format!("opening {}", to.path))?;
    if let Some(seed) = meta.seed {
        target
            .world_ready(WORLD, seed, meta.spawn)
            .map_err(anyhow::Error::msg)?;
    }
    let report = loam_storage::convert(source.as_ref(), target.as_ref(), WORLD, progress)?;
    source.close(WORLD).map_err(anyhow::Error::msg)?;
    target.close(WORLD).map_err(anyhow::Error::msg)?;
    Ok(report)
}

fn same_path(a: &str, b: &str) -> bool {
    let resolve = |p: &str| std::fs::canonicalize(p).unwrap_or_else(|_| Path::new(p).to_owned());
    resolve(a) == resolve(b)
}
