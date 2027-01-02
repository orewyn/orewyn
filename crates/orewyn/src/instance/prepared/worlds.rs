//! The tables of what moves in a world: the spawn cycle and pathfinding.

use std::path::Path;
use std::sync::Arc;

use anyhow::Context as _;
use orewyn_datapack::Content;
use orewyn_shared::world::BlockRegistry;
use orewyn_shared::world::paths::PathReport;

use super::keep;
use super::sections::{PATHS, SPAWN};
use crate::plugin::host::PathData;
use crate::vanilla::spawning::SpawnFiles;
use crate::version::VERSION_NAME;

/// What the spawn cycle takes from the vanilla files.
pub(crate) fn spawn(data_dir: &Path) -> anyhow::Result<SpawnFiles> {
    keep(data_dir, &SPAWN, || {
        SpawnFiles::read(&data_dir.join(VERSION_NAME)).context("run `orewyn extract-data`")
    })
}

/// The rows of `reports/path.json`.
pub(crate) fn paths(data_dir: &Path) -> anyhow::Result<PathReport> {
    keep(data_dir, &PATHS, || {
        let path = data_dir.join(VERSION_NAME).join("reports/path.json");
        let text = std::fs::read_to_string(&path).context("run `orewyn extract-data`")?;
        serde_json::from_str(&text).context("the path report is malformed")
    })
}

/// What the paths are made from, with [`paths`] for whoever asks later.
pub(crate) fn path_data(
    data_dir: &Path,
    blocks: &Arc<BlockRegistry>,
    content: &Arc<Content>,
) -> PathData {
    let data_dir = data_dir.to_path_buf();
    let report = move || paths(&data_dir).map_err(|e| format!("{e:#}"));
    PathData::new(Box::new(report), blocks, content)
}

#[cfg(test)]
mod tests;
