//! The directory of worlds, and the row of one world in it.

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_contracts::contracts::Handle;

use super::{ClientRow, Sight};
use crate::kernel::store::EntityId;
use crate::kernel::tracking::rules::Rules;

/// The worlds, and where the players are.
#[derive(Debug, Clone, Default)]
pub(super) struct Directory {
    pub(super) worlds: BTreeMap<String, WorldRow>,
    pub(super) player_world: imbl::OrdMap<EntityId, String>,
    /// What plugins can read about each player's client.
    pub(super) player_client: imbl::OrdMap<EntityId, ClientRow>,
    /// The players whose rows were set since the last publication.
    pub(super) touched: std::collections::BTreeSet<EntityId>,
    /// Who plugins hid from whom, as the last tracking pass had it.
    pub(super) sight: Arc<Rules<Sight>>,
}

/// One world in the directory.
#[derive(Debug, Clone)]
pub struct WorldRow {
    /// Where a player appears.
    pub spawn: (f64, f64, f64),
    /// Where a player looks there: yaw and pitch.
    pub rotation: [f32; 2],
    /// Whether the config made it (it lives as long as the instance).
    pub persistent: bool,
    /// Players in it.
    pub players: u32,
    /// Its handle.
    pub handle: Handle,
    /// Whether it is a copy of a template.
    pub copy: bool,
    /// Whether it is a saved world.
    pub saved: bool,
    /// The seed of its providers, which seeds the loot rolls of plugins.
    pub seed: i64,
}
