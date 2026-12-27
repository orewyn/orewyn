//! Opening a world, to be written or read-only.

use crate::model::world_storage::WorldMeta;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use orewyn_shared::world::DimensionType;

use super::old_regions::OldRegions;
use super::{AnvilStorage, Open, World, lock};
use crate::storage::anvil::container::RegionFormat;
use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::read_only::open_session;
use crate::storage::anvil::sidecar::Sidecars;
use crate::storage::anvil::upgrade::Upgrade;
use crate::storage::anvil::world::WorldFolder;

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

    /// Keeps the terrain in region files of `format`. `level.dat`, entities and points of
    /// interest stay as Anvil has them.
    #[must_use]
    pub const fn with_region_format(mut self, format: RegionFormat) -> Self {
        self.format = format;
        self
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
        let entry = World {
            old_regions: open.old_regions.clone(),
            open: Arc::new(Mutex::new(open)),
        };
        lock(&self.worlds).insert(world.to_owned(), entry);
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
            folder.dimension_read_only(&dimension.id)?
        } else {
            folder.dimension(&dimension.id, true)?
        }
        .with_format(self.format);
        regions.refuse_other_format()?;
        let sidecars = Sidecars::open(&folder, &dimension.id, read_only)?;
        let overworld = dimension.id == DimensionType::OVERWORLD;
        let meta = WorldMeta {
            seed: info.seed,
            spawn: info.spawn.filter(|_| overworld),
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
                seed: info.seed,
                blending: super::kept::KeptBlending::default(),
                lock: session,
            },
            meta,
        ))
    }
}
