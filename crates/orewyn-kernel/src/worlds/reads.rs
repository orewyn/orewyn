//! What plugins read of the directory of worlds and players.

use crate::kernel::handles::SharedHandles;
use std::sync::Arc;

use orewyn_contracts::contracts::Handle;
use orewyn_datapack::RegistryTags;
use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::poi::{PoiType, poi_types};
use orewyn_shared::world::weather::effective_difficulty;

use std::sync::{PoisonError, RwLock};

use super::{WorldRow, Worlds};
use crate::kernel::CommandEnv;
use crate::kernel::handles::Target;

/// What the instance starts with. Only a reload of the data packs changes the tags.
#[derive(Debug)]
pub(super) struct Names {
    biomes: Arc<[String]>,
    poi_tags: RwLock<RegistryTags>,
}

impl Worlds {
    /// The handle table.
    #[must_use]
    pub const fn handles(&self) -> &SharedHandles {
        &self.handles
    }

    /// The ID of the default world.
    #[must_use]
    pub fn default_world(&self) -> &str {
        &self.default
    }

    /// Gives the names of the biomes and the point of interest tags, as the worlds are
    /// made.
    pub(crate) fn set_names(&self, commands: &CommandEnv) {
        // Given once.
        let _ = self.names.set(Names {
            biomes: Arc::clone(&commands.biomes),
            poi_tags: RwLock::new(commands.poi_tags.clone()),
        });
    }

    /// Takes the point of interest tags of a reload.
    pub(crate) fn set_poi_tags(&self, tags: RegistryTags) {
        if let Some(names) = self.names.get() {
            *names
                .poi_tags
                .write()
                .unwrap_or_else(PoisonError::into_inner) = tags;
        }
    }

    /// The tags of the point of interest types; none before the kernel gives them.
    pub(super) fn poi_tags(&self) -> RegistryTags {
        self.names
            .get()
            .map_or_else(RegistryTags::default, |names| {
                names
                    .poi_tags
                    .read()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone()
            })
    }

    /// The name of the biome with this ID in the registry.
    #[must_use]
    pub fn biome_name(&self, id: u32) -> Option<&str> {
        self.names
            .get()?
            .biomes
            .get(id as usize)
            .map(String::as_str)
    }

    /// Every world ID, in order.
    #[must_use]
    pub fn list(&self) -> Vec<String> {
        self.dir
            .read()
            .map(|d| d.worlds.keys().cloned().collect())
            .unwrap_or_default()
    }

    /// The handles of every player who is online.
    pub fn online(&self) -> Vec<Handle> {
        let dir = self.dir.read().ok();
        let players = dir.iter().flat_map(|d| d.player_client.iter());
        players.map(|(e, _)| self.handles.ensure(*e)).collect()
    }

    /// The handles of the players who are online and that `/list` names to `viewer`,
    /// or to the console for `None`.
    ///
    /// # Errors
    ///
    /// When the handle of `viewer` is not live.
    pub fn listed_to(&self, viewer: Option<Handle>) -> Result<Vec<Handle>, String> {
        let viewer = viewer.map(|v| self.player(v)).transpose()?;
        let Ok(d) = self.dir.read() else {
            return Ok(Vec::new());
        };
        let uuid = viewer.and_then(|v| d.player_client.get(&v)).map(|r| r.uuid);
        let listed = d.player_client.iter();
        let listed = listed.filter(|(_, row)| d.sight.lists(uuid, row.uuid));
        Ok(listed.map(|(e, _)| self.handles.ensure(*e)).collect())
    }

    /// The row of a world by ID.
    #[must_use]
    pub fn row(&self, id: &str) -> Option<WorldRow> {
        self.dir.read().ok()?.worlds.get(id).cloned()
    }

    /// The row of a world by handle.
    #[must_use]
    pub fn row_of(&self, handle: Handle) -> Option<(String, WorldRow)> {
        let id = self.handles.resolve_world(handle)?;
        self.row(&id).map(|r| (id, r))
    }

    /// The world ID that a handle belongs to: a world handle's own world, or
    /// the current world of a player handle.
    #[must_use]
    pub fn world_of(&self, handle: Handle) -> Option<String> {
        let entity = self.handles.with_target(handle, |target| match target {
            Target::World(w) => Err(w.clone()),
            Target::Entity(e) => Ok(*e),
        })?;
        match entity {
            Err(world) => Some(world),
            Ok(e) => self.dir.read().ok()?.player_world.get(&e).cloned(),
        }
    }

    /// The local difficulty at a column of the world that a handle names, as the start of
    /// this tick had it.
    ///
    /// # Errors
    ///
    /// When the handle names no world.
    pub fn local_difficulty(&self, handle: Handle, x: i32, z: i32) -> Result<f32, String> {
        let (id, _) = self.row_of(handle).ok_or("not a live world handle")?;
        let state = self.state_of(handle)?;
        let inhabited = self
            .inhabited_at(&id, ChunkPos::of_block(x, z))
            .ok_or("the chunk is not loaded")?;
        let day = self.day_time(&id);
        Ok(effective_difficulty(state.difficulty as u8, day, inhabited))
    }

    /// The players of the world that a world handle names.
    pub fn player_count(&self, handle: Handle) -> Option<u32> {
        let dir = self.dir.read().ok()?;
        self.handles
            .with_target(handle, |target| match target {
                Target::World(w) => dir.worlds.get(w).map(|r| r.players),
                Target::Entity(_) => None,
            })
            .flatten()
    }
}

/// The types of point that `name` asks for: one, or those of a tag after `#`.
pub(crate) fn poi_wanted(name: &str, tags: &RegistryTags) -> Option<Vec<&'static PoiType>> {
    poi_types(name, |tag| {
        tags.get(tag).map(|t| t.sorted().map(AsRef::as_ref))
    })
}
