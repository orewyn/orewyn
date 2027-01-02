//! The tables that are keyed by world, or by world and block.

use std::collections::BTreeMap;

use super::Split;
use crate::kernel::blocks::Blocks;
use crate::kernel::border::Borders;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::clock::Clocks;
use crate::kernel::inventory::Inventories;
use crate::kernel::plugin_input::WorldEvent;
use crate::kernel::portals::Portals;
use crate::kernel::reads::Spawned;
use crate::kernel::region::Activity;
use crate::kernel::rules::WorldRules;
use crate::kernel::store::Staged;
use crate::kernel::tick::State;
use crate::kernel::vibrations::Vibrations;
use crate::kernel::weather::WorldWeather;

/// The world tables of one part of the state.
#[derive(Default)]
pub(crate) struct WorldTables {
    /// Each world moves as one value, whatever it has loaded.
    pub(super) chunks: BTreeMap<String, WorldChunks>,
    pub(super) activity: Activity,
    pub(super) portals: Portals,
    pub(super) blocks: Blocks,
    pub(super) inventories: Inventories,
    pub(super) clocks: Clocks,
    pub(super) rules: WorldRules,
    pub(super) borders: Borders,
    pub(super) weather: WorldWeather,
    pub(super) staged: Staged,
    pub(super) vibrations: Vibrations,
    pub(super) pending_events: Vec<WorldEvent>,
    pub(super) spawned: Vec<Spawned>,
}

impl State {
    /// Takes them back.
    pub(crate) fn join_worlds(&mut self, tables: WorldTables) {
        let WorldTables {
            chunks,
            activity,
            portals,
            blocks,
            inventories,
            clocks,
            rules,
            borders,
            weather,
            staged,
            vibrations,
            pending_events,
            spawned,
        } = tables;
        self.chunks.join(chunks);
        self.activity.join(activity);
        self.portals.join(portals);
        self.blocks.join(blocks);
        self.inventories.join(inventories);
        self.clocks.join(clocks);
        self.rules.join(rules);
        self.borders.join(borders);
        self.weather.join(weather);
        self.staged.join(staged);
        self.vibrations.join(vibrations);
        self.pending_events.join(pending_events);
        self.spawned.join(spawned);
    }
}
