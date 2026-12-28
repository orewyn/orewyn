//! The start of the world service.

use super::plugin_data;
use std::sync::Arc;

use super::table::Table;

use crate::kernel::handles::SharedHandles;

use super::{WorldLimits, Worlds, flight, rays, view};

impl Worlds {
    /// An empty directory.
    #[must_use]
    pub fn new(handles: SharedHandles, default: String, limits: WorldLimits) -> Self {
        Self {
            old_chunks: Arc::default(),
            handles,
            default,
            limits,
            dir: Table::default(),
            queue: Arc::default(),
            folder_files: Table::default(),
            folders: Arc::default(),
            instance: Table::default(),
            chunks: Table::default(),
            inhabited: Table::default(),
            versions: Table::default(),
            fetched: Table::default(),
            registry: Table::default(),
            loot: Table::default(),
            dialogs: Table::default(),
            progress: Arc::default(),
            facts: Table::default(),
            catalog: Table::default(),
            items: Table::default(),
            carried: Table::default(),
            menus: Table::default(),
            entity_views: Table::default(),
            values: Table::default(),
            placeholders: Table::default(),
            components: Table::default(),
            progressed: Table::default(),
            player_data: Table::default(),
            named: plugin_data::NamedEntities::default(),
            scoreboard: Arc::default(),
            searchable: Table::default(),
            biomes: Arc::default(),
            physics: Table::default(),
            paths: Arc::default(),
            senses: Arc::default(),
            ears: Arc::default(),
            targets: rays::Targets::default(),
            placed: super::published::Published::default(),
            loose: super::published::Published::default(),
            carts: super::published::Published::default(),
            timers: Arc::default(),
            tickets: Arc::default(),
            permissions: Table::default(),
            critical: Arc::default(),
            clocks: Table::default(),
            states: Table::default(),
            storage: Arc::default(),
            number: 0,
            books: view::Books::default(),
            flight: flight::Layer::default(),
        }
    }
}
