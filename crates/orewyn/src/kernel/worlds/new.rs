//! The start of the world service.

use super::plugin_data;
use std::sync::{Mutex, RwLock};

use crate::kernel::handles::SharedHandles;

use super::{WorldLimits, Worlds, advancements, rays, settings};

impl Worlds {
    /// An empty directory.
    #[must_use]
    pub fn new(handles: SharedHandles, default: String, limits: WorldLimits) -> Self {
        Self {
            old_chunks: super::old_chunks::Storages::default(),
            handles,
            default,
            limits,
            dir: RwLock::default(),
            queue: Mutex::default(),
            folders: settings::Folders::default(),
            chunks: RwLock::default(),
            versions: RwLock::default(),
            fetched: RwLock::default(),
            registry: RwLock::default(),
            loot: RwLock::default(),
            progress: advancements::Progress::default(),
            facts: RwLock::default(),
            catalog: RwLock::default(),
            items: RwLock::default(),
            carried: RwLock::default(),
            menus: RwLock::default(),
            entity_views: RwLock::default(),
            values: RwLock::default(),
            placeholders: RwLock::default(),
            player_data: RwLock::default(),
            named: plugin_data::NamedEntities::default(),
            searchable: RwLock::default(),
            biomes: std::sync::OnceLock::new(),
            physics: RwLock::default(),
            paths: Mutex::default(),
            senses: Mutex::default(),
            targets: rays::Targets::default(),
            placed: super::placed::Placements::default(),
            timers: Mutex::default(),
            tickets: Mutex::default(),
            permissions: RwLock::default(),
            critical: super::critical::Critical::default(),
            clocks: RwLock::default(),
            states: RwLock::default(),
            storage: Mutex::default(),
        }
    }
}
