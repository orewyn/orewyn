//! Writes the exports of plugins (`host:storage/write`) with the first-party storage providers
//! ([ADR-0230](../../../docs/adr/ADR-0230-exporting-and-writing-worlds.md)).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::config::WorldSettings;
use crate::kernel::{ExportFormat, ExportJob, Exporter};
use crate::storage::write_atomic;
use orewyn_shared::world::{BiomeRegistry, BlockRegistry};

use crate::instance::first_party::{data_version, storage};

/// The name that a target storage knows the export by.
const KEY: &str = "export";

/// What the storage providers of an export are made from.
pub(crate) struct FileExporter {
    pub data_dir: PathBuf,
    pub blocks: Arc<BlockRegistry>,
    pub biomes: BiomeRegistry,
    /// The `[worlds]` settings, for how an Anvil export is compressed.
    pub worlds: WorldSettings,
}

impl Exporter for FileExporter {
    fn export(&self, job: &ExportJob) -> Result<(), String> {
        if let Some(parent) = Path::new(&job.path).parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        let provider = match job.format {
            ExportFormat::Anvil => "vanilla:anvil",
            ExportFormat::Polar => "polar:storage",
            ExportFormat::Slime => "slime:storage",
            ExportFormat::Schem => return self.schematic(job),
        };
        self.convert(job, provider)
    }
}

impl FileExporter {
    fn convert(&self, job: &ExportJob, provider: &str) -> Result<(), String> {
        // An export is a new world: nothing to back up and no link to allow.
        let mut worlds = self.worlds.clone();
        worlds.keep_upgrade_backup = false;
        worlds.allowed_links.clear();
        let target = storage(
            provider,
            &self.data_dir,
            &self.blocks,
            &self.biomes,
            &worlds,
        )
        .map_err(|e| e.to_string())?;
        target.open(KEY, &job.path, &job.dimension)?;
        let written = crate::storage::convert(job.source.as_ref(), target.as_ref(), KEY, |_| {})
            .map_err(|e| e.to_string())
            .and_then(|report| {
                if !report.lost.is_empty() {
                    tracing::warn!(
                        file.path = job.path.as_str(),
                        minecraft.world.export.lost = ?report.lost,
                        "the format does not hold everything"
                    );
                }
                target.world_ready(KEY, job.seed, Some(job.spawn), &job.preset)?;
                target.keep_spawn(KEY, job.spawn, job.spawn_rotation)
            });
        // Close also after a failed write.
        let closed = target.close(KEY);
        written.and(closed)
    }

    fn schematic(&self, job: &ExportJob) -> Result<(), String> {
        let region = job.region.ok_or("a schematic needs a region")?;
        let version = data_version(&self.data_dir).map_err(|e| e.to_string())?;
        let bytes = crate::storage::schematic(
            job.source.as_ref(),
            KEY,
            (region.min, region.max),
            &self.blocks,
            version,
        )
        .map_err(|e| e.to_string())?;
        write_atomic(Path::new(&job.path), &bytes).map_err(|e| format!("{}: {e}", job.path))
    }
}
