//! Opening a world, to be written or read-only.

use crate::model::world_storage::WorldMeta;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use orewyn_shared::world::DimensionType;

use super::old_regions::OldRegions;
use super::{AnvilStorage, Open, lock};
use crate::compression::Compression;
use crate::container::RegionFormat;
use crate::dimensions::SaveWorlds;
use crate::error::AnvilError;
use crate::read_only::open_session;
use crate::sidecar::Sidecars;
use crate::upgrade::Upgrade;
use crate::world::WorldFolder;

impl AnvilStorage {
    /// Upgrades worlds and chunks of an older `DataVersion` instead of refusing them.
    #[must_use]
    pub fn with_upgrade(mut self, upgrade: Upgrade) -> Self {
        self.upgrade = Some(upgrade);
        self
    }

    /// Lets a world written here hold links into the folders of `allowed`.
    #[must_use]
    pub fn with_allowed_links(mut self, allowed: Vec<PathBuf>) -> Self {
        self.allowed_links = allowed;
        self
    }

    /// Compresses the chunks that are written to region files with `compression`.
    #[must_use]
    pub const fn with_compression(mut self, compression: Compression) -> Self {
        self.compression = compression;
        self
    }

    /// Keeps the terrain in region files of `format`. `level.dat`, entities and points of
    /// interest stay as Anvil has them.
    #[must_use]
    pub const fn with_region_format(mut self, format: RegionFormat) -> Self {
        self.format = format;
        self
    }

    /// The open worlds of the save of `open`, each as its dimension and world ID.
    pub(super) fn save_worlds(&self, open: &Open) -> SaveWorlds {
        let root = open.folder.root();
        let worlds = lock(&self.worlds);
        let own = worlds.iter().filter(|(_, w)| w.folder.root() == root);
        own.map(|(id, w)| (w.dimension.clone(), id.clone()))
            .collect()
    }

    pub(super) fn insert(
        &self,
        world: &str,
        settings: &str,
        dimension: &DimensionType,
        read_only: bool,
    ) -> Result<WorldMeta, String> {
        let (open, meta) = self
            .open_world(settings, dimension, read_only)
            .map_err(|e| e.to_string())?;
        lock(&self.worlds).insert(world.to_owned(), Arc::new(open));
        Ok(meta)
    }

    fn open_world(
        &self,
        settings: &str,
        dimension: &DimensionType,
        read_only: bool,
    ) -> Result<(Open, WorldMeta), AnvilError> {
        if settings.is_empty() {
            return Err(AnvilError::Invalid(
                "the world has no `path` setting".into(),
            ));
        }
        let folder = WorldFolder::new(settings);
        let session = open_session(
            &mut lock(&self.locks),
            &folder,
            &dimension.id,
            read_only,
            &self.allowed_links,
        )?;
        let info = self.level(&folder, read_only)?;
        let regions = if read_only {
            folder.part_read_only(&dimension.id, "region")?
        } else {
            folder.dimension(&dimension.id, true)?
        }
        .with_format(self.format)
        .with_compression(self.compression);
        regions.refuse_other_format()?;
        let sidecars = Sidecars::open(&folder, &dimension.id, read_only, self.compression)?;
        let overworld = dimension.id == DimensionType::OVERWORLD;
        let spawn = if overworld {
            info.spawn.map(|spawn| (spawn, info.spawn_rotation))
        } else {
            folder.read_dimension_spawn(&dimension.id)?
        };
        let meta = WorldMeta {
            seed: info.seed,
            spawn: spawn.map(|(pos, _)| pos),
            spawn_rotation: spawn.map_or([0.0; 2], |(_, rotation)| rotation),
        };
        let mut codec = self.codec.clone();
        codec.dimension = dimension.extent;
        let old_regions = OldRegions::new(regions.stored());
        Ok((
            Open {
                old_regions,
                folder,
                regions,
                sidecars,
                codec,
                overworld,
                dimension: dimension.id.clone(),
                seed: info.seed,
                blending: Mutex::default(),
                level: Mutex::default(),
                lock: session,
            },
            meta,
        ))
    }
}
