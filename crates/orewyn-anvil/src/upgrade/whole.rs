//! A full upgrade: every stored chunk and entity chunk of every dimension, one region file at
//! a time.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use orewyn_model::clock::{Clock, SystemClock};

use crate::model::world_upgrade::{UPGRADE_CHUNK, UPGRADE_ENTITIES, UPGRADE_OLDEST};

use super::{Backup, Upgrade, data_version};
use crate::compression::Compression;
use crate::container::{Access, RegionFormat};
use crate::error::AnvilError;
use crate::region::RegionFile;

/// The upgrade of one region file.
#[derive(Clone)]
pub struct RegionJob {
    world: PathBuf,
    file: PathBuf,
    format: RegionFormat,
    upgrade: Upgrade,
    current: i32,
    compression: Compression,
    clock: Arc<dyn Clock>,
}

/// What a [`RegionJob`] did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RegionReport {
    /// Chunks that the file holds.
    pub chunks: usize,
    /// Chunks that were older and are now current.
    pub upgraded: usize,
}

impl RegionJob {
    /// The region file.
    #[must_use]
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// Compresses the upgraded chunks with `compression`.
    #[must_use]
    pub(crate) const fn with_compression(mut self, compression: Compression) -> Self {
        self.compression = compression;
        self
    }

    /// Dates the upgraded chunks by `clock`.
    #[must_use]
    pub(crate) fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    /// One job for each region file of the world at `world`, in path order. The terrain is
    /// in files of `format`; entities and points of interest are Anvil's.
    pub(crate) fn all(
        world: &Path,
        upgrade: &Upgrade,
        current: i32,
        format: RegionFormat,
    ) -> Result<Vec<Self>, AnvilError> {
        let mut files = Vec::new();
        let formats = [RegionFile::FORMAT, format];
        region_files(&world.join("dimensions"), formats, &mut files)?;
        files.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(files
            .into_iter()
            .map(|(file, format)| Self {
                world: world.to_path_buf(),
                file,
                format,
                upgrade: upgrade.clone(),
                current,
                compression: Compression::Zlib,
                clock: Arc::new(SystemClock),
            })
            .collect())
    }

    /// What the file holds, by its folder.
    fn kind(&self) -> &'static str {
        if in_folder(&self.file, "entities") {
            UPGRADE_ENTITIES
        } else {
            UPGRADE_CHUNK
        }
    }

    /// Upgrades the older chunks of the file in place, after a backup of the file.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read or written, or a chunk cannot be upgraded.
    pub fn run(&self) -> Result<RegionReport, AnvilError> {
        let mut region = (self.format.open)(&self.file, Access::Write)?;
        let mut report = RegionReport::default();
        let now = crate::stamp::seconds(&*self.clock);
        let mut upgraded = Vec::new();
        for (x, z) in region.chunks()? {
            report.chunks += 1;
            let Some(nbt) = region.read_nbt(x, z)? else {
                continue;
            };
            let Some(from) = data_version(&nbt).filter(|v| *v < self.current) else {
                continue;
            };
            // Entity chunks from before 1.18 lie beside newer terrain and stay as they are.
            if from < UPGRADE_OLDEST && self.kind() == UPGRADE_ENTITIES {
                continue;
            }
            Backup::new(&self.world, from).keep(&self.file)?;
            let what = format!("chunk ({x}, {z}) of {}", self.file.display());
            let new = self.upgrade.apply(&what, self.kind(), from, &nbt)?;
            let mut bytes = Vec::new();
            new.encode_named("", &mut bytes);
            upgraded.push((x, z, bytes));
        }
        // One write for the whole region: a Linear file is rewritten by each one.
        let chunks: Vec<_> = upgraded
            .iter()
            .map(|(x, z, bytes)| (*x, *z, bytes.as_slice()))
            .collect();
        region.write_chunks(&chunks, self.compression, now)?;
        report.upgraded = chunks.len();
        Ok(report)
    }
}

/// The region files of every `region` and `entities` folder below `dir`.
fn region_files(
    dir: &Path,
    formats: [RegionFormat; 2],
    out: &mut Vec<(PathBuf, RegionFormat)>,
) -> Result<(), AnvilError> {
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in std::fs::read_dir(dir).map_err(|e| AnvilError::io(dir, e))? {
        let path = entry.map_err(|e| AnvilError::io(dir, e))?.path();
        if path.is_dir() {
            region_files(&path, formats, out)?;
        } else if (in_folder(&path, "region") || in_folder(&path, "entities"))
            && let Some(format) = formats.into_iter().find(|f| f.names(&path))
        {
            out.push((path, format));
        }
    }
    Ok(())
}

fn in_folder(file: &Path, name: &str) -> bool {
    file.parent()
        .and_then(Path::file_name)
        .is_some_and(|n| n == name)
}
